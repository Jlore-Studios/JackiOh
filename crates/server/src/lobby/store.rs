//! The private lobbies' store (SPEC §9.5, §13.9; migrations 0090 and 0091; R3730000 to R3730004,
//! R3731000): `public.lobbies` over Postgres (`pg`) or the fake (`FakeTables::lobbies`), shaped as
//! `duos::store`. Every change is `lobbies_update`'s compare-and-set on `rev`, so a write that read an
//! older lobby loses rather than undo a newer one (R3730002: a Start never seats a guest who left).

use serde::{Deserialize, Serialize};

use jackioh_engine::FormatPick;
use jackioh_engine::config::Difficulty;

use crate::api::decks::{FrozenChoice, TicketChoice};
use crate::db::store::{QueueMode, StoreResult, Tx};

/// R3730003: what the host sets and a lobby plays: a 1v1 game in a room mode (§9.5, R264), a co-op game
/// against the AI team at a difficulty (§13.7, §13.9), or (R3731000) a 2v2, which has nothing to set. The
/// format is fixed at creation; the mode or difficulty may change. R6370000: an All Random 1v1's card
/// format (`cardFormat`, as `format` is the lobby's kind) is the host's too, `all` in other modes.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(tag = "format", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum LobbySettings {
    Duel {
        mode: QueueMode,
        #[serde(default, skip_serializing_if = "crate::api::decks::every_set")]
        card_format: FormatPick,
        /// R10807001: a Jlore Jlards lobby's level, the host's too; absent, the whole mode.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        complexity: Option<u8>,
    },
    Coop {
        difficulty: Difficulty,
    },
    #[serde(rename = "2v2")]
    TwoVTwo,
}

impl LobbySettings {
    pub fn format(&self) -> &'static str {
        match self {
            LobbySettings::Duel { .. } => FORMAT_DUEL,
            LobbySettings::Coop { .. } => FORMAT_COOP,
            LobbySettings::TwoVTwo => FORMAT_TWO_V_TWO,
        }
    }
}

pub const FORMAT_DUEL: &str = "duel";
pub const FORMAT_COOP: &str = "coop";
pub const FORMAT_TWO_V_TWO: &str = "2v2";

/// R3730001: a member's pick, what they asked for and what it froze to when they made it (R253).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LobbyPick {
    pub choice: TicketChoice,
    pub frozen: FrozenChoice,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LobbyMember {
    pub profile: Option<String>,
    pub pick: Option<LobbyPick>,
    pub ready: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Lobby {
    pub code: String,
    pub host: String,
    pub guest: Option<String>,
    pub settings: LobbySettings,
    pub host_pick: Option<LobbyPick>,
    pub guest_pick: Option<LobbyPick>,
    pub host_ready: bool,
    pub guest_ready: bool,
    /// R3731000: a 2v2's other team (migration 0091); empty in other formats.
    #[serde(default)]
    pub others: [LobbyMember; 2],
    /// Every write's count: `lobbies_update` writes only over the revision it read.
    pub rev: i64,
    /// §9.4: the catalog the lobby was made under; a Start under another is `update_required`.
    pub catalog_version: String,
    pub created_at: i64,
    pub expires_at: i64,
    /// R3730002: what the Start began, the series for Conquest.
    pub match_id: Option<String>,
    pub series_id: Option<String>,
    pub started_at: Option<i64>,
}

macro_rules! lobby_dispatch {
    ($self:ident, $name:ident ( $($arg:expr),* $(,)? )) => {
        match $self {
            Tx::Pg(t) => pg::$name(t, $($arg),*).await,
            Tx::Fake(f) => fake::$name(f, $($arg),*),
        }
    };
}

impl Tx<'_> {
    pub async fn lobbies_create(&mut self, lobby: &Lobby) -> StoreResult<bool> {
        lobby_dispatch!(self, create(lobby))
    }

    pub async fn lobbies_get(&mut self, code: &str) -> StoreResult<Option<Lobby>> {
        lobby_dispatch!(self, get(code))
    }

    /// The lobbies of `codes` in one read (#7281): each once, missing ones left out, in no set order.
    pub async fn lobbies_get_many(&mut self, codes: &[String]) -> StoreResult<Vec<Lobby>> {
        lobby_dispatch!(self, get_many(codes))
    }

    /// Writes `next` over the row whose revision is still `expected_rev`; false when it is gone or another
    /// write landed first.
    pub async fn lobbies_update(&mut self, next: &Lobby, expected_rev: i64) -> StoreResult<bool> {
        lobby_dispatch!(self, update(next, expected_rev))
    }

    pub async fn lobbies_delete(&mut self, code: &str) -> StoreResult<bool> {
        lobby_dispatch!(self, delete(code))
    }

    /// R890000, R3730004: `host`'s unstarted, unexpired lobbies of one format, for
    /// `MAX_OPEN_ROOMS_PER_HOST`.
    pub async fn lobbies_count_open_by_host(
        &mut self,
        host: &str,
        format: &str,
        at: i64,
    ) -> StoreResult<i64> {
        lobby_dispatch!(self, count_open_by_host(host, format, at))
    }

    pub async fn lobbies_of_member(&mut self, profile_id: &str, at: i64) -> StoreResult<Vec<Lobby>> {
        lobby_dispatch!(self, of_member(profile_id, at))
    }

    /// R3732001: the unstarted, unexpired lobbies of `hosts` with an empty seat: one read for every
    /// friend's row (`GET /api/friends`).
    pub async fn lobbies_open_of_hosts(&mut self, hosts: &[String], at: i64) -> StoreResult<Vec<Lobby>> {
        lobby_dispatch!(self, open_of_hosts(hosts, at))
    }

    /// The lobbies expired by `before`, deleted and returned whole, so a caller can retract their invites
    /// (#7642).
    pub async fn lobbies_reap(&mut self, before: i64) -> StoreResult<Vec<Lobby>> {
        lobby_dispatch!(self, reap(before))
    }
}

impl Lobby {
    /// Whether the lobby is open at `now`: not started, not expired (the fake's reads, and R4233000's unread
    /// test).
    pub fn open_at(&self, now: i64) -> bool {
        self.started_at.is_none() && self.expires_at > now
    }

    pub fn seats(&self, profile_id: &str) -> bool {
        self.host == profile_id
            || self.guest.as_deref() == Some(profile_id)
            || self
                .others
                .iter()
                .any(|member| member.profile.as_deref() == Some(profile_id))
    }
}

pub fn remove_lobby_rows(lobbies: &mut Vec<Lobby>, profile_id: &str) {
    lobbies.retain(|lobby| !lobby.seats(profile_id));
}

mod pg {
    use serde_json::Value;
    use sqlx::Row;
    use sqlx::postgres::PgRow;
    use time::OffsetDateTime;

    use super::{FORMAT_TWO_V_TWO, Lobby, LobbyMember, LobbyPick};
    use crate::auth::is_uuid;
    // `db::pg`'s session and row helpers: every method re-stamps its subject first (`run_as`).
    use crate::db::pg::{PgTx, json, json_or_null, ms_of, run_as, uuid_text, uuid_text_or_null};
    use crate::db::store::StoreError;

    macro_rules! lobby_columns {
        () => {
            "code, host, guest, settings, host_pick, guest_pick, host_ready, guest_ready, rev,
             catalog_version, created_at, expires_at, match_id, series_id, started_at,
             guest2, guest3, guest2_pick, guest3_pick, guest2_ready, guest3_ready"
        };
    }

    fn lobby_of(row: &PgRow) -> Result<Lobby, StoreError> {
        let pick = |column: &str| -> Result<Option<LobbyPick>, StoreError> {
            let value: Option<Value> = row.try_get(column)?;
            Ok(value.map(serde_json::from_value).transpose()?)
        };
        let started_at: Option<OffsetDateTime> = row.try_get("started_at")?;
        Ok(Lobby {
            code: row.try_get("code")?,
            host: uuid_text(row, "host")?,
            guest: uuid_text_or_null(row, "guest")?,
            settings: serde_json::from_value(row.try_get::<Value, _>("settings")?)?,
            host_pick: pick("host_pick")?,
            guest_pick: pick("guest_pick")?,
            host_ready: row.try_get("host_ready")?,
            guest_ready: row.try_get("guest_ready")?,
            rev: row.try_get("rev")?,
            catalog_version: row.try_get("catalog_version")?,
            created_at: ms_of(row.try_get("created_at")?),
            expires_at: ms_of(row.try_get("expires_at")?),
            match_id: uuid_text_or_null(row, "match_id")?,
            series_id: uuid_text_or_null(row, "series_id")?,
            started_at: started_at.map(ms_of),
            others: [
                LobbyMember {
                    profile: uuid_text_or_null(row, "guest2")?,
                    pick: pick("guest2_pick")?,
                    ready: row.try_get("guest2_ready")?,
                },
                LobbyMember {
                    profile: uuid_text_or_null(row, "guest3")?,
                    pick: pick("guest3_pick")?,
                    ready: row.try_get("guest3_ready")?,
                },
            ],
        })
    }

    pub async fn create(t: &mut PgTx<'_>, lobby: &Lobby) -> Result<bool, StoreError> {
        run_as(t, Some(lobby.host.as_str())).await?;
        let done = sqlx::query(
            "insert into public.lobbies (code, host, settings, rev, catalog_version, created_at, expires_at)
             values ($1::text, $2::uuid, $3::jsonb, $4::bigint, $5::text,
                     to_timestamp($6::double precision / 1000.0),
                     to_timestamp($7::double precision / 1000.0))
             on conflict (code) do nothing",
        )
        .bind(lobby.code.as_str())
        .bind(lobby.host.as_str())
        .bind(json(&lobby.settings)?)
        .bind(lobby.rev)
        .bind(lobby.catalog_version.as_str())
        .bind(lobby.created_at)
        .bind(lobby.expires_at)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    pub async fn get(t: &mut PgTx<'_>, code: &str) -> Result<Option<Lobby>, StoreError> {
        run_as(t, None).await?;
        let row = sqlx::query(concat!(
            "select ",
            lobby_columns!(),
            " from public.lobbies where code = $1::text"
        ))
        .bind(code)
        .fetch_optional(&mut **t)
        .await?;
        row.as_ref().map(lobby_of).transpose()
    }

    pub async fn get_many(t: &mut PgTx<'_>, codes: &[String]) -> Result<Vec<Lobby>, StoreError> {
        run_as(t, None).await?;
        if codes.is_empty() {
            return Ok(Vec::new());
        }
        let rows = sqlx::query(concat!(
            "select ",
            lobby_columns!(),
            " from public.lobbies where code = any($1::text[])"
        ))
        .bind(codes)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(lobby_of).collect()
    }

    pub async fn update(t: &mut PgTx<'_>, next: &Lobby, expected_rev: i64) -> Result<bool, StoreError> {
        run_as(t, Some(next.host.as_str())).await?;
        let done = sqlx::query(
            "update public.lobbies set
                 guest = $2::uuid, settings = $3::jsonb, host_pick = $4::jsonb, guest_pick = $5::jsonb,
                 host_ready = $6::boolean, guest_ready = $7::boolean, rev = $8::bigint,
                 catalog_version = $9::text,
                 expires_at = to_timestamp($10::double precision / 1000.0),
                 match_id = $11::uuid, series_id = $12::uuid,
                 started_at = to_timestamp($13::double precision / 1000.0),
                 guest2 = $15::uuid, guest3 = $16::uuid, guest2_pick = $17::jsonb, guest3_pick = $18::jsonb,
                 guest2_ready = $19::boolean, guest3_ready = $20::boolean
              where code = $1::text and rev = $14::bigint",
        )
        .bind(next.code.as_str())
        .bind(next.guest.as_deref())
        .bind(json(&next.settings)?)
        .bind(json_or_null(&next.host_pick)?)
        .bind(json_or_null(&next.guest_pick)?)
        .bind(next.host_ready)
        .bind(next.guest_ready)
        .bind(next.rev)
        .bind(next.catalog_version.as_str())
        .bind(next.expires_at)
        .bind(next.match_id.as_deref())
        .bind(next.series_id.as_deref())
        .bind(next.started_at)
        .bind(expected_rev)
        .bind(next.others[0].profile.as_deref())
        .bind(next.others[1].profile.as_deref())
        .bind(json_or_null(&next.others[0].pick)?)
        .bind(json_or_null(&next.others[1].pick)?)
        .bind(next.others[0].ready)
        .bind(next.others[1].ready)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    pub async fn delete(t: &mut PgTx<'_>, code: &str) -> Result<bool, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query("delete from public.lobbies where code = $1::text")
            .bind(code)
            .execute(&mut **t)
            .await?;
        Ok(done.rows_affected() == 1)
    }

    pub async fn count_open_by_host(
        t: &mut PgTx<'_>,
        host: &str,
        format: &str,
        at: i64,
    ) -> Result<i64, StoreError> {
        run_as(t, Some(host)).await?;
        if !is_uuid(host) {
            return Ok(0);
        }
        let row = sqlx::query(
            "select count(*)::bigint as n from public.lobbies
              where host = $1::uuid and settings->>'format' = $2::text and started_at is null
                and expires_at > to_timestamp($3::double precision / 1000.0)",
        )
        .bind(host)
        .bind(format)
        .bind(at)
        .fetch_one(&mut **t)
        .await?;
        Ok(row.try_get::<i64, _>("n")?)
    }

    pub async fn of_member(t: &mut PgTx<'_>, profile_id: &str, at: i64) -> Result<Vec<Lobby>, StoreError> {
        run_as(t, Some(profile_id)).await?;
        if !is_uuid(profile_id) {
            return Ok(Vec::new());
        }
        let rows = sqlx::query(concat!(
            "select ",
            lobby_columns!(),
            " from public.lobbies
              where (host = $1::uuid or guest = $1::uuid or guest2 = $1::uuid or guest3 = $1::uuid)
                and expires_at > to_timestamp($2::double precision / 1000.0)
              order by created_at desc, code"
        ))
        .bind(profile_id)
        .bind(at)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(lobby_of).collect()
    }

    pub async fn open_of_hosts(
        t: &mut PgTx<'_>,
        hosts: &[String],
        at: i64,
    ) -> Result<Vec<Lobby>, StoreError> {
        run_as(t, None).await?;
        let hosts: Vec<String> = hosts.iter().filter(|host| is_uuid(host)).cloned().collect();
        if hosts.is_empty() {
            return Ok(Vec::new());
        }
        let rows = sqlx::query(concat!(
            "select ",
            lobby_columns!(),
            " from public.lobbies
              where host = any($1::uuid[]) and started_at is null
                and (guest is null
                     or (settings->>'format' = $3::text and (guest2 is null or guest3 is null)))
                and expires_at > to_timestamp($2::double precision / 1000.0)
              order by created_at desc, code"
        ))
        .bind(hosts)
        .bind(at)
        .bind(FORMAT_TWO_V_TWO)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(lobby_of).collect()
    }

    pub async fn reap(t: &mut PgTx<'_>, before: i64) -> Result<Vec<Lobby>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(concat!(
            "delete from public.lobbies where expires_at <= to_timestamp($1::double precision / 1000.0)",
            " returning ",
            lobby_columns!()
        ))
        .bind(before)
        .fetch_all(&mut **t)
        .await?;
        let mut reaped: Vec<Lobby> = rows.iter().map(lobby_of).collect::<Result<_, _>>()?;
        reaped.sort_by(|a, b| a.code.cmp(&b.code));
        Ok(reaped)
    }
}

mod fake {
    use super::{FORMAT_TWO_V_TWO, Lobby};
    use crate::db::fake::FakeTx;
    use crate::db::store::StoreError;

    fn call<'t>(f: &'t mut FakeTx<'_>, method: &str) -> Result<&'t mut Vec<Lobby>, StoreError> {
        crate::db::fake::call(f, method)?;
        Ok(&mut f.tables().lobbies)
    }

    pub fn create(f: &mut FakeTx<'_>, lobby: &Lobby) -> Result<bool, StoreError> {
        let lobbies = call(f, "lobbies.create")?;
        if lobbies.iter().any(|held| held.code == lobby.code) {
            return Ok(false);
        }
        lobbies.push(Lobby {
            guest: None,
            host_pick: None,
            guest_pick: None,
            host_ready: false,
            guest_ready: false,
            others: Default::default(),
            match_id: None,
            series_id: None,
            started_at: None,
            ..lobby.clone()
        });
        Ok(true)
    }

    pub fn get(f: &mut FakeTx<'_>, code: &str) -> Result<Option<Lobby>, StoreError> {
        let lobbies = call(f, "lobbies.get")?;
        Ok(lobbies.iter().find(|lobby| lobby.code == code).cloned())
    }

    pub fn get_many(f: &mut FakeTx<'_>, codes: &[String]) -> Result<Vec<Lobby>, StoreError> {
        if codes.is_empty() {
            return Ok(Vec::new());
        }
        let lobbies = call(f, "lobbies.getMany")?;
        Ok(lobbies
            .iter()
            .filter(|lobby| codes.contains(&lobby.code))
            .cloned()
            .collect())
    }

    pub fn update(f: &mut FakeTx<'_>, next: &Lobby, expected_rev: i64) -> Result<bool, StoreError> {
        let lobbies = call(f, "lobbies.update")?;
        let Some(row) = lobbies
            .iter_mut()
            .find(|lobby| lobby.code == next.code && lobby.rev == expected_rev)
        else {
            return Ok(false);
        };
        // Postgres's check: a lobby's guest is never its host.
        if next.guest.as_deref() == Some(row.host.as_str()) {
            return Err(StoreError::from("lobbies_guest_not_host_check"));
        }
        let mut members: Vec<&str> = std::iter::once(row.host.as_str())
            .chain(next.guest.as_deref())
            .chain(next.others.iter().filter_map(|member| member.profile.as_deref()))
            .collect();
        let seated = members.len();
        members.sort_unstable();
        members.dedup();
        if members.len() != seated {
            return Err(StoreError::from("lobbies_members_distinct_check"));
        }
        *row = Lobby {
            code: row.code.clone(),
            host: row.host.clone(),
            created_at: row.created_at,
            ..next.clone()
        };
        Ok(true)
    }

    pub fn delete(f: &mut FakeTx<'_>, code: &str) -> Result<bool, StoreError> {
        let lobbies = call(f, "lobbies.delete")?;
        let before = lobbies.len();
        lobbies.retain(|lobby| lobby.code != code);
        Ok(lobbies.len() != before)
    }

    pub fn count_open_by_host(
        f: &mut FakeTx<'_>,
        host: &str,
        format: &str,
        at: i64,
    ) -> Result<i64, StoreError> {
        let lobbies = call(f, "lobbies.countOpenByHost")?;
        Ok(lobbies
            .iter()
            .filter(|lobby| lobby.host == host && lobby.settings.format() == format && lobby.open_at(at))
            .count() as i64)
    }

    pub fn of_member(f: &mut FakeTx<'_>, profile_id: &str, at: i64) -> Result<Vec<Lobby>, StoreError> {
        let lobbies = call(f, "lobbies.ofMember")?;
        let mut held: Vec<Lobby> = lobbies
            .iter()
            .filter(|lobby| lobby.seats(profile_id) && lobby.expires_at > at)
            .cloned()
            .collect();
        held.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| a.code.cmp(&b.code)));
        Ok(held)
    }

    pub fn open_of_hosts(f: &mut FakeTx<'_>, hosts: &[String], at: i64) -> Result<Vec<Lobby>, StoreError> {
        let lobbies = call(f, "lobbies.openOfHosts")?;
        let mut open: Vec<Lobby> = lobbies
            .iter()
            .filter(|lobby| {
                hosts.contains(&lobby.host)
                    // R3731000: a 2v2's other team (`others`) is empty in other formats, so only its
                    // format may read it.
                    && (lobby.guest.is_none()
                        || (lobby.settings.format() == FORMAT_TWO_V_TWO
                            && lobby.others.iter().any(|member| member.profile.is_none())))
                    && lobby.open_at(at)
            })
            .cloned()
            .collect();
        open.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| a.code.cmp(&b.code)));
        Ok(open)
    }

    pub fn reap(f: &mut FakeTx<'_>, before: i64) -> Result<Vec<Lobby>, StoreError> {
        let lobbies = call(f, "lobbies.reap")?;
        let (mut reaped, kept): (Vec<Lobby>, Vec<Lobby>) =
            lobbies.drain(..).partition(|lobby| lobby.expires_at <= before);
        *lobbies = kept;
        reaped.sort_by(|a, b| a.code.cmp(&b.code));
        Ok(reaped)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    #[test]
    fn r10419000_a_lobby_keeps_a_ready_made_pick_and_reads_the_older_ones() {
        let kept = |choice: Value| {
            let read: TicketChoice = serde_json::from_value(choice.clone()).expect("a stored choice");
            assert_eq!(serde_json::to_value(&read).expect("a choice"), choice);
            read
        };
        assert_eq!(
            kept(json!({ "mode": "bo1", "readyDeck": "humans" })),
            TicketChoice::Ready {
                mode: QueueMode::Bo1,
                id: "humans".to_string()
            }
        );
        for older in [
            json!({ "mode": "bo1", "deckId": "d" }),
            json!({ "mode": "bo3", "trioId": "t" }),
            json!({ "mode": "random" }),
            json!({ "mode": "random", "leanSet": "newest", "format": "random" }),
            json!({ "mode": "jlards" }),
            json!({ "mode": "jlards", "complexity": 1 }),
        ] {
            assert!(matches!(kept(older), TicketChoice::Mode(_)));
        }
    }
}
