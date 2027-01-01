//! The Duos co-op store (fullsend SPEC S6, B33, B34, B40, B42; migrations 0039, 0051, 0091 and 0097):
//! rooms, matches, logs and live matches' checkpoints (#4169) over Postgres or fake `FakeTables::duos`.
//! A 2v2's match row holds team B's people too (`b1`, `b2`, R3731002). Nonces logged at their own seq
//! return that row; other clashes error as `StoreError::SeqClash` (R776000). Timestamps are `i64` epoch ms.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use jackioh_engine::config::Difficulty;
use jackioh_engine::wire::{DUOS_SEATS, DuosAction, DuosActionBody, DuosSeat, DuosTeamRules};
use jackioh_engine::{Handicap, LeanPick};
use jackioh_shared::host::DuosTeamB;

use crate::db::store::{FrozenDeck, MatchCheckpointRow, StoreResult, Tx};

/// Frozen deck or random choice (S6, R253, R258, R1372, R924000).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum DuosChoice {
    Deck {
        deck: FrozenDeck,
        /// §9.4: catalog checked against (`update_required` on mismatch).
        #[serde(default)]
        catalog_version: String,
    },
    /// R924000: `lean` is the pick (`leanSet`).
    Random {
        #[serde(rename = "leanSet", default, skip_serializing_if = "Option::is_none")]
        lean: Option<LeanPick>,
    },
}

/// One row of `public.duos_rooms` (S6, B33, B34).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DuosRoom {
    pub code: String,
    pub host: String,
    pub guest: Option<String>,
    /// AI team tier (§9.9).
    pub difficulty: Difficulty,
    pub host_choice: DuosChoice,
    pub guest_choice: Option<DuosChoice>,
    pub match_id: Option<String>,
    pub created_at: i64,
    /// Expiry (`DUOS_ROOM_TTL_MS`, B34).
    pub expires_at: i64,
}

/// B33: atomic room claim outcome; tells blocks from unavailable (§13.9).
#[derive(Clone, Debug, PartialEq)]
pub enum DuosRoomClaimOutcome {
    Claimed(Box<DuosRoom>),
    Blocked,
    Unavailable,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SeatDecks {
    pub a1: Vec<String>,
    pub a2: Vec<String>,
    pub b1: Vec<String>,
    pub b2: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TeamRules {
    pub a: DuosTeamRules,
    pub b: DuosTeamRules,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SeatHandicaps {
    pub a1: Option<Handicap>,
    pub a2: Option<Handicap>,
    pub b1: Option<Handicap>,
    pub b2: Option<Handicap>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DuosMatchOptions {
    pub decks: SeatDecks,
    /// R433: the seats whose deck was dealt rather than built (a person's random deck; never an AI's).
    pub dealt: Vec<DuosSeat>,
    pub teams: TeamRules,
    pub handicaps: SeatHandicaps,
    /// R767000: catalog version the match was dealt and played on.
    #[serde(default)]
    pub catalog_version: String,
    /// R3731002: who plays team B; written only for a 2v2, so a co-op match's options read as before.
    #[serde(default, skip_serializing_if = "DuosTeamB::is_ai")]
    pub team_b: DuosTeamB,
}

/// One row of `public.duos_matches` (S6, B40, B42).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DuosMatch {
    pub id: String,
    pub seed: String,
    /// Host seat (cleared on a deleted account after the match ends, R1497000).
    pub a1: String,
    pub a2: String,
    /// R3731002: team B's people in a 2v2 (migration 0091); empty for the AI team, cleared on a deleted
    /// account as a1's is.
    #[serde(default)]
    pub b1: String,
    #[serde(default)]
    pub b2: String,
    /// The AI team's tier; a 2v2 stores `easy`, which nothing reads (R3731002).
    pub difficulty: Difficulty,
    pub options: DuosMatchOptions,
    pub created_at: i64,
    pub ended_at: Option<i64>,
    pub result: Option<Value>,
}

impl DuosMatch {
    pub fn team_b(&self) -> DuosTeamB {
        self.options.team_b
    }

    pub fn profile_at(&self, seat: DuosSeat) -> &str {
        match seat {
            DuosSeat::A1 => &self.a1,
            DuosSeat::A2 => &self.a2,
            DuosSeat::B1 => &self.b1,
            DuosSeat::B2 => &self.b2,
        }
    }

    pub fn people(&self) -> Vec<(DuosSeat, &str)> {
        self.team_b()
            .people()
            .iter()
            .map(|seat| (*seat, self.profile_at(*seat)))
            .collect()
    }

    pub fn seat_of(&self, profile_id: &str) -> Option<DuosSeat> {
        if profile_id.is_empty() {
            return None;
        }
        DUOS_SEATS
            .into_iter()
            .find(|seat| self.profile_at(*seat) == profile_id)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DuosActionRow {
    pub match_id: String,
    pub seq: i64,
    pub nonce: String,
    pub action: Value,
    pub at: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DuosTables {
    pub rooms: Vec<DuosRoom>,
    pub matches: Vec<DuosMatch>,
    pub actions: Vec<DuosActionRow>,
    /// #4169: migration 0097's `public.duos_match_checkpoints`, at most one row per live match.
    pub checkpoints: Vec<MatchCheckpointRow>,
}

#[derive(Serialize)]
struct LoggedRef<'a> {
    seat: DuosSeat,
    nonce: &'a str,
    body: &'a DuosActionBody,
}

#[derive(Deserialize)]
struct Logged {
    seat: DuosSeat,
    nonce: String,
    body: DuosActionBody,
}

pub fn action_json(seat: DuosSeat, nonce: &str, body: &DuosActionBody) -> Result<Value, serde_json::Error> {
    serde_json::to_value(LoggedRef { seat, nonce, body })
}

pub fn action_of(value: &Value) -> Result<DuosAction, serde_json::Error> {
    let logged = Logged::deserialize(value)?;
    Ok(DuosAction {
        seat: logged.seat,
        nonce: logged.nonce,
        body: logged.body,
        judged: Vec::new(),
    })
}

pub fn seat_of_logged(value: &Value) -> Option<DuosSeat> {
    value.get("seat")?.as_str()?.parse::<DuosSeat>().ok()
}

macro_rules! duos_dispatch {
    ($self:ident, $name:ident ( $($arg:expr),* $(,)? )) => {
        match $self {
            Tx::Pg(t) => pg::$name(t, $($arg),*).await,
            Tx::Fake(f) => fake::$name(f, $($arg),*),
        }
    };
}

impl Tx<'_> {
    /// B33: a new room. False when the code is held (the caller mints another).
    pub async fn duos_rooms_create(&mut self, room: &DuosRoom) -> StoreResult<bool> {
        duos_dispatch!(self, rooms_create(room))
    }

    pub async fn duos_rooms_get(&mut self, code: &str) -> StoreResult<Option<DuosRoom>> {
        duos_dispatch!(self, rooms_get(code))
    }

    /// B33's atomic single-claim: claims an unjoined, unexpired room if unblocked (§13.9); the same
    /// statement tells blocks from other refusals.
    pub async fn duos_rooms_claim(
        &mut self,
        code: &str,
        guest: &str,
        guest_choice: &DuosChoice,
        match_id: &str,
        at: i64,
    ) -> StoreResult<DuosRoomClaimOutcome> {
        duos_dispatch!(self, rooms_claim(code, guest, guest_choice, match_id, at))
    }

    pub async fn duos_rooms_delete(&mut self, code: &str, host: &str) -> StoreResult<bool> {
        duos_dispatch!(self, rooms_delete(code, host))
    }

    /// B34: deletes unjoined rooms expired at `unjoined_before` and joined at `joined_before`.
    pub async fn duos_rooms_reap(&mut self, unjoined_before: i64, joined_before: i64) -> StoreResult<u64> {
        duos_dispatch!(self, rooms_reap(unjoined_before, joined_before))
    }

    /// R890000, R1047002: counts a host's unjoined unexpired rooms (`MAX_OPEN_ROOMS_PER_HOST`).
    pub async fn duos_rooms_count_open_by_host(&mut self, host: &str, at: i64) -> StoreResult<i64> {
        duos_dispatch!(self, rooms_count_open_by_host(host, at))
    }

    pub async fn duos_matches_create(&mut self, row: &DuosMatch) -> StoreResult<()> {
        duos_dispatch!(self, matches_create(row))
    }

    pub async fn duos_matches_get(&mut self, match_id: &str) -> StoreResult<Option<DuosMatch>> {
        duos_dispatch!(self, matches_get(match_id))
    }

    /// B50, R2881000 (#10759): whether `viewer` may watch `friend` in co-op `match_id`, as one read:
    /// friends with neither blocking the other, a live game seating the friend (team B's people as
    /// team A's, R3731002) but not the viewer, and no block either way between the viewer and the
    /// friend's teammate. A block with anyone else stays ignorable, as #4685 decided. A self-watch, a
    /// non-uuid id, an unknown or ended game, or a deleted seat answers false, as `watchable_in`'s
    /// sequential reads do.
    pub async fn duos_matches_may_watch(
        &mut self,
        viewer: &str,
        friend: &str,
        match_id: &str,
    ) -> StoreResult<bool> {
        duos_dispatch!(self, may_watch(viewer, friend, match_id))
    }

    pub async fn duos_matches_live_for(&mut self, profile_id: &str) -> StoreResult<Option<String>> {
        duos_dispatch!(self, matches_live_for(profile_id))
    }

    pub async fn duos_matches_live(&mut self) -> StoreResult<Vec<String>> {
        duos_dispatch!(self, matches_live())
    }

    /// Every live co-op match in full, in `duos_matches_live`'s order, in one statement (#6602).
    pub async fn duos_matches_live_full(&mut self) -> StoreResult<Vec<DuosMatch>> {
        duos_dispatch!(self, matches_live_full())
    }

    /// #4169: stores the match's checkpoint, only while the match is live and its log holds `row.seq` under
    /// `row.nonce`, replacing an earlier seq's only. Returns whether it was stored.
    pub async fn duos_matches_put_checkpoint(&mut self, row: &MatchCheckpointRow) -> StoreResult<bool> {
        duos_dispatch!(self, matches_put_checkpoint(row))
    }

    pub async fn duos_matches_checkpoint(
        &mut self,
        match_id: &str,
    ) -> StoreResult<Option<MatchCheckpointRow>> {
        duos_dispatch!(self, matches_checkpoint(match_id))
    }

    /// B40: writes result and `ended_at` once (first write stands) and drops the match's checkpoint (#4169).
    pub async fn duos_matches_finish(
        &mut self,
        match_id: &str,
        result: &Value,
        at: i64,
    ) -> StoreResult<bool> {
        duos_dispatch!(self, matches_finish(match_id, result, at))
    }

    /// B40: appends one row (idempotent on a duplicate nonce at the same seq; else `SeqClash`, R776000).
    pub async fn duos_actions_append(&mut self, row: &DuosActionRow) -> StoreResult<()> {
        duos_dispatch!(self, actions_append(row))
    }

    pub async fn duos_actions(&mut self, match_id: &str) -> StoreResult<Vec<DuosActionRow>> {
        duos_dispatch!(self, actions(match_id))
    }

    pub async fn duos_actions_purge(&mut self, ended_before: i64) -> StoreResult<u64> {
        duos_dispatch!(self, actions_purge(ended_before))
    }
}

/// Migrations 0051 and 0091: a profile seated in a live co-op match or 2v2 cannot be deleted (R1497000).
pub fn refuse_live_seat(tables: &DuosTables, profile_id: &str) -> StoreResult<()> {
    match tables
        .matches
        .iter()
        .find(|row| row.ended_at.is_none() && row.seat_of(profile_id).is_some())
    {
        Some(row) => Err(format!(
            "duos_matches_seats_filled_unless_over_check: profile {profile_id} holds a seat in live co-op match {}",
            row.id
        )
        .into()),
        None => Ok(()),
    }
}

/// Cascade delete for rooms (0039), set null for seats (0051); the match stays for the teammate (R1497000).
pub fn remove_duos_rows(tables: &mut DuosTables, profile_id: &str) {
    tables
        .rooms
        .retain(|room| room.host != profile_id && room.guest.as_deref() != Some(profile_id));
    for row in tables.matches.iter_mut() {
        for seat in [&mut row.a1, &mut row.a2, &mut row.b1, &mut row.b2] {
            if *seat == profile_id {
                seat.clear();
            }
        }
    }
}

mod pg {
    use serde_json::Value;
    use sqlx::Row;
    use sqlx::postgres::PgRow;
    use time::OffsetDateTime;

    use jackioh_engine::config::Difficulty;

    use super::{DuosActionRow, DuosChoice, DuosMatch, DuosRoom, DuosRoomClaimOutcome};
    use crate::auth::is_uuid;
    use crate::db::store::MatchCheckpointRow;
    // `db::pg`'s helpers: every method re-stamps its subject first (`run_as`), so it runs as
    // `service_role` with `request.jwt.claim.sub` the profile the call is about (or none).
    use crate::db::pg::{PgTx, json, ms_of, run_as, uuid_text, uuid_text_or_null};
    use crate::db::store::StoreError;
    use crate::seal::{self, EngineKeys};

    fn difficulty_of(text: &str) -> Result<Difficulty, StoreError> {
        text.parse::<Difficulty>().map_err(StoreError::Other)
    }

    macro_rules! room_columns {
        () => {
            "code, host, guest, difficulty, host_choice, guest_choice, match_id, created_at, expires_at"
        };
    }

    fn room_of(row: &PgRow) -> Result<DuosRoom, StoreError> {
        let guest_choice: Option<Value> = row.try_get("guest_choice")?;
        Ok(DuosRoom {
            code: row.try_get("code")?,
            host: uuid_text(row, "host")?,
            guest: uuid_text_or_null(row, "guest")?,
            difficulty: difficulty_of(&row.try_get::<String, _>("difficulty")?)?,
            host_choice: serde_json::from_value(row.try_get::<Value, _>("host_choice")?)?,
            guest_choice: guest_choice
                .map(serde_json::from_value::<DuosChoice>)
                .transpose()?,
            match_id: uuid_text_or_null(row, "match_id")?,
            created_at: ms_of(row.try_get("created_at")?),
            expires_at: ms_of(row.try_get("expires_at")?),
        })
    }

    macro_rules! match_columns {
        () => {
            "id, seed, a1, a2, b1, b2, difficulty, options, created_at, ended_at, result"
        };
    }

    fn match_of(keys: &EngineKeys, row: &PgRow) -> Result<DuosMatch, StoreError> {
        let ended_at: Option<OffsetDateTime> = row.try_get("ended_at")?;
        let id = uuid_text(row, "id")?;
        // Sealed (#5717, R5717000).
        let seed = keys
            .open_text(seal::DUOS_MATCH_SEED, &id, &row.try_get::<Vec<u8>, _>("seed")?)
            .map_err(StoreError::from)?;
        Ok(DuosMatch {
            id,
            seed,
            // R1497000: a deleted account's seat (migration 0051) reads back empty, as a 1v1 seat does.
            a1: uuid_text_or_null(row, "a1")?.unwrap_or_default(),
            a2: uuid_text_or_null(row, "a2")?.unwrap_or_default(),
            b1: uuid_text_or_null(row, "b1")?.unwrap_or_default(),
            b2: uuid_text_or_null(row, "b2")?.unwrap_or_default(),
            difficulty: difficulty_of(&row.try_get::<String, _>("difficulty")?)?,
            options: serde_json::from_value(row.try_get::<Value, _>("options")?)?,
            created_at: ms_of(row.try_get("created_at")?),
            ended_at: ended_at.map(ms_of),
            result: row.try_get("result")?,
        })
    }

    pub async fn rooms_create(t: &mut PgTx<'_>, room: &DuosRoom) -> Result<bool, StoreError> {
        run_as(t, Some(room.host.as_str())).await?;
        let done = sqlx::query(
            "insert into public.duos_rooms (code, host, difficulty, host_choice, created_at, expires_at)
             values ($1::text, $2::uuid, $3::text, $4::jsonb,
                     to_timestamp($5::double precision / 1000.0),
                     to_timestamp($6::double precision / 1000.0))
             on conflict (code) do nothing",
        )
        .bind(room.code.as_str())
        .bind(room.host.as_str())
        .bind(room.difficulty.as_str())
        .bind(json(&room.host_choice)?)
        .bind(room.created_at)
        .bind(room.expires_at)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    pub async fn rooms_get(t: &mut PgTx<'_>, code: &str) -> Result<Option<DuosRoom>, StoreError> {
        run_as(t, None).await?;
        let row = sqlx::query(concat!(
            "select ",
            room_columns!(),
            " from public.duos_rooms where code = $1::text"
        ))
        .bind(code)
        .fetch_optional(&mut **t)
        .await?;
        row.as_ref().map(room_of).transpose()
    }

    /// B33: atomic claim reporting blocks from statement snapshot (§13.9).
    pub async fn rooms_claim(
        t: &mut PgTx<'_>,
        code: &str,
        guest: &str,
        guest_choice: &DuosChoice,
        match_id: &str,
        at: i64,
    ) -> Result<DuosRoomClaimOutcome, StoreError> {
        run_as(t, Some(guest)).await?;
        let row = sqlx::query(concat!(
            "with blocked as materialized (
                 select ",
            room_columns!(),
            " from public.duos_rooms
                   where code = $1::text
                     and guest is null
                     and host <> $2::uuid
                     and expires_at > to_timestamp($5::double precision / 1000.0)
                     and exists (
                           select 1 from public.blocks b
                            where (b.blocker = duos_rooms.host and b.blocked = $2::uuid)
                               or (b.blocker = $2::uuid and b.blocked = duos_rooms.host))
             ), claimed as (
                 update public.duos_rooms
                    set guest = $2::uuid, guest_choice = $3::jsonb, match_id = $4::uuid
                  where code = $1::text
                    and guest is null
                    and host <> $2::uuid
                    and expires_at > to_timestamp($5::double precision / 1000.0)
                    and not exists (select 1 from blocked)
              returning ",
            room_columns!(),
            ")
             select 'claimed'::text as claim_outcome, ",
            room_columns!(),
            " from claimed
             union all
             select 'blocked'::text as claim_outcome, ",
            room_columns!(),
            " from blocked
             limit 1"
        ))
        .bind(code)
        .bind(guest)
        .bind(json(guest_choice)?)
        .bind(match_id)
        .bind(at)
        .fetch_optional(&mut **t)
        .await?;
        let Some(row) = row else {
            return Ok(DuosRoomClaimOutcome::Unavailable);
        };
        let outcome: String = row.try_get("claim_outcome")?;
        match outcome.as_str() {
            "claimed" => Ok(DuosRoomClaimOutcome::Claimed(Box::new(room_of(&row)?))),
            "blocked" => Ok(DuosRoomClaimOutcome::Blocked),
            outcome => Err(StoreError::from(format!(
                "unknown duos room claim outcome {outcome}"
            ))),
        }
    }

    pub async fn rooms_delete(t: &mut PgTx<'_>, code: &str, host: &str) -> Result<bool, StoreError> {
        run_as(t, Some(host)).await?;
        if !is_uuid(host) {
            return Ok(false);
        }
        let done = sqlx::query(
            "delete from public.duos_rooms where code = $1::text and host = $2::uuid and guest is null",
        )
        .bind(code)
        .bind(host)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    pub async fn rooms_reap(
        t: &mut PgTx<'_>,
        unjoined_before: i64,
        joined_before: i64,
    ) -> Result<u64, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query(
            "delete from public.duos_rooms
              where (guest is null and expires_at <= to_timestamp($1::double precision / 1000.0))
                 or (guest is not null and expires_at <= to_timestamp($2::double precision / 1000.0))",
        )
        .bind(unjoined_before)
        .bind(joined_before)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected())
    }

    pub async fn rooms_count_open_by_host(t: &mut PgTx<'_>, host: &str, at: i64) -> Result<i64, StoreError> {
        run_as(t, Some(host)).await?;
        if !is_uuid(host) {
            return Ok(0);
        }
        let row = sqlx::query(
            "select count(*)::bigint as n from public.duos_rooms
              where host = $1::uuid and guest is null
                and expires_at > to_timestamp($2::double precision / 1000.0)",
        )
        .bind(host)
        .bind(at)
        .fetch_one(&mut **t)
        .await?;
        Ok(row.try_get::<i64, _>("n")?)
    }

    pub async fn matches_create(t: &mut PgTx<'_>, row: &DuosMatch) -> Result<(), StoreError> {
        run_as(t, None).await?;
        let seed = t
            .keys
            .seal_text(seal::DUOS_MATCH_SEED, &row.id, &row.seed)
            .map_err(StoreError::from)?;
        sqlx::query(
            "insert into public.duos_matches (id, seed, a1, a2, b1, b2, difficulty, options, created_at)
             values ($1::uuid, $2::bytea, $3::uuid, $4::uuid, $5::uuid, $6::uuid, $7::text, $8::jsonb,
                     to_timestamp($9::double precision / 1000.0))",
        )
        .bind(row.id.as_str())
        .bind(seed)
        .bind(row.a1.as_str())
        .bind(row.a2.as_str())
        // R3731002: the AI team's seats hold no profile.
        .bind(Some(row.b1.as_str()).filter(|id| !id.is_empty()))
        .bind(Some(row.b2.as_str()).filter(|id| !id.is_empty()))
        .bind(row.difficulty.as_str())
        .bind(json(&row.options)?)
        .bind(row.created_at)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn matches_get(t: &mut PgTx<'_>, match_id: &str) -> Result<Option<DuosMatch>, StoreError> {
        run_as(t, None).await?;
        if !is_uuid(match_id) {
            return Ok(None);
        }
        let row = sqlx::query(concat!(
            "select ",
            match_columns!(),
            " from public.duos_matches where id = $1::uuid"
        ))
        .bind(match_id)
        .fetch_optional(&mut **t)
        .await?;
        row.as_ref().map(|row| match_of(&t.keys, row)).transpose()
    }

    /// B50, R2881000 (#10759): `watchable_in`'s co-op checks as one statement. The teammate is the
    /// friend's seat's pair (A1 ↔ A2, B1 ↔ B2) in seat order, as `DuosMatch::seat_of` finds it; a
    /// deleted teammate seat is null and matches no block, as `blocks_between` answers it. `is
    /// distinct from` keeps the AI team's null seats from turning the viewer check null.
    pub async fn may_watch(
        t: &mut PgTx<'_>,
        viewer: &str,
        friend: &str,
        match_id: &str,
    ) -> Result<bool, StoreError> {
        if ![viewer, friend, match_id].into_iter().all(is_uuid) {
            return Ok(false);
        }
        run_as(t, Some(viewer)).await?;
        let allowed: bool = sqlx::query_scalar(
            "select exists (
               select 1 from public.duos_matches d
                where d.id = $3::uuid and d.ended_at is null
                  and (d.a1 = $2::uuid or d.a2 = $2::uuid or d.b1 = $2::uuid or d.b2 = $2::uuid)
                  and $1::uuid is distinct from d.a1
                  and $1::uuid is distinct from d.a2
                  and $1::uuid is distinct from d.b1
                  and $1::uuid is distinct from d.b2
                  and exists (select 1 from public.friendships f
                               where f.a = least($1::uuid, $2::uuid)
                                 and f.b = greatest($1::uuid, $2::uuid))
                  and not exists (select 1 from public.blocks k
                                   where (k.blocker = $1::uuid and k.blocked = $2::uuid)
                                      or (k.blocker = $2::uuid and k.blocked = $1::uuid))
                  and not exists (
                    select 1 from public.blocks k
                     where (k.blocker = $1::uuid
                            and k.blocked = case when d.a1 = $2::uuid then d.a2
                                                 when d.a2 = $2::uuid then d.a1
                                                 when d.b1 = $2::uuid then d.b2
                                                 when d.b2 = $2::uuid then d.b1 end)
                        or (k.blocked = $1::uuid
                            and k.blocker = case when d.a1 = $2::uuid then d.a2
                                                 when d.a2 = $2::uuid then d.a1
                                                 when d.b1 = $2::uuid then d.b2
                                                 when d.b2 = $2::uuid then d.b1 end)))",
        )
        .bind(viewer)
        .bind(friend)
        .bind(match_id)
        .fetch_one(&mut **t)
        .await?;
        Ok(allowed)
    }

    pub async fn matches_live_for(t: &mut PgTx<'_>, profile_id: &str) -> Result<Option<String>, StoreError> {
        run_as(t, Some(profile_id)).await?;
        if !is_uuid(profile_id) {
            return Ok(None);
        }
        let row = sqlx::query(
            "select id from public.duos_matches
              where (a1 = $1::uuid or a2 = $1::uuid or b1 = $1::uuid or b2 = $1::uuid)
                and ended_at is null
              order by created_at desc, id
              limit 1",
        )
        .bind(profile_id)
        .fetch_optional(&mut **t)
        .await?;
        row.as_ref().map(|row| uuid_text(row, "id")).transpose()
    }

    pub async fn matches_live(t: &mut PgTx<'_>) -> Result<Vec<String>, StoreError> {
        run_as(t, None).await?;
        let rows =
            sqlx::query("select id from public.duos_matches where ended_at is null order by created_at, id")
                .fetch_all(&mut **t)
                .await?;
        rows.iter().map(|row| uuid_text(row, "id")).collect()
    }

    pub async fn matches_live_full(t: &mut PgTx<'_>) -> Result<Vec<DuosMatch>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(concat!(
            "select ",
            match_columns!(),
            " from public.duos_matches where ended_at is null order by created_at, id"
        ))
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(|row| match_of(&t.keys, row)).collect()
    }

    pub async fn matches_finish(
        t: &mut PgTx<'_>,
        match_id: &str,
        result: &Value,
        at: i64,
    ) -> Result<bool, StoreError> {
        run_as(t, None).await?;
        if !is_uuid(match_id) {
            return Ok(false);
        }
        let done = sqlx::query(
            "update public.duos_matches
                set result = $2::jsonb, ended_at = to_timestamp($3::double precision / 1000.0)
              where id = $1::uuid and ended_at is null",
        )
        .bind(match_id)
        .bind(json(result)?)
        .bind(at)
        .execute(&mut **t)
        .await?;
        // #4169: an ended match is never rebuilt from its checkpoint, so it goes with the ending.
        sqlx::query("delete from public.duos_match_checkpoints where match_id = $1::uuid")
            .bind(match_id)
            .execute(&mut **t)
            .await?;
        Ok(done.rows_affected() == 1)
    }

    /// #4169: one statement, so the guards and the write cannot come apart (as `db::pg`'s 1v1 one).
    pub async fn matches_put_checkpoint(
        t: &mut PgTx<'_>,
        row: &MatchCheckpointRow,
    ) -> Result<bool, StoreError> {
        run_as(t, None).await?;
        if !is_uuid(&row.match_id) {
            return Ok(false);
        }
        let body = t
            .keys
            .seal_text(seal::DUOS_MATCH_CHECKPOINT, &row.match_id, &row.body)
            .map_err(StoreError::from)?;
        let done = sqlx::query(
            "insert into public.duos_match_checkpoints
               (match_id, seq, nonce, catalog_version, rules, checkpoint_version, body, body_hash, at)
             select $1::uuid, $2::bigint, $3::text, $4::text, $5::text, $6::integer, $7::bytea, $8::text,
                    to_timestamp($9::double precision / 1000.0)
              where exists (select 1 from public.duos_matches m where m.id = $1::uuid and m.ended_at is null)
                and exists (select 1 from public.duos_match_actions a
                             where a.match_id = $1::uuid and a.seq = $2::bigint and a.nonce = $3::text)
             on conflict (match_id) do update set
               seq = excluded.seq, nonce = excluded.nonce, catalog_version = excluded.catalog_version,
               rules = excluded.rules, checkpoint_version = excluded.checkpoint_version, body = excluded.body,
               body_hash = excluded.body_hash, at = excluded.at
              where public.duos_match_checkpoints.seq < excluded.seq",
        )
        .bind(row.match_id.as_str())
        .bind(row.seq)
        .bind(row.nonce.as_str())
        .bind(row.catalog_version.as_str())
        .bind(row.rules.as_str())
        .bind(row.checkpoint_version)
        .bind(body)
        .bind(row.body_hash.as_str())
        .bind(row.at)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() > 0)
    }

    pub async fn matches_checkpoint(
        t: &mut PgTx<'_>,
        match_id: &str,
    ) -> Result<Option<MatchCheckpointRow>, StoreError> {
        run_as(t, None).await?;
        if !is_uuid(match_id) {
            return Ok(None);
        }
        let row = sqlx::query(
            "select seq, nonce, catalog_version, rules, checkpoint_version, body, body_hash, at
               from public.duos_match_checkpoints where match_id = $1::uuid",
        )
        .bind(match_id)
        .fetch_optional(&mut **t)
        .await?;
        row.map(|row| -> Result<MatchCheckpointRow, StoreError> {
            Ok(MatchCheckpointRow {
                match_id: match_id.to_string(),
                seq: row.try_get("seq")?,
                nonce: row.try_get("nonce")?,
                catalog_version: row.try_get("catalog_version")?,
                rules: row.try_get("rules")?,
                checkpoint_version: row.try_get("checkpoint_version")?,
                body: t
                    .keys
                    .open_text(
                        seal::DUOS_MATCH_CHECKPOINT,
                        match_id,
                        &row.try_get::<Vec<u8>, _>("body")?,
                    )
                    .map_err(StoreError::from)?,
                body_hash: row.try_get("body_hash")?,
                at: ms_of(row.try_get("at")?),
            })
        })
        .transpose()
    }

    pub async fn actions_append(t: &mut PgTx<'_>, row: &DuosActionRow) -> Result<(), StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query(
            "insert into public.duos_match_actions (match_id, seq, nonce, action, created_at)
             values ($1::uuid, $2::bigint, $3::text, $4::jsonb,
                     to_timestamp($5::double precision / 1000.0))
             on conflict do nothing",
        )
        .bind(row.match_id.as_str())
        .bind(row.seq)
        .bind(row.nonce.as_str())
        .bind(json(&row.action)?)
        .bind(row.at)
        .execute(&mut **t)
        .await?;
        if done.rows_affected() == 1 {
            return Ok(());
        }
        let held = sqlx::query(
            "select seq, nonce from public.duos_match_actions
              where match_id = $1::uuid and (seq = $2::bigint or nonce = $3::text)",
        )
        .bind(row.match_id.as_str())
        .bind(row.seq)
        .bind(row.nonce.as_str())
        .fetch_all(&mut **t)
        .await?;
        let same = held.iter().any(|existing| {
            existing.try_get::<i64, _>("seq").ok() == Some(row.seq)
                && existing.try_get::<String, _>("nonce").ok().as_deref() == Some(row.nonce.as_str())
        });
        if same {
            return Ok(());
        }
        Err(StoreError::SeqClash(format!(
            "duos_match_actions is append-only: seq {} or nonce {} is taken",
            row.seq, row.nonce
        )))
    }

    pub async fn actions_purge(t: &mut PgTx<'_>, ended_before: i64) -> Result<u64, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query(
            "delete from public.duos_match_actions a
              using public.duos_matches m
              where a.match_id = m.id
                and m.ended_at < to_timestamp($1::double precision / 1000.0)",
        )
        .bind(ended_before)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected())
    }

    pub async fn actions(t: &mut PgTx<'_>, match_id: &str) -> Result<Vec<DuosActionRow>, StoreError> {
        run_as(t, None).await?;
        if !is_uuid(match_id) {
            return Ok(Vec::new());
        }
        let rows = sqlx::query(
            "select seq, nonce, action, created_at from public.duos_match_actions
              where match_id = $1::uuid order by seq",
        )
        .bind(match_id)
        .fetch_all(&mut **t)
        .await?;
        rows.iter()
            .map(|row| -> Result<DuosActionRow, StoreError> {
                Ok(DuosActionRow {
                    match_id: match_id.to_string(),
                    seq: row.try_get("seq")?,
                    nonce: row.try_get("nonce")?,
                    action: row.try_get("action")?,
                    at: ms_of(row.try_get("created_at")?),
                })
            })
            .collect()
    }
}

mod fake {
    use serde_json::Value;

    use super::{DuosActionRow, DuosChoice, DuosMatch, DuosRoom, DuosRoomClaimOutcome, DuosTables};
    use crate::db::fake::FakeTx;
    use crate::db::store::{MatchCheckpointRow, StoreError};

    fn call<'t>(f: &'t mut FakeTx<'_>, method: &str) -> Result<&'t mut DuosTables, StoreError> {
        crate::db::fake::call(f, method)?;
        Ok(&mut f.tables().duos)
    }

    pub fn rooms_create(f: &mut FakeTx<'_>, room: &DuosRoom) -> Result<bool, StoreError> {
        let tables = call(f, "duos.rooms.create")?;
        if tables.rooms.iter().any(|held| held.code == room.code) {
            return Ok(false);
        }
        tables.rooms.push(DuosRoom {
            guest: None,
            guest_choice: None,
            match_id: None,
            ..room.clone()
        });
        Ok(true)
    }

    pub fn rooms_get(f: &mut FakeTx<'_>, code: &str) -> Result<Option<DuosRoom>, StoreError> {
        let tables = call(f, "duos.rooms.get")?;
        Ok(tables.rooms.iter().find(|room| room.code == code).cloned())
    }

    pub fn rooms_claim(
        f: &mut FakeTx<'_>,
        code: &str,
        guest: &str,
        guest_choice: &DuosChoice,
        match_id: &str,
        at: i64,
    ) -> Result<DuosRoomClaimOutcome, StoreError> {
        call(f, "duos.rooms.claim")?;
        let tables = f.tables();
        let blocks = &tables.social.blocks;
        let Some(room) = tables.duos.rooms.iter_mut().find(|room| {
            room.code == code && room.guest.is_none() && room.host != guest && room.expires_at > at
        }) else {
            return Ok(DuosRoomClaimOutcome::Unavailable);
        };
        // §13.9: report blocks from snapshot read.
        if blocks.iter().any(|block| {
            (block.blocker == room.host && block.blocked == guest)
                || (block.blocker == guest && block.blocked == room.host)
        }) {
            return Ok(DuosRoomClaimOutcome::Blocked);
        }
        room.guest = Some(guest.to_string());
        room.guest_choice = Some(guest_choice.clone());
        room.match_id = Some(match_id.to_string());
        Ok(DuosRoomClaimOutcome::Claimed(Box::new(room.clone())))
    }

    pub fn rooms_delete(f: &mut FakeTx<'_>, code: &str, host: &str) -> Result<bool, StoreError> {
        let tables = call(f, "duos.rooms.delete")?;
        let before = tables.rooms.len();
        tables
            .rooms
            .retain(|room| !(room.code == code && room.host == host && room.guest.is_none()));
        Ok(tables.rooms.len() != before)
    }

    pub fn rooms_reap(
        f: &mut FakeTx<'_>,
        unjoined_before: i64,
        joined_before: i64,
    ) -> Result<u64, StoreError> {
        let tables = call(f, "duos.rooms.reap")?;
        let before = tables.rooms.len();
        tables.rooms.retain(|room| match room.guest {
            None => room.expires_at > unjoined_before,
            Some(_) => room.expires_at > joined_before,
        });
        Ok((before - tables.rooms.len()) as u64)
    }

    pub fn rooms_count_open_by_host(f: &mut FakeTx<'_>, host: &str, at: i64) -> Result<i64, StoreError> {
        let tables = call(f, "duos.rooms.countOpenByHost")?;
        Ok(tables
            .rooms
            .iter()
            .filter(|room| room.host == host && room.guest.is_none() && room.expires_at > at)
            .count() as i64)
    }

    pub fn matches_create(f: &mut FakeTx<'_>, row: &DuosMatch) -> Result<(), StoreError> {
        let tables = call(f, "duos.matches.create")?;
        if tables.matches.iter().any(|held| held.id == row.id) {
            return Err(StoreError::from("duplicate duos match"));
        }
        tables.matches.push(DuosMatch {
            ended_at: None,
            result: None,
            ..row.clone()
        });
        Ok(())
    }

    pub fn matches_get(f: &mut FakeTx<'_>, match_id: &str) -> Result<Option<DuosMatch>, StoreError> {
        let tables = call(f, "duos.matches.get")?;
        Ok(tables.matches.iter().find(|row| row.id == match_id).cloned())
    }

    /// B50, R2881000 (#10759): `watchable_in`'s co-op checks as one call, judging the same seats the
    /// sequential reads judge (`seat_of`, the teammate pair). A block with anyone but the teammate
    /// stays ignorable, as #4685 decided.
    pub fn may_watch(
        f: &mut FakeTx<'_>,
        viewer: &str,
        friend: &str,
        match_id: &str,
    ) -> Result<bool, StoreError> {
        crate::db::fake::call(f, "duos.mayWatch")?;
        let tables = f.tables();
        // No `is_uuid` guard, as `battlegrounds_may_watch`'s fake has none: a probe id matches no row.
        if viewer == friend {
            return Ok(false);
        }
        // `friendships` holds the pair least-first, which no self-pair ever is.
        let (a, b) = if viewer < friend {
            (viewer, friend)
        } else {
            (friend, viewer)
        };
        if !tables
            .social
            .friendships
            .iter()
            .any(|row| row.a == a && row.b == b)
        {
            return Ok(false);
        }
        let blocked =
            |x: &str, y: &str| {
                tables.social.blocks.iter().any(|row| {
                    (row.blocker == x && row.blocked == y) || (row.blocker == y && row.blocked == x)
                })
            };
        if blocked(viewer, friend) {
            return Ok(false);
        }
        let Some(row) = tables.duos.matches.iter().find(|row| row.id == match_id) else {
            return Ok(false);
        };
        if row.ended_at.is_some() {
            return Ok(false);
        }
        let Some(seat) = row.seat_of(friend) else {
            return Ok(false);
        };
        if row.seat_of(viewer).is_some() {
            return Ok(false);
        }
        Ok(!blocked(viewer, row.profile_at(seat.teammate())))
    }

    pub fn matches_live_for(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Option<String>, StoreError> {
        let tables = call(f, "duos.matches.liveFor")?;
        let newest = tables
            .matches
            .iter()
            .filter(|row| row.ended_at.is_none() && row.seat_of(profile_id).is_some())
            .max_by(|a, b| a.created_at.cmp(&b.created_at).then_with(|| b.id.cmp(&a.id)));
        Ok(newest.map(|row| row.id.clone()))
    }

    pub fn matches_live(f: &mut FakeTx<'_>) -> Result<Vec<String>, StoreError> {
        let tables = call(f, "duos.matches.live")?;
        let mut live: Vec<&DuosMatch> = tables
            .matches
            .iter()
            .filter(|row| row.ended_at.is_none())
            .collect();
        live.sort_by(|a, b| a.created_at.cmp(&b.created_at).then_with(|| a.id.cmp(&b.id)));
        Ok(live.into_iter().map(|row| row.id.clone()).collect())
    }

    pub fn matches_live_full(f: &mut FakeTx<'_>) -> Result<Vec<DuosMatch>, StoreError> {
        let tables = call(f, "duos.matches.liveFull")?;
        let mut live: Vec<&DuosMatch> = tables
            .matches
            .iter()
            .filter(|row| row.ended_at.is_none())
            .collect();
        live.sort_by(|a, b| a.created_at.cmp(&b.created_at).then_with(|| a.id.cmp(&b.id)));
        Ok(live.into_iter().cloned().collect())
    }

    pub fn matches_finish(
        f: &mut FakeTx<'_>,
        match_id: &str,
        result: &Value,
        at: i64,
    ) -> Result<bool, StoreError> {
        let tables = call(f, "duos.matches.finish")?;
        // #4169: as Postgres's `matches_finish`, the ending drops the checkpoint.
        tables.checkpoints.retain(|row| row.match_id != match_id);
        let Some(row) = tables
            .matches
            .iter_mut()
            .find(|row| row.id == match_id && row.ended_at.is_none())
        else {
            return Ok(false);
        };
        row.ended_at = Some(at);
        row.result = Some(result.clone());
        Ok(true)
    }

    pub fn matches_put_checkpoint(f: &mut FakeTx<'_>, row: &MatchCheckpointRow) -> Result<bool, StoreError> {
        let tables = call(f, "duos.matches.putCheckpoint")?;
        let live = tables
            .matches
            .iter()
            .any(|held| held.id == row.match_id && held.ended_at.is_none());
        let logged = tables
            .actions
            .iter()
            .any(|held| held.match_id == row.match_id && held.seq == row.seq && held.nonce == row.nonce);
        if !live || !logged {
            return Ok(false);
        }
        Ok(crate::db::fake::put_newer_checkpoint(
            &mut tables.checkpoints,
            row,
        ))
    }

    pub fn matches_checkpoint(
        f: &mut FakeTx<'_>,
        match_id: &str,
    ) -> Result<Option<MatchCheckpointRow>, StoreError> {
        let tables = call(f, "duos.matches.checkpoint")?;
        Ok(tables
            .checkpoints
            .iter()
            .find(|row| row.match_id == match_id)
            .cloned())
    }

    pub fn actions_append(f: &mut FakeTx<'_>, row: &DuosActionRow) -> Result<(), StoreError> {
        let tables = call(f, "duos.actions.append")?;
        if !tables.matches.iter().any(|held| held.id == row.match_id) {
            return Err(StoreError::from(format!(
                "duos_match_actions: no duos match {}",
                row.match_id
            )));
        }
        let mine = |held: &&DuosActionRow| held.match_id == row.match_id;
        if let Some(held) = tables
            .actions
            .iter()
            .filter(mine)
            .find(|held| held.seq == row.seq)
        {
            if held.nonce == row.nonce {
                return Ok(());
            }
            return Err(StoreError::SeqClash(format!(
                "duos_match_actions is append-only: seq {} exists",
                row.seq
            )));
        }
        if tables
            .actions
            .iter()
            .filter(mine)
            .any(|held| held.nonce == row.nonce)
        {
            return Err(StoreError::SeqClash(format!(
                "duos_match_actions: nonce {} is logged at another seq",
                row.nonce
            )));
        }
        tables.actions.push(row.clone());
        Ok(())
    }

    pub fn actions_purge(f: &mut FakeTx<'_>, ended_before: i64) -> Result<u64, StoreError> {
        let tables = call(f, "duos.actions.purge")?;
        let expired: Vec<String> = tables
            .matches
            .iter()
            .filter(|row| row.ended_at.is_some_and(|ended_at| ended_at < ended_before))
            .map(|row| row.id.clone())
            .collect();
        let before = tables.actions.len();
        tables.actions.retain(|row| !expired.contains(&row.match_id));
        Ok((before - tables.actions.len()) as u64)
    }

    pub fn actions(f: &mut FakeTx<'_>, match_id: &str) -> Result<Vec<DuosActionRow>, StoreError> {
        let tables = call(f, "duos.actions.list")?;
        let mut rows: Vec<DuosActionRow> = tables
            .actions
            .iter()
            .filter(|row| row.match_id == match_id)
            .cloned()
            .collect();
        rows.sort_by_key(|row| row.seq);
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::config::DUOS_HUMAN_TEAM;
    use serde_json::json;

    use super::*;
    use crate::db::store::{Db, StoreError};

    fn room(code: &str, host: &str, expires_at: i64) -> DuosRoom {
        DuosRoom {
            code: code.to_string(),
            host: host.to_string(),
            guest: None,
            difficulty: Difficulty::Easy,
            host_choice: DuosChoice::Random { lean: None },
            guest_choice: None,
            match_id: None,
            created_at: 0,
            expires_at,
        }
    }

    fn duos_match(id: &str, a1: &str, a2: &str, created_at: i64) -> DuosMatch {
        DuosMatch {
            id: id.to_string(),
            seed: format!("seed-{id}"),
            a1: a1.to_string(),
            a2: a2.to_string(),
            b1: String::new(),
            b2: String::new(),
            difficulty: Difficulty::Easy,
            options: DuosMatchOptions {
                decks: SeatDecks {
                    a1: Vec::new(),
                    a2: Vec::new(),
                    b1: Vec::new(),
                    b2: Vec::new(),
                },
                dealt: vec![DuosSeat::A1],
                teams: TeamRules {
                    a: DUOS_HUMAN_TEAM,
                    b: DUOS_HUMAN_TEAM,
                },
                handicaps: SeatHandicaps {
                    a1: None,
                    a2: None,
                    b1: None,
                    b2: None,
                },
                catalog_version: "test".to_string(),
                team_b: DuosTeamB::Ai,
            },
            created_at,
            ended_at: None,
            result: None,
        }
    }

    fn row(match_id: &str, seq: i64, nonce: &str) -> DuosActionRow {
        DuosActionRow {
            match_id: match_id.to_string(),
            seq,
            nonce: nonce.to_string(),
            action: json!({ "seat": "a1", "nonce": nonce, "body": { "kind": "concede" } }),
            at: seq,
        }
    }

    #[tokio::test]
    async fn b33_a_room_is_claimed_once_and_never_by_its_host() {
        let db = Db::fake();
        let mut t = db.begin(None).await.expect("a transaction");
        assert_eq!(
            t.duos_rooms_create(&room("ABCDEF", "host", 1_000)).await.ok(),
            Some(true)
        );
        assert_eq!(
            t.duos_rooms_create(&room("ABCDEF", "other", 1_000)).await.ok(),
            Some(false)
        );
        let choice = DuosChoice::Random {
            lean: Some(LeanPick::Newest),
        };
        let by_host = t
            .duos_rooms_claim("ABCDEF", "host", &choice, "m1", 10)
            .await
            .expect("a claim");
        assert_eq!(by_host, DuosRoomClaimOutcome::Unavailable);
        let by_guest = t
            .duos_rooms_claim("ABCDEF", "guest", &choice, "m1", 10)
            .await
            .expect("a claim");
        let DuosRoomClaimOutcome::Claimed(by_guest) = by_guest else {
            panic!("the guest did not claim the room")
        };
        assert_eq!(by_guest.match_id, Some("m1".to_string()));
        let by_third = t
            .duos_rooms_claim("ABCDEF", "third", &choice, "m2", 10)
            .await
            .expect("a claim");
        assert_eq!(by_third, DuosRoomClaimOutcome::Unavailable);
        assert_eq!(t.duos_rooms_delete("ABCDEF", "host").await.ok(), Some(false));
    }

    #[tokio::test]
    async fn b34_an_expired_room_is_not_claimed_and_is_reaped() {
        let db = Db::fake();
        let mut t = db.begin(None).await.expect("a transaction");
        t.duos_rooms_create(&room("ABCDEF", "host", 100))
            .await
            .expect("a room");
        t.duos_rooms_create(&room("GHJKLM", "host", 500))
            .await
            .expect("a room");
        let choice = DuosChoice::Random { lean: None };
        let late = t
            .duos_rooms_claim("ABCDEF", "guest", &choice, "m1", 100)
            .await
            .expect("a claim");
        assert_eq!(late, DuosRoomClaimOutcome::Unavailable);
        assert_eq!(t.duos_rooms_reap(200, 200).await.ok(), Some(1));
        assert!(t.duos_rooms_get("ABCDEF").await.expect("a read").is_none());
        assert!(t.duos_rooms_get("GHJKLM").await.expect("a read").is_some());
        assert_eq!(t.duos_rooms_delete("GHJKLM", "host").await.ok(), Some(true));
    }

    #[tokio::test]
    async fn b40_the_log_answers_a_nonce_at_its_own_seq_and_refuses_any_other_clash() {
        let db = Db::fake();
        let mut t = db.begin(None).await.expect("a transaction");
        assert!(
            t.duos_actions_append(&row("m1", 1, "n1")).await.is_err(),
            "no match, no row"
        );
        t.duos_matches_create(&duos_match("m1", "p1", "p2", 0))
            .await
            .expect("a match");
        t.duos_actions_append(&row("m1", 1, "n1"))
            .await
            .expect("the first row");
        t.duos_actions_append(&row("m1", 1, "n1"))
            .await
            .expect("the same row again");
        assert!(matches!(
            t.duos_actions_append(&row("m1", 1, "n2")).await,
            Err(StoreError::SeqClash(_))
        ));
        assert!(matches!(
            t.duos_actions_append(&row("m1", 2, "n1")).await,
            Err(StoreError::SeqClash(_))
        ));
        t.duos_actions_append(&row("m1", 2, "n2"))
            .await
            .expect("the second row");
        let log = t.duos_actions("m1").await.expect("the log");
        assert_eq!(log.iter().map(|entry| entry.seq).collect::<Vec<_>>(), vec![1, 2]);
        assert_eq!(seat_of_logged(&log[0].action), Some(DuosSeat::A1));
    }

    #[tokio::test]
    async fn the_purge_takes_the_log_of_a_match_that_ended_before_the_cutoff_and_nothing_else() {
        let db = Db::fake();
        let mut t = db.begin(None).await.expect("a transaction");
        for (id, created_at) in [("old", 1), ("new", 2), ("live", 3)] {
            t.duos_matches_create(&duos_match(id, "p1", "p2", created_at))
                .await
                .expect("a match");
            for seq in 1..=2 {
                t.duos_actions_append(&row(id, seq, &format!("{id}-{seq}")))
                    .await
                    .expect("a row");
            }
        }
        let result = json!({ "outcome": "draw", "winner": null, "reason": "turnCap" });
        t.duos_matches_finish("old", &result, 100)
            .await
            .expect("finished");
        t.duos_matches_finish("new", &result, 300)
            .await
            .expect("finished");

        assert_eq!(t.duos_actions_purge(200).await.ok(), Some(2));

        assert!(t.duos_actions("old").await.expect("the log").is_empty());
        assert_eq!(t.duos_actions("new").await.expect("the log").len(), 2);
        assert_eq!(t.duos_actions("live").await.expect("the log").len(), 2);
        let kept = t
            .duos_matches_get("old")
            .await
            .expect("a read")
            .expect("the match stays");
        assert_eq!(kept.result, Some(result));
    }

    #[tokio::test]
    async fn b42_a_result_is_written_once_and_ends_the_live_match() {
        let db = Db::fake();
        let mut t = db.begin(None).await.expect("a transaction");
        t.duos_matches_create(&duos_match("m1", "p1", "p2", 1))
            .await
            .expect("a match");
        t.duos_matches_create(&duos_match("m2", "p3", "p1", 2))
            .await
            .expect("a match");
        assert!(
            t.duos_matches_create(&duos_match("m1", "p1", "p2", 3))
                .await
                .is_err()
        );
        assert_eq!(
            t.duos_matches_live_for("p1").await.ok(),
            Some(Some("m2".to_string()))
        );
        let result = json!({ "outcome": "win", "winner": "a", "reason": "poolEmptied" });
        assert_eq!(t.duos_matches_finish("m2", &result, 10).await.ok(), Some(true));
        assert_eq!(
            t.duos_matches_finish("m2", &json!({}), 11).await.ok(),
            Some(false)
        );
        assert_eq!(
            t.duos_matches_live_for("p1").await.ok(),
            Some(Some("m1".to_string()))
        );
        assert_eq!(t.duos_matches_live().await.ok(), Some(vec!["m1".to_string()]));
        assert_eq!(
            t.duos_matches_live_full().await.ok(),
            Some(vec![duos_match("m1", "p1", "p2", 1)])
        );
        let finished = t
            .duos_matches_get("m2")
            .await
            .expect("a read")
            .expect("the match");
        assert_eq!((finished.ended_at, finished.result), (Some(10), Some(result)));
        assert_eq!(
            t.duos_matches_live_for("p2").await.ok(),
            Some(Some("m1".to_string()))
        );
    }
}
