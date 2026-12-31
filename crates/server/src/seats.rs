//! The seat ledger (SPEC §9.5, §13.9; R1523000, amending R890000): each profile's one game, in
//! process, so every door asks one question and takes its seats in one step: all or none, pending
//! until `Lease::commit`. A held seat admits only itself (a retry, R639000's bot) and a series' next
//! game (R264); else `Taken` (R1065000). `profiles.current_match_id` stays the record and a second
//! guard (compare-and-set, R890000): `boot` fills the ledger from it, each reaper tick compares.
//!
//! Deploys overlap, so a claim fences on `app.seat_epoch` (migration 0054) in its seat transaction:
//! boot bumps it, waiting out claims in flight, then fills; a stale claim writes nothing
//! (`StoreError::Fenced`, 503). The mutex is never held across an `.await`.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, MutexGuard};

use indexmap::{IndexMap, IndexSet};

use crate::actor::contracts::one_tx;
use crate::app::App;
use crate::config::DEVICE_ACCOUNTS_IN_GAMES_MAX;
use crate::db::store::{SeatedProfile, SeriesRow, SeriesStatus, StoreError};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seat {
    /// A live 1v1 match, by id: the queue's, a room's or a rematch.
    Match(String),
    /// A Conquest series not over (R264), held between games too; `game` is the one in play.
    Series { id: String, game: Option<String> },
    /// A live co-op match, by id (R1065000).
    Duos(String),
    /// A Battlegrounds game it is not placed in yet (R9256005).
    Battlegrounds(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    pub profile: String,
    /// The seat it holds; none for a device account that holds nothing, refused at the cap (R10417003).
    pub seat: Option<Seat>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drift {
    pub profile: String,
    pub ledger: Option<Seat>,
    pub record: Option<Seat>,
}

/// A series not over, as recorded: its two sides and its games' match ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeriesSeats {
    pub id: String,
    pub sides: [String; 2],
    pub games: Vec<String>,
}

/// A live co-op match as recorded: two people, or a 2v2's four (R3731002).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuosSeats {
    pub id: String,
    pub people: Vec<String>,
}

#[derive(Default)]
pub struct Seats {
    inner: Mutex<Inner>,
    epoch: AtomicI64,
}

#[derive(Default)]
struct Inner {
    held: IndexMap<String, Held>,
    clock: u64,
    /// Profile -> `clock` of its last change, kept while an earlier-marked read is open.
    changed: IndexMap<String, u64>,
    /// Each open read's `clock` mark: reconciles overlap, and one settling keeps an older one's stamps.
    reading: Vec<u64>,
    leases: u64,
    /// R10417003: the device accounts met, seated or not.
    devices: IndexSet<String>,
}

/// A profile's seat; `lease` is its pending reservation, `None` once committed.
#[derive(Clone, Debug)]
struct Held {
    seat: Seat,
    lease: Option<u64>,
}

impl Inner {
    fn touch(&mut self, profile: &str) {
        self.clock += 1;
        self.changed.insert(profile.to_string(), self.clock);
    }

    /// R10417003: the first of `profiles` that is a device account with no seat, when seating theirs would
    /// pass the cap.
    fn over_the_cap(&self, profiles: &[&str]) -> Option<String> {
        let new: IndexSet<&str> = profiles
            .iter()
            .copied()
            .filter(|profile| self.devices.contains(*profile) && !self.held.contains_key(*profile))
            .collect();
        let first = new.first()?;
        let seated = self
            .held
            .keys()
            .filter(|profile| self.devices.contains(*profile))
            .count();
        (seated + new.len() > DEVICE_ACCOUNTS_IN_GAMES_MAX).then(|| (*first).to_string())
    }
}

/// Never while pending; else the same seat (a retry) or a series' next game.
fn admits(held: &Held, seat: &Seat) -> bool {
    if held.lease.is_some() {
        return false;
    }
    if held.seat == *seat {
        return true;
    }
    matches!(
        (&held.seat, seat),
        (Seat::Series { id: held_id, game: None }, Seat::Series { id, game: Some(_) }) if held_id == id
    )
}

/// A match or co-op match by id, a series by id on any game.
fn same_game(held: &Seat, seat: &Seat) -> bool {
    match (held, seat) {
        (Seat::Match(a), Seat::Match(b))
        | (Seat::Duos(a), Seat::Duos(b))
        | (Seat::Battlegrounds(a), Seat::Battlegrounds(b)) => a == b,
        (Seat::Series { id: a, .. }, Seat::Series { id: b, .. }) => a == b,
        _ => false,
    }
}

impl Seats {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// All or none (R1523000): a profile holding nothing or a seat admitting `seat` turns pending;
    /// else the first other answers `Taken`, changing nothing. R10417003: so does a device account past the
    /// cap on how many hold a seat.
    pub fn reserve(&self, profiles: &[&str], seat: Seat) -> Result<Lease<'_>, Taken> {
        let mut inner = self.lock();
        for profile in profiles {
            if let Some(held) = inner.held.get(*profile)
                && !admits(held, &seat)
            {
                return Err(Taken {
                    profile: (*profile).to_string(),
                    seat: Some(held.seat.clone()),
                });
            }
        }
        if let Some(profile) = inner.over_the_cap(profiles) {
            return Err(Taken { profile, seat: None });
        }
        inner.leases += 1;
        let id = inner.leases;
        let mut prior: Vec<(String, Option<Seat>)> = Vec::with_capacity(profiles.len());
        for profile in profiles {
            if prior.iter().any(|(reserved, _)| reserved == profile) {
                continue;
            }
            let before = inner.held.insert(
                (*profile).to_string(),
                Held {
                    seat: seat.clone(),
                    lease: Some(id),
                },
            );
            prior.push(((*profile).to_string(), before.map(|held| held.seat)));
            inner.touch(profile);
        }
        Ok(Lease {
            seats: self,
            id,
            prior,
            done: false,
        })
    }

    /// R10418001: whether the cap (R10417003) leaves every device account of `profiles` a seat.
    pub fn have_room_for(&self, profiles: &[&str]) -> bool {
        self.lock().over_the_cap(profiles).is_none()
    }

    /// R10417003: these are device accounts, which the cap counts from now on.
    pub fn note_devices<'p>(&self, profiles: impl IntoIterator<Item = &'p str>) {
        let mut inner = self.lock();
        for profile in profiles {
            if !inner.devices.contains(profile) {
                inner.devices.insert(profile.to_string());
            }
        }
    }

    /// R10417004: a deleted device account.
    pub fn forget_device(&self, profile: &str) {
        self.lock().devices.swap_remove(profile);
    }

    pub fn of(&self, profile: &str) -> Option<Seat> {
        self.lock().held.get(profile).map(|held| held.seat.clone())
    }

    /// Only while it holds `seat`'s game committed (R890000's clear is conditional): a rival's seat stays.
    pub fn release(&self, profile: &str, seat: &Seat) {
        let mut inner = self.lock();
        if inner
            .held
            .get(profile)
            .is_some_and(|held| held.lease.is_none() && same_game(&held.seat, seat))
        {
            inner.held.swap_remove(profile);
            inner.touch(profile);
        }
    }

    /// A 1v1 seat in `match_id` is freed; a series on it goes back to between games.
    pub fn end_game(&self, profile: &str, match_id: &str) {
        let mut inner = self.lock();
        let between = match inner.held.get(profile) {
            Some(Held {
                lease: None,
                seat: Seat::Match(id),
            }) if id == match_id => Some(None),
            Some(Held {
                lease: None,
                seat: Seat::Series { id, game: Some(game) },
            }) if game == match_id => Some(Some(Seat::Series {
                id: id.clone(),
                game: None,
            })),
            _ => None,
        };
        match between {
            Some(Some(seat)) => {
                inner.held.insert(profile.to_string(), Held { seat, lease: None });
                inner.touch(profile);
            }
            Some(None) => {
                inner.held.swap_remove(profile);
                inner.touch(profile);
            }
            None => {}
        }
    }

    pub fn epoch(&self) -> i64 {
        self.epoch.load(Ordering::SeqCst)
    }

    pub fn set_epoch(&self, epoch: i64) {
        self.epoch.store(epoch, Ordering::SeqCst);
    }

    /// Marks the clock before the read; its `Reading::settle` spares profiles changed after.
    pub fn mark(&self) -> Reading<'_> {
        let mut inner = self.lock();
        let since = inner.clock;
        inner.reading.push(since);
        Reading { seats: self, since }
    }

    /// The record replaces every committed seat, pending ones stay; moved profiles count as changed,
    /// so an earlier-begun reconcile spares them.
    pub fn fill(&self, record: IndexMap<String, Seat>) {
        let mut inner = self.lock();
        let dropped: Vec<String> = inner
            .held
            .iter()
            .filter(|(_, held)| held.lease.is_none())
            .map(|(profile, _)| profile.clone())
            .collect();
        inner.held.retain(|_, held| held.lease.is_some());
        for profile in &dropped {
            inner.touch(profile);
        }
        for (profile, seat) in record {
            if !inner.held.contains_key(&profile) {
                inner.touch(&profile);
                inner.held.insert(profile, Held { seat, lease: None });
            }
        }
    }

    /// Moves each committed seat that differs to the record's, answering the moves; spares a profile
    /// pending or changed after `since`.
    fn settle(&self, record: &IndexMap<String, Seat>, since: u64) -> Vec<Drift> {
        let mut inner = self.lock();
        let mut profiles: Vec<String> = inner
            .held
            .keys()
            .chain(record.keys())
            .cloned()
            .collect::<IndexSet<String>>()
            .into_iter()
            .collect();
        profiles.sort();
        let mut drifts = Vec::new();
        for profile in profiles {
            if inner.changed.get(&profile).is_some_and(|at| *at > since) {
                continue;
            }
            let ledger = match inner.held.get(&profile) {
                Some(held) if held.lease.is_some() => continue,
                held => held.map(|held| held.seat.clone()),
            };
            let recorded = record.get(&profile).cloned();
            if ledger == recorded {
                continue;
            }
            match &recorded {
                Some(seat) => {
                    inner.held.insert(
                        profile.clone(),
                        Held {
                            seat: seat.clone(),
                            lease: None,
                        },
                    );
                }
                None => {
                    inner.held.swap_remove(&profile);
                }
            }
            drifts.push(Drift {
                profile,
                ledger,
                record: recorded,
            });
        }
        drifts
    }
}

/// A read in flight (R1523000); closing, it lets go the stamps no open read needs.
#[must_use = "a reading settles the record it marked"]
pub struct Reading<'a> {
    seats: &'a Seats,
    since: u64,
}

impl Reading<'_> {
    pub fn settle(self, record: &IndexMap<String, Seat>) -> Vec<Drift> {
        self.seats.settle(record, self.since)
    }
}

impl Drop for Reading<'_> {
    fn drop(&mut self) {
        let mut inner = self.seats.lock();
        if let Some(at) = inner.reading.iter().position(|since| *since == self.since) {
            inner.reading.swap_remove(at);
        }
        // A later read marks at or after the clock now, so needs no stamp up to here.
        let oldest = inner.reading.iter().copied().min().unwrap_or(inner.clock);
        inner.changed.retain(|_, at| *at > oldest);
    }
}

/// One `reserve`'s pending seats; dropped uncommitted, it restores each profile's earlier seat, so a
/// door that fails before its game stands needs no release of its own.
#[must_use = "a lease dropped at once gives its seats back"]
pub struct Lease<'a> {
    seats: &'a Seats,
    id: u64,
    prior: Vec<(String, Option<Seat>)>,
    done: bool,
}

impl Lease<'_> {
    pub fn commit(mut self) {
        let seats = self.seats;
        let mut inner = seats.lock();
        for (profile, _) in &self.prior {
            let Some(held) = inner.held.get_mut(profile) else {
                continue;
            };
            if held.lease != Some(self.id) {
                continue;
            }
            held.lease = None;
            inner.touch(profile);
        }
        drop(inner);
        self.done = true;
    }
}

impl Drop for Lease<'_> {
    fn drop(&mut self) {
        if self.done {
            return;
        }
        let (seats, id) = (self.seats, self.id);
        let mut inner = seats.lock();
        for (profile, before) in self.prior.drain(..) {
            if inner.held.get(&profile).is_none_or(|held| held.lease != Some(id)) {
                continue;
            }
            match before {
                Some(seat) => {
                    inner.held.insert(profile.clone(), Held { seat, lease: None });
                }
                None => {
                    inner.held.swap_remove(&profile);
                }
            }
            inner.touch(&profile);
        }
    }
}

/// The record's seats (R1523000): a set in-match flag as its match (as compare-and-set sees it); a
/// series side as the series, on its flag's game if the series' own, else between games if it holds
/// nothing; a co-op person as the match if holding nothing else.
pub fn held_seats(
    seated: &[SeatedProfile],
    series: &[SeriesSeats],
    duos: &[DuosSeats],
    battlegrounds: &[(String, String)],
) -> IndexMap<String, Seat> {
    let mut record: IndexMap<String, Seat> = seated
        .iter()
        .map(|row| (row.profile_id.clone(), Seat::Match(row.match_id.clone())))
        .collect();
    for one in series {
        for side in &one.sides {
            let seat = match record.get(side) {
                Some(Seat::Match(game)) if one.games.contains(game) => Some(Seat::Series {
                    id: one.id.clone(),
                    game: Some(game.clone()),
                }),
                None => Some(Seat::Series {
                    id: one.id.clone(),
                    game: None,
                }),
                Some(_) => None,
            };
            if let Some(seat) = seat {
                record.insert(side.clone(), seat);
            }
        }
    }
    for one in duos {
        for person in &one.people {
            if !record.contains_key(person) {
                record.insert(person.clone(), Seat::Duos(one.id.clone()));
            }
        }
    }
    for (person, game) in battlegrounds {
        if !record.contains_key(person) {
            record.insert(person.clone(), Seat::Battlegrounds(game.clone()));
        }
    }
    record
}

async fn read_record(app: &App) -> Result<IndexMap<String, Seat>, StoreError> {
    let mut tx = app.db.begin(None).await?;
    let seated = tx.profiles_seated().await?;
    let series: Vec<SeriesSeats> = tx
        .series_active()
        .await?
        .into_iter()
        .map(|row| SeriesSeats {
            games: row
                .games
                .iter()
                .map(|game| game.match_id.clone())
                .chain(std::iter::once(row.next_match_id.clone()))
                .collect(),
            sides: [row.sides.0.profile_id, row.sides.1.profile_id],
            id: row.id,
        })
        .collect();
    // One statement for every live co-op match (#6602): a match that ends mid-read is simply not returned.
    let duos: Vec<DuosSeats> = tx
        .duos_matches_live_full()
        .await?
        .into_iter()
        .map(|row| {
            let people = row.people().into_iter().map(|(_, id)| id.to_string()).collect();
            DuosSeats { id: row.id, people }
        })
        .collect();
    let battlegrounds = tx.battlegrounds_live_seats().await?;
    let record = held_seats(&seated, &series, &duos, &battlegrounds);
    // R10417003: after a restart no request has named them yet.
    let people: Vec<String> = record.keys().cloned().collect();
    let devices = tx.device_accounts_among(&people).await?;
    tx.commit().await?;
    app.seats.note_devices(devices.iter().map(String::as_str));
    Ok(record)
}

/// R1523000: before the port opens and any loop starts, the epoch moves on, fencing an older
/// process's claims in flight; only then does the record, holding all they committed, fill the ledger.
pub async fn boot(app: &App) -> Result<(), StoreError> {
    let epoch = one_tx!(app.db, |t| t.seats_bump_epoch().await?)?;
    app.seats.set_epoch(epoch);
    hydrate(app).await?;
    tracing::info!(event = "seats.booted", epoch = epoch);
    Ok(())
}

pub async fn hydrate(app: &App) -> Result<(), StoreError> {
    let record = read_record(app).await?;
    app.seats.fill(record);
    Ok(())
}

/// The reaper's tick (R1523000): frees a seat whose game ended unreleased, adopts a recorded seat the
/// ledger lacks (each `seats.drift`); what changed mid-read waits a tick.
pub async fn reconcile(app: &App) {
    let _ = try_reconcile(app).await;
}

/// Also answers the read's failure, for the reaper loop's `FailingStreak`.
pub async fn try_reconcile(app: &App) -> Result<(), StoreError> {
    let reading = app.seats.mark();
    let record = match read_record(app).await {
        Ok(record) => record,
        Err(error) => {
            tracing::warn!(event = "seats.reconcile_failed", message = %error);
            return Err(error);
        }
    };
    for drift in reading.settle(&record) {
        tracing::warn!(
            event = "seats.drift",
            source = "reconcile",
            profileId = %drift.profile,
            ledger = ?drift.ledger,
            record = ?drift.record,
        );
    }
    Ok(())
}

/// A series that is over lets both its sides go.
pub fn free_series(app: &App, series: &SeriesRow) {
    if series.status != SeriesStatus::Over {
        return;
    }
    let seat = Seat::Series {
        id: series.id.clone(),
        game: None,
    };
    for side in [&series.sides.0, &series.sides.1] {
        app.seats.release(&side.profile_id, &seat);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(id: &str) -> Seat {
        Seat::Match(id.to_string())
    }

    fn series(id: &str, game: Option<&str>) -> Seat {
        Seat::Series {
            id: id.to_string(),
            game: game.map(str::to_string),
        }
    }

    fn taken(profile: &str, seat: Seat) -> Result<(), Taken> {
        Err(Taken {
            profile: profile.to_string(),
            seat: Some(seat),
        })
    }

    fn held(seats: &Seats, profiles: &[&str], seat: Seat) {
        seats
            .reserve(profiles, seat)
            .expect("the seats are free")
            .commit();
    }

    #[test]
    fn r1523000_a_reservation_is_all_or_nothing() {
        let seats = Seats::default();
        held(&seats, &["b"], game("m1"));
        assert_eq!(
            seats.reserve(&["a", "b"], game("m2")).map(drop),
            taken("b", game("m1"))
        );
        assert_eq!(seats.of("a"), None, "a refused reservation reserves nobody");
        assert_eq!(seats.of("b"), Some(game("m1")));

        let lease = seats.reserve(&["a", "c"], game("m3")).expect("both are free");
        assert_eq!(
            (seats.of("a"), seats.of("c")),
            (Some(game("m3")), Some(game("m3")))
        );
        lease.commit();
        assert_eq!(
            (seats.of("a"), seats.of("c")),
            (Some(game("m3")), Some(game("m3")))
        );
    }

    #[test]
    fn r1523000_a_pending_seat_blocks_a_rival() {
        let seats = Seats::default();
        let lease = seats
            .reserve(&["a", "host"], Seat::Duos("d1".to_string()))
            .expect("free");
        assert_eq!(
            seats.of("host"),
            Some(Seat::Duos("d1".to_string())),
            "a pending seat is read"
        );
        assert_eq!(
            seats.reserve(&["b", "host"], game("m1")).map(drop),
            taken("host", Seat::Duos("d1".to_string()))
        );
        assert_eq!(
            seats.reserve(&["host"], Seat::Duos("d1".to_string())).map(drop),
            taken("host", Seat::Duos("d1".to_string())),
            "not even the same seat while it is pending"
        );
        assert_eq!(seats.of("b"), None);
        drop(lease);
    }

    #[test]
    fn r1523000_dropping_a_lease_releases_it() {
        let seats = Seats::default();
        drop(seats.reserve(&["a", "b"], game("m1")).expect("free"));
        assert_eq!((seats.of("a"), seats.of("b")), (None, None));
        held(&seats, &["a", "b"], game("m2"));

        // A series takes its next game, and is back between games when its start fails.
        held(&seats, &["c", "d"], series("s1", None));
        let next = seats
            .reserve(&["c", "d"], series("s1", Some("g1")))
            .expect("its next game");
        assert_eq!(seats.of("c"), Some(series("s1", Some("g1"))));
        drop(next);
        assert_eq!(
            (seats.of("c"), seats.of("d")),
            (Some(series("s1", None)), Some(series("s1", None)))
        );
    }

    #[test]
    fn r1523000_release_is_conditional() {
        let seats = Seats::default();
        held(&seats, &["a"], game("m1"));
        seats.release("a", &game("m2"));
        assert_eq!(
            seats.of("a"),
            Some(game("m1")),
            "another match's release leaves it"
        );
        seats.release("a", &Seat::Duos("m1".to_string()));
        assert_eq!(
            seats.of("a"),
            Some(game("m1")),
            "another kind of seat's release leaves it"
        );
        seats.release("a", &game("m1"));
        assert_eq!(seats.of("a"), None);

        let lease = seats.reserve(&["b"], game("m3")).expect("free");
        seats.release("b", &game("m3"));
        assert_eq!(
            seats.of("b"),
            Some(game("m3")),
            "a pending seat is the door's to give back"
        );
        lease.commit();

        held(&seats, &["c"], series("s1", None));
        let next = seats
            .reserve(&["c"], series("s1", Some("g1")))
            .expect("its next game");
        next.commit();
        seats.release("c", &series("s2", None));
        assert_eq!(seats.of("c"), Some(series("s1", Some("g1"))));
        seats.release("c", &series("s1", None));
        assert_eq!(seats.of("c"), None, "a series lets go whatever game it is on");
    }

    #[test]
    fn r1523000_a_series_admits_its_own_next_game() {
        let seats = Seats::default();
        held(&seats, &["a", "b"], series("s1", None));
        assert_eq!(
            seats.reserve(&["a"], series("s2", Some("g9"))).map(drop),
            taken("a", series("s1", None)),
            "not another series' game"
        );
        assert_eq!(
            seats.reserve(&["a"], game("g1")).map(drop),
            taken("a", series("s1", None)),
            "not a match"
        );
        held(&seats, &["a", "b"], series("s1", Some("g1")));
        assert_eq!(
            seats.reserve(&["a"], series("s1", Some("g2"))).map(drop),
            taken("a", series("s1", Some("g1"))),
            "not a second game while one is played"
        );

        seats.end_game("a", "g9");
        assert_eq!(
            seats.of("a"),
            Some(series("s1", Some("g1"))),
            "another match's end leaves it"
        );
        seats.end_game("a", "g1");
        seats.end_game("b", "g1");
        assert_eq!(
            (seats.of("a"), seats.of("b")),
            (Some(series("s1", None)), Some(series("s1", None)))
        );
        held(&seats, &["a", "b"], series("s1", Some("g2")));
        assert_eq!(seats.of("b"), Some(series("s1", Some("g2"))));
    }

    #[test]
    fn r1523000_a_match_admits_its_own_retry() {
        let seats = Seats::default();
        let first = seats.reserve(&["bot"], game("m1")).expect("free");
        assert_eq!(
            seats.reserve(&["a", "bot"], game("m1")).map(drop),
            taken("bot", game("m1")),
            "not while it is pending"
        );
        first.commit();
        let retry = seats
            .reserve(&["a", "bot"], game("m1"))
            .expect("its own match again");
        drop(retry);
        assert_eq!(
            seats.of("bot"),
            Some(game("m1")),
            "a retry given back leaves the seat held"
        );
        assert_eq!(seats.of("a"), None);
        assert_eq!(
            seats.reserve(&["bot"], game("m2")).map(drop),
            taken("bot", game("m1"))
        );
        seats.end_game("bot", "m1");
        assert_eq!(seats.of("bot"), None);
    }

    /// docs/implicit-states.md state 33, rows SL7 and SL8: an ending that lands while a retry holds the
    /// seat pending is skipped (a pending seat is the door's), so the retry's drop or commit leaves the
    /// ended game held; the next reaper tick frees it, a missed release held for one tick at most.
    #[test]
    fn r1523000_an_ending_under_a_retry_waits_for_the_next_tick() {
        let seats = Seats::default();
        held(&seats, &["a", "b"], series("s1", Some("g1")));
        // A start's retry of the game in play (series.rs heals the flags of a game that stands).
        let dropped = seats
            .reserve(&["a"], series("s1", Some("g1")))
            .expect("its own game again");
        let committed = seats
            .reserve(&["b"], series("s1", Some("g1")))
            .expect("its own game again");
        seats.end_game("a", "g1");
        seats.end_game("b", "g1");
        assert_eq!(
            (seats.of("a"), seats.of("b")),
            (Some(series("s1", Some("g1"))), Some(series("s1", Some("g1")))),
            "an ending skips a pending seat"
        );
        drop(dropped);
        committed.commit();
        assert_eq!(
            (seats.of("a"), seats.of("b")),
            (Some(series("s1", Some("g1"))), Some(series("s1", Some("g1")))),
            "given back or committed, the retry leaves the ended game held"
        );
        assert_eq!(
            seats.reserve(&["a"], series("s1", Some("g2"))).map(drop),
            taken("a", series("s1", Some("g1"))),
            "the series' next game waits for the tick"
        );

        // The reaper's tick: the record has both back between games.
        let record: IndexMap<String, Seat> = [
            ("a".to_string(), series("s1", None)),
            ("b".to_string(), series("s1", None)),
        ]
        .into_iter()
        .collect();
        assert_eq!(
            seats.mark().settle(&record),
            vec![
                Drift {
                    profile: "a".to_string(),
                    ledger: Some(series("s1", Some("g1"))),
                    record: Some(series("s1", None)),
                },
                Drift {
                    profile: "b".to_string(),
                    ledger: Some(series("s1", Some("g1"))),
                    record: Some(series("s1", None)),
                },
            ]
        );
        held(&seats, &["a", "b"], series("s1", Some("g2")));
    }

    #[test]
    fn r1523000_settle_frees_and_adopts_but_leaves_what_moved_since_its_read() {
        let seats = Seats::default();
        held(&seats, &["ended"], game("m1"));
        held(&seats, &["moved"], game("m2"));
        let pending = seats.reserve(&["pending"], game("m3")).expect("free");
        let reading = seats.mark();
        // After the mark, as a commit or an ending lands mid-read.
        seats.end_game("moved", "m2");

        let record: IndexMap<String, Seat> = [
            ("moved".to_string(), game("m2")),
            ("adopted".to_string(), Seat::Duos("d1".to_string())),
        ]
        .into_iter()
        .collect();
        let drifts = reading.settle(&record);
        assert_eq!(
            drifts,
            vec![
                Drift {
                    profile: "adopted".to_string(),
                    ledger: None,
                    record: Some(Seat::Duos("d1".to_string())),
                },
                Drift {
                    profile: "ended".to_string(),
                    ledger: Some(game("m1")),
                    record: None,
                },
            ]
        );
        assert_eq!(seats.of("ended"), None);
        assert_eq!(seats.of("adopted"), Some(Seat::Duos("d1".to_string())));
        assert_eq!(
            seats.of("moved"),
            None,
            "what moved after the mark waits for the next tick"
        );
        assert_eq!(
            seats.of("pending"),
            Some(game("m3")),
            "a pending seat is left alone"
        );
        pending.commit();

        // The next tick, reading after all of the above.
        let reading = seats.mark();
        let record: IndexMap<String, Seat> = [
            ("adopted".to_string(), Seat::Duos("d1".to_string())),
            ("pending".to_string(), game("m3")),
        ]
        .into_iter()
        .collect();
        assert_eq!(reading.settle(&record), Vec::new());
    }

    #[test]
    fn r1523000_an_overlapping_reconcile_keeps_what_moved_after_the_older_read() {
        let seats = Seats::default();
        // The reaper's tick marks and reads: the person holds nothing yet.
        let older = seats.mark();
        // A door seats the person meanwhile.
        held(&seats, &["person"], Seat::Duos("d1".to_string()));
        // The matchmaker's release reads the seat and settles first.
        let newer = seats.mark();
        let seated: IndexMap<String, Seat> = [("person".to_string(), Seat::Duos("d1".to_string()))]
            .into_iter()
            .collect();
        assert_eq!(newer.settle(&seated), Vec::new());

        // The older read, from before the door, settles last: the live seat stays.
        assert_eq!(older.settle(&IndexMap::new()), Vec::new());
        assert_eq!(seats.of("person"), Some(Seat::Duos("d1".to_string())));

        // No read open: the stamps go, and a fresh read settles again.
        assert!(seats.lock().changed.is_empty());
        let fresh = seats.mark();
        assert_eq!(
            fresh.settle(&IndexMap::new()),
            vec![Drift {
                profile: "person".to_string(),
                ledger: Some(Seat::Duos("d1".to_string())),
                record: None,
            }]
        );
    }

    #[test]
    fn r1523000_a_reconcile_open_across_a_fill_leaves_what_the_fill_wrote() {
        let seats = Seats::default();
        held(&seats, &["gone"], game("m1"));
        let older = seats.mark();
        seats.fill([("filled".to_string(), game("m2"))].into_iter().collect());
        let stale: IndexMap<String, Seat> = [("gone".to_string(), game("m1"))].into_iter().collect();
        assert_eq!(older.settle(&stale), Vec::new());
        assert_eq!(seats.of("gone"), None);
        assert_eq!(seats.of("filled"), Some(game("m2")));
    }

    /// docs/implicit-states.md SL13: an end-to-end reseed boots the ledger again on a running server
    /// (`api/e2e.rs`), so a fill can meet a door's pending seat; the seat stays the door's.
    #[test]
    fn r1523000_a_fill_leaves_a_pending_seat_to_its_door() {
        let seats = Seats::default();
        held(&seats, &["kept"], game("m0"));
        let committing = seats.reserve(&["a"], game("m1")).expect("free");
        let dropping = seats.reserve(&["b"], game("m2")).expect("free");
        let retry = seats.reserve(&["kept"], game("m0")).expect("its own retry");
        // The wiped record holds none of them, and names `a` and `b` elsewhere.
        seats.fill(
            [("a".to_string(), game("m8")), ("b".to_string(), game("m9"))]
                .into_iter()
                .collect(),
        );
        assert_eq!(
            (seats.of("a"), seats.of("b"), seats.of("kept")),
            (Some(game("m1")), Some(game("m2")), Some(game("m0"))),
            "the fill overwrites no pending seat"
        );
        committing.commit();
        drop(dropping);
        drop(retry);
        assert_eq!(seats.of("a"), Some(game("m1")), "a commit holds it");
        assert_eq!(seats.of("b"), None, "a drop gives it back to what it held before");
        assert_eq!(
            seats.of("kept"),
            Some(game("m0")),
            "a retry given back leaves the seat held"
        );
    }

    #[test]
    fn r1523000_held_seats_reads_the_record() {
        let seated = |profile: &str, match_id: &str| SeatedProfile {
            profile_id: profile.to_string(),
            match_id: match_id.to_string(),
        };
        let record = held_seats(
            &[
                seated("solo", "m1"),
                seated("playing", "g2"),
                seated("elsewhere", "m9"),
                seated("both", "m5"),
            ],
            &[
                SeriesSeats {
                    id: "s1".to_string(),
                    sides: ["playing".to_string(), "picking".to_string()],
                    games: vec!["g1".to_string(), "g2".to_string()],
                },
                SeriesSeats {
                    id: "s2".to_string(),
                    sides: ["elsewhere".to_string(), "between".to_string()],
                    games: vec!["g7".to_string()],
                },
            ],
            &[DuosSeats {
                id: "d1".to_string(),
                people: vec!["both".to_string(), "duo".to_string()],
            }],
            &[("lobby".to_string(), "b1".to_string())],
        );
        let expected: IndexMap<String, Seat> = [
            ("solo", game("m1")),
            ("playing", series("s1", Some("g2"))),
            ("elsewhere", game("m9")),
            ("both", game("m5")),
            ("picking", series("s1", None)),
            ("between", series("s2", None)),
            ("duo", Seat::Duos("d1".to_string())),
            ("lobby", Seat::Battlegrounds("b1".to_string())),
        ]
        .into_iter()
        .map(|(profile, seat)| (profile.to_string(), seat))
        .collect();
        assert_eq!(record, expected);
    }

    #[test]
    fn r1523000_a_release_or_ending_that_changes_nothing_stamps_nothing() {
        let seats = Seats::default();
        held(&seats, &["a"], game("m1"));
        held(&seats, &["between"], series("s2", None));
        held(&seats, &["e"], game("me"));
        held(&seats, &["es"], series("s3", Some("g3")));
        held(&seats, &["f"], game("mf"));
        let _pending = seats.reserve(&["p"], game("mp")).expect("free");
        // Stamps from the setup go once no read needs them.
        drop(seats.mark());
        assert!(seats.lock().changed.is_empty());
        let clock = seats.lock().clock;

        // Each no-op below frees nothing, so it stamps nothing either.
        seats.release("ghost", &game("m1"));
        assert!(seats.lock().changed.is_empty());
        assert_eq!(seats.lock().clock, clock);
        seats.release("a", &game("other"));
        assert_eq!(seats.of("a"), Some(game("m1")));
        assert!(seats.lock().changed.is_empty());
        assert_eq!(seats.lock().clock, clock);
        seats.release("p", &game("mp"));
        assert_eq!(seats.of("p"), Some(game("mp")));
        assert!(seats.lock().changed.is_empty());
        assert_eq!(seats.lock().clock, clock);

        seats.end_game("ghost", "m1");
        assert!(seats.lock().changed.is_empty());
        assert_eq!(seats.lock().clock, clock);
        seats.end_game("a", "other");
        assert_eq!(seats.of("a"), Some(game("m1")));
        assert!(seats.lock().changed.is_empty());
        assert_eq!(seats.lock().clock, clock);
        seats.end_game("between", "g9");
        assert_eq!(seats.of("between"), Some(series("s2", None)));
        assert!(seats.lock().changed.is_empty());
        assert_eq!(seats.lock().clock, clock);
        seats.end_game("p", "mp");
        assert_eq!(seats.of("p"), Some(game("mp")));
        assert!(seats.lock().changed.is_empty());
        assert_eq!(seats.lock().clock, clock);

        // A call that frees still stamps exactly its own profile.
        seats.release("e", &game("me"));
        assert_eq!(seats.of("e"), None);
        {
            let inner = seats.lock();
            assert_eq!(inner.changed.len(), 1);
            assert_eq!(inner.changed.get("e"), Some(&(clock + 1)));
            assert_eq!(inner.clock, clock + 1);
        }
        drop(seats.mark());
        let clock = seats.lock().clock;
        seats.end_game("f", "mf");
        assert_eq!(seats.of("f"), None);
        {
            let inner = seats.lock();
            assert_eq!(inner.changed.len(), 1);
            assert_eq!(inner.changed.get("f"), Some(&(clock + 1)));
            assert_eq!(inner.clock, clock + 1);
        }
        drop(seats.mark());
        let clock = seats.lock().clock;
        seats.end_game("es", "g3");
        assert_eq!(seats.of("es"), Some(series("s3", None)));
        {
            let inner = seats.lock();
            assert_eq!(inner.changed.len(), 1);
            assert_eq!(inner.changed.get("es"), Some(&(clock + 1)));
            assert_eq!(inner.clock, clock + 1);
        }
    }

    #[test]
    fn r1523000_a_call_that_changes_nothing_leaves_drift_to_the_read_in_flight() {
        let seats = Seats::default();
        held(&seats, &["extra"], game("m_extra"));
        // "absent" drifts the other way: the record holds it, the ledger lacks it.
        let reading = seats.mark();
        seats.release("extra", &game("other"));
        seats.end_game("absent", "m_absent");
        assert_eq!(seats.of("extra"), Some(game("m_extra")));
        assert_eq!(seats.of("absent"), None);
        let record: IndexMap<String, Seat> = [("absent".to_string(), game("m_absent"))].into_iter().collect();
        assert_eq!(
            reading.settle(&record),
            vec![
                Drift {
                    profile: "absent".to_string(),
                    ledger: None,
                    record: Some(game("m_absent")),
                },
                Drift {
                    profile: "extra".to_string(),
                    ledger: Some(game("m_extra")),
                    record: None,
                },
            ]
        );
        assert_eq!(seats.of("extra"), None);
        assert_eq!(seats.of("absent"), Some(game("m_absent")));
    }

    #[test]
    fn r1523000_an_ending_of_a_seat_the_ledger_lacked_is_freed_by_the_next_tick() {
        let seats = Seats::default();
        drop(seats.mark());
        let reading = seats.mark();
        // The game ended after the read: the record it read still names the seat,
        // but the ledger never held it, so the ending frees nothing.
        seats.end_game("late", "m1");
        assert!(seats.lock().changed.is_empty());
        assert_eq!(seats.of("late"), None);
        let stale: IndexMap<String, Seat> = [("late".to_string(), game("m1"))].into_iter().collect();
        assert_eq!(
            reading.settle(&stale),
            vec![Drift {
                profile: "late".to_string(),
                ledger: None,
                record: Some(game("m1")),
            }]
        );
        assert_eq!(seats.of("late"), Some(game("m1")));
        // The next tick sees the cleared record and frees the adopted seat.
        let fresh = seats.mark();
        assert_eq!(
            fresh.settle(&IndexMap::new()),
            vec![Drift {
                profile: "late".to_string(),
                ledger: Some(game("m1")),
                record: None,
            }]
        );
        assert_eq!(seats.of("late"), None);
    }

    fn devices_seated(seats: &Seats, count: usize) {
        for n in 0..count {
            let id = format!("device-{n}");
            seats.note_devices([id.as_str()]);
            held(seats, &[&id], Seat::Battlegrounds(format!("b{n}")));
        }
    }

    #[test]
    fn r10417003_device_accounts_past_the_cap_get_no_seat_and_people_still_do() {
        let seats = Seats::default();
        devices_seated(&seats, DEVICE_ACCOUNTS_IN_GAMES_MAX - 1);
        seats.note_devices(["late", "later"]);
        let full = |profile: &str| {
            Err(Taken {
                profile: profile.to_string(),
                seat: None,
            })
        };
        assert_eq!(
            seats.reserve(&["late", "later"], game("m1")).map(drop),
            full("late"),
            "two at once are counted together"
        );
        assert_eq!(seats.of("late"), None, "a refusal seats nobody");

        // A pending reservation counts, and one given back does not.
        let lease = seats
            .reserve(&["late", "late"], game("m1"))
            .expect("the last seat");
        assert_eq!(seats.reserve(&["later"], game("m2")).map(drop), full("later"));
        drop(lease);
        held(&seats, &["late"], game("m1"));
        assert_eq!(
            seats.reserve(&["person", "later"], game("m2")).map(drop),
            full("later")
        );

        // People are never counted, and a device account keeps the seat it has.
        held(&seats, &["person", "other"], game("m3"));
        held(&seats, &["late", "third"], game("m1"));
        seats.end_game("late", "m1");
        held(&seats, &["later"], game("m2"));

        // A ledger refilled after a restart knows them from the record alone.
        let restarted = Seats::default();
        let record: IndexMap<String, Seat> = (0..DEVICE_ACCOUNTS_IN_GAMES_MAX)
            .map(|n| (format!("device-{n}"), Seat::Battlegrounds(format!("b{n}"))))
            .collect();
        restarted.note_devices(record.keys().map(String::as_str));
        restarted.fill(record);
        restarted.note_devices(["later"]);
        assert_eq!(restarted.reserve(&["later"], game("m2")).map(drop), full("later"));
        held(&restarted, &["person"], game("m2"));
    }
}
