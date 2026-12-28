//! The ladder bots' own Battlegrounds games (R9257002): a lobby of eight played out in one step off the request
//! path, which moves their ratings and leaves nothing else, so the leaderboard lives with few people on it.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use jackioh_run::battlegrounds::{BgPace, BgSeatSetup, BgSetup, bg_create};
use jackioh_shared::ranked::battlegrounds::{FreeBot, choose_career};

use crate::actor::contracts::one_tx;
use crate::actor::engine::off_runtime;
use crate::api::crypto::system_ids;
use crate::api::http::{ApiError, lock};
use crate::app::{App, now_ms};
use crate::battlegrounds::actor::advanced;
use crate::battlegrounds::queue::{Idle, idle_bots};
use crate::battlegrounds::ratings::{Finished, rate};
use crate::battlegrounds::registry::registry;
use crate::battlegrounds::{content, is_open};
use crate::config::{BOT_VS_BOT_MIN_GAP_SECONDS, MS_PER_SECOND};

#[derive(Default)]
struct Pace {
    playing: bool,
    /// When the last one was tried.
    tried_at: Option<i64>,
}

/// One at a time, `BOT_VS_BOT_MIN_GAP_SECONDS` apart. In memory: what a restart forgets, the bots' rest still
/// holds, off their rows.
#[derive(Default)]
pub struct Careers {
    pace: Mutex<Pace>,
}

struct Playing<'a>(&'a Careers);

impl Drop for Playing<'_> {
    fn drop(&mut self) {
        lock(&self.0.pace).playing = false;
    }
}

impl Careers {
    fn due(&self, now: i64) -> bool {
        let pace = lock(&self.pace);
        !pace.playing
            && pace
                .tried_at
                .is_none_or(|at| now - at >= BOT_VS_BOT_MIN_GAP_SECONDS * MS_PER_SECOND)
    }

    fn begin(&self, now: i64) -> Option<Playing<'_>> {
        if !self.due(now) {
            return None;
        }
        let mut pace = lock(&self.pace);
        if pace.playing {
            return None;
        }
        *pace = Pace {
            playing: true,
            tried_at: Some(now),
        };
        Some(Playing(self))
    }
}

/// The matchmaker's beat: plays one on a task of its own when it is time.
pub fn kick_off(app: &Arc<App>) {
    if !is_open(app) || !app.env.ladder_bots || !registry(app).careers.due(now_ms()) {
        return;
    }
    let app = Arc::clone(app);
    tokio::spawn(async move {
        if let Err(error) = play(&app, now_ms()).await {
            tracing::warn!(event = "battlegrounds.career.failed", message = %error.message);
        }
    });
}

/// Plays one game among eight ladder bots and rates it, or does nothing: while the mode is closed, `LADDER_BOTS`
/// is off, a person waits in the queue, the last is too recent, or too few bots are free, on schedule and rested.
/// Answers whether it played.
pub async fn play(app: &Arc<App>, now: i64) -> Result<bool, ApiError> {
    if !is_open(app) || !app.env.ladder_bots {
        return Ok(false);
    }
    if !one_tx!(app.db, |t| t.battlegrounds_tickets().await?)?.is_empty() {
        return Ok(false);
    }
    let held = registry(app);
    let Some(_playing) = held.careers.begin(now) else {
        return Ok(false);
    };
    let idle = idle_bots(app, now).await?;
    let bots: Vec<FreeBot> = idle.iter().map(|idle| idle.bot.clone()).collect();
    let Some(chosen) = choose_career(&bots, now) else {
        return Ok(false);
    };
    let chosen: Vec<&Idle> = chosen.iter().map(|at| &idle[*at]).collect();
    let setup = BgSetup {
        seed: system_ids.seed(),
        seats: chosen
            .iter()
            .map(|idle| BgSeatSetup {
                name: idle.bot.profile_id.clone(),
                bot: Some(idle.strength),
                says_bot: false,
            })
            .collect(),
        pace: BgPace::Normal,
    };
    let began = Instant::now();
    let state = off_runtime(app.engine_thread, move || {
        advanced(&bg_create(&setup, content())?, true)
    })
    .await
    .and_then(|played| played)
    .map_err(ApiError::internal)?;
    let took = began.elapsed();
    let seats: Vec<Finished<'_>> = chosen
        .iter()
        .zip(&state.seats)
        .filter_map(|(idle, seat)| {
            Some(Finished {
                owner: &idle.bot.profile_id,
                place: seat.place?,
            })
        })
        .collect();
    one_tx!(app.db, |t| {
        t.seats_fence(app.seats.epoch()).await?;
        rate(&mut t, &seats, now).await?
    })?;
    tracing::info!(
        event = "battlegrounds.career",
        rounds = state.round,
        tookMs = u64::try_from(took.as_millis()).unwrap_or(u64::MAX)
    );
    Ok(true)
}
