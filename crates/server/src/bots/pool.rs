//! The bot pool (SPEC §9.12, R1454): active ladder bot count, identities, decks and trios.
//!
//! The pool holds `clamp(BOT_POOL_MIN, BOT_POOL_PER_WEEKLY_ACTIVE × weekly active people, BOT_POOL_MAX)`
//! active bots, sized at boot and every refresh. An excess retires the youngest, which finish their match;
//! a shortfall reinstates the latest retired first, so the ladder meets the same faces. New bots draw
//! strength (R610), persona (R645), schedule and username (`bots::names`). Bo1 decks draw from human
//! decklists and random decks (R750000, R1453), kept only when legal and dealt again on a new catalog or
//! deck size (R1705001), then the Conquest trio (R641000, R253). The random decks lean on the win-rate
//! table the card statistics' last load kept in the database (R3049002, R6004000), never on a load of the
//! snapshot; with none kept for the catalog they lean on nothing, and the pool looks again every
//! `BOT_POOL_WIN_RATES_RETRY_SECONDS` and deals those bots once more when one is. Refreshes draw cosmetics (R1834005),
//! kept on the `bots` row and never in the ledger, and manage top-bot grinding (R1555000). The queue's
//! sweeper runs `release_stale_starts` whatever `LADDER_BOTS` says (R1450's sweep holds a
//! bot too long).

use std::sync::Arc;
use std::time::Duration;

use jackioh_shared::bots::fallback::{BotMode, RatedGameRecord, TicketRecord, holds_decks, holds_trio};
use jackioh_shared::bots::names::never_lists;
use jackioh_shared::bots::pool::{
    bot_target_strength, draw_decks, draw_new_bot, draw_trio, plan_grind, plan_pool, pool_target,
};

use crate::api::queue::{new_seed, new_uuid};
use crate::api::ranked::{SeasonDeps, build_season_id};
use crate::app::{App, now_ms};
use crate::bots::cosmetics;
use crate::config::{
    BOT_COSMETIC_FITS, BOT_POOL_ACTIVE_WINDOW_DAYS, BOT_POOL_REFRESH_INTERVAL_SECONDS,
    BOT_POOL_WIN_RATES_RETRY_SECONDS, BOT_STALE_START_SECONDS, MS_PER_DAY, MS_PER_SECOND,
    USERNAME_CHANGE_COOLDOWN_MS,
};
use crate::db::store::{
    BotRow, FacePatch, QueueMode, RatedGameRow, StoreError, Ticket, UsernameClaim, UsernameClaimOutcome,
};
use crate::loadout::FACE_SLOT_KINDS;
use crate::loops::FailingStreak;
use crate::ranked::ladder::Ladder;
use crate::username::{matches_lists, normalize_username, username_key};

impl From<QueueMode> for BotMode {
    fn from(mode: QueueMode) -> Self {
        match mode {
            QueueMode::Bo1 => BotMode::Bo1,
            QueueMode::Bo3 => BotMode::Bo3,
            QueueMode::Random => BotMode::Random,
            QueueMode::Jlards => BotMode::Jlards,
        }
    }
}

jackioh_shared::bot_record_of_fields!(BotRow);

impl TicketRecord for Ticket {
    fn id(&self) -> &str {
        &self.id
    }
    fn rating(&self) -> f64 {
        self.rating
    }
    fn mode(&self) -> BotMode {
        self.mode.into()
    }
    fn enqueued_at(&self) -> i64 {
        self.enqueued_at
    }
}

impl RatedGameRecord for RatedGameRow {
    fn between_bots(&self) -> bool {
        self.sides.0.bot_id.is_some() && self.sides.1.bot_id.is_some()
    }
    fn ended_at(&self) -> i64 {
        self.ended_at
    }
}

/// R1454: a drawn name as the account will hold it, when a person could hold it (R1432) and the bots' own
/// list (`never.txt`) lets it by; else none, and the draw tries again.
pub fn bot_name_filter(name: &str) -> Option<String> {
    let base = normalize_username(name).ok()?;
    let (anywhere, token) = never_lists();
    (!matches_lists(&base, &anywhere, &token)).then_some(base)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PoolRefresh {
    pub target: usize,
    pub retired: usize,
    pub reinstated: usize,
    pub created: usize,
    pub dealt: usize,
    pub trios: usize,
    pub grinding: usize,
    pub dressed: usize,
    /// R6004000: the active bots whose decks or trio lean on no win-rate table, to deal again once one is
    /// kept; empty when the refresh read one.
    pub unleaned: Vec<String>,
}

async fn claim_name(app: &App, profile_id: &str, name: &str, now: i64) -> Result<(), StoreError> {
    let Ok(base) = normalize_username(name) else {
        return Ok(());
    };
    let key = username_key(&base);
    let mut tx = app.db.begin(None).await?;
    let expected_tag = tx.profiles_username_tag_for(profile_id, &key).await?;
    let outcome = tx
        .profiles_claim_username(&UsernameClaim {
            profile_id: profile_id.to_string(),
            base,
            key,
            expected_tag,
            at: now,
            cooldown_ms: USERNAME_CHANGE_COOLDOWN_MS,
        })
        .await?;
    if matches!(outcome, UsernameClaimOutcome::Claimed { .. }) {
        tx.commit().await?;
    }
    Ok(())
}

/// R1454: releases bots and matched players whose start timed out after `BOT_STALE_START_SECONDS`,
/// reconciling the seat ledger at once (R1523000).
pub async fn release_stale_starts(app: &App, now: i64) -> Result<usize, StoreError> {
    let mut tx = app.db.begin(None).await?;
    let released = tx
        .bots_release_stale_starts(now - BOT_STALE_START_SECONDS * MS_PER_SECOND)
        .await?;
    tx.commit().await?;
    for bot_id in &released {
        tracing::warn!(event = "bots.start.released", botId = %bot_id);
    }
    if !released.is_empty() {
        crate::seats::reconcile(app).await;
    }
    Ok(released.len())
}

/// R1454: sizes the bot pool, deals decks (R1705001) and trios (R641000), draws cosmetics (R1834005) and
/// updates grinding bots (R1555000).
pub async fn refresh_pool(app: &App, seed: &str, now: i64) -> Result<PoolRefresh, StoreError> {
    refresh_pool_after(app, seed, now, &[]).await
}

/// R6004000: `refresh_pool`, also dealing `unleaned` (an earlier refresh's `PoolRefresh::unleaned`) again
/// when the win-rate table is kept now.
pub async fn refresh_pool_after(
    app: &App,
    seed: &str,
    now: i64,
    unleaned: &[String],
) -> Result<PoolRefresh, StoreError> {
    let mut tx = app.db.begin(None).await?;
    let bots = tx.bots_list().await?;
    let weekly = tx
        .results_count_active_humans(now - BOT_POOL_ACTIVE_WINDOW_DAYS * MS_PER_DAY)
        .await?;
    tx.commit().await?;

    let target = pool_target(weekly);
    let change = plan_pool(&bots, target);
    let mut tx = app.db.begin(None).await?;
    for profile_id in &change.retire {
        tx.bots_set_retired(profile_id, Some(now)).await?;
    }
    for profile_id in &change.reinstate {
        tx.bots_set_retired(profile_id, None).await?;
    }
    let mut named: Vec<(String, String)> = Vec::new();
    for index in 0..change.create {
        let (bot, name) = draw_new_bot(&format!("{seed}:{index}"), &new_uuid(), now, &mut |name| {
            bot_name_filter(name)
        });
        tx.bots_create(&bot).await?;
        if let Some(name) = name {
            named.push((bot.profile_id.clone(), name));
        }
    }
    tx.commit().await?;
    for (profile_id, name) in &named {
        claim_name(app, profile_id, name, now).await?;
    }

    // R6004000: the one row of the statistics the deals read, never the snapshot (R3049002).
    let win_rates = crate::api::stats::kept_win_rates(app).await;
    let lean_again = |bot: &BotRow| win_rates.is_some() && unleaned.contains(&bot.profile_id);
    let mut tx = app.db.begin(None).await?;
    let bots = tx.bots_list().await?;
    let snapshot = app.catalog.snapshot();
    // R388: the deals read the registered catalog.
    jackioh_cards::register_all();
    let stale: Vec<BotRow> = bots
        .into_iter()
        .filter(|bot| bot.retired_at.is_none())
        .filter(|bot| !holds_decks(bot, &app.catalog.version) || lean_again(bot))
        .collect();
    let lists = if stale.is_empty() {
        Vec::new()
    } else {
        tx.stats_decklists(&app.catalog.version).await?
    };
    tx.commit().await?;
    for bot in &stale {
        let decks = draw_decks(
            &format!("{seed}:{}", bot.profile_id),
            &lists,
            &snapshot,
            bot_target_strength(bot.strength),
            win_rates.as_ref(),
        );
        let mut tx = app.db.begin(None).await?;
        tx.bots_set_decks(&bot.profile_id, &decks, &app.catalog.version)
            .await?;
        tx.commit().await?;
    }

    let mut tx = app.db.begin(None).await?;
    let bots = tx.bots_list().await?;
    tx.commit().await?;
    let mut trios = 0;
    let mut dealt: Vec<String> = stale.iter().map(|bot| bot.profile_id.clone()).collect();
    for bot in bots.iter().filter(|bot| bot.retired_at.is_none()) {
        if holds_trio(bot, &app.catalog.version) && !lean_again(bot) {
            continue;
        }
        let Some(trio) = draw_trio(
            &format!("{seed}:{}", bot.profile_id),
            &bot.decks,
            &snapshot,
            bot_target_strength(bot.strength),
            win_rates.as_ref(),
        ) else {
            tracing::warn!(event = "bots.pool.trio_short", botId = %bot.profile_id);
            continue;
        };
        let mut tx = app.db.begin(None).await?;
        tx.bots_set_trio(&bot.profile_id, &trio, &app.catalog.version)
            .await?;
        tx.commit().await?;
        trios += 1;
        dealt.push(bot.profile_id.clone());
    }
    // R6004000: with no table, every bot dealt now or still waiting from before is dealt again once one is.
    let unleaned: Vec<String> = if win_rates.is_some() {
        Vec::new()
    } else {
        let mut waiting = unleaned.to_vec();
        for id in dealt {
            if !waiting.contains(&id) {
                waiting.push(id);
            }
        }
        waiting
    };

    let mut tx = app.db.begin(None).await?;
    let bots = tx.bots_list().await?;
    let owners = tx.economy_cosmetic_owners().await?;
    tx.commit().await?;
    let registry = crate::cosmetics::registry();
    let eligible = cosmetics::eligible(registry, &owners, now);
    let mut dressed = 0;
    for bot in bots.iter().filter(|bot| bot.retired_at.is_none()) {
        let Some(draw) = cosmetics::redraw(
            &format!("{seed}:{}", bot.profile_id),
            bot,
            BOT_COSMETIC_FITS,
            registry,
            &eligible,
            now,
        ) else {
            continue;
        };
        let mut tx = app.db.begin(None).await?;
        tx.bots_set_cosmetics(&bot.profile_id, &draw.cosmetics).await?;
        // R10039003: on its profile, where every read of a player's face finds a person's.
        let [picture, frame] =
            FACE_SLOT_KINDS.map(|kind| Some(draw.cosmetics.account.get(kind).map(str::to_string)));
        tx.profiles_set_face(&bot.profile_id, &FacePatch { picture, frame })
            .await?;
        if let Some(decks) = &draw.decks {
            let version = bot
                .decks_catalog_version
                .as_deref()
                .unwrap_or(&app.catalog.version);
            tx.bots_set_decks(&bot.profile_id, decks, version).await?;
        }
        if let Some(trio) = &draw.trio {
            let version = bot
                .trio_catalog_version
                .as_deref()
                .unwrap_or(&app.catalog.version);
            tx.bots_set_trio(&bot.profile_id, trio, version).await?;
        }
        tx.commit().await?;
        dressed += 1;
    }

    let mut tx = app.db.begin(None).await?;
    let bots = tx.bots_list().await?;
    let season_id = build_season_id(&SeasonDeps::current());
    let mut grinders: Vec<String> = Vec::new();
    // R2778000: each ladder's grind planned on its own people and ratings.
    for ladder in Ladder::ALL {
        let standings = tx.ranked_standings(&season_id, ladder).await?;
        let people: Vec<f64> = standings
            .iter()
            .filter(|standing| {
                crate::api::ranked::counts(standing, app.env.dev_strict) && standing.rank.ladder.is_some()
            })
            .map(|standing| standing.rating)
            .collect();
        for bot in plan_grind(&bots, &people, ladder.into()) {
            if !grinders.contains(&bot) {
                grinders.push(bot);
            }
        }
    }
    tx.commit().await?;
    let mut tx = app.db.begin(None).await?;
    for bot in &bots {
        let grinding = grinders.contains(&bot.profile_id);
        if bot.grinding != grinding {
            tx.bots_set_grinding(&bot.profile_id, grinding).await?;
        }
    }
    tx.commit().await?;
    Ok(PoolRefresh {
        target,
        retired: change.retire.len(),
        reinstated: change.reinstate.len(),
        created: change.create,
        dealt: stale.len(),
        trios,
        grinding: grinders.len(),
        dressed,
        unleaned,
    })
}

/// R1454: refreshes the pool at boot and every `BOT_POOL_REFRESH_INTERVAL_SECONDS`; a failed one is logged
/// and the next retries. `app.rs` spawns it only when `LADDER_BOTS=on`. R6004000: while bots wait on the
/// win-rate table, it looks again every `BOT_POOL_WIN_RATES_RETRY_SECONDS`.
pub async fn run_bot_pool(app: Arc<App>) {
    let mut unleaned: Vec<String> = Vec::new();
    let mut failing = FailingStreak::new("bots.pool");
    loop {
        match refresh_pool_after(&app, &new_seed(), now_ms(), &unleaned).await {
            Ok(done) => {
                tracing::info!(
                    event = "bots.pool.refreshed",
                    target = done.target,
                    retired = done.retired,
                    reinstated = done.reinstated,
                    created = done.created,
                    dealt = done.dealt,
                    trios = done.trios,
                    grinding = done.grinding,
                    dressed = done.dressed,
                    unleaned = done.unleaned.len(),
                );
                unleaned = done.unleaned;
                failing.ok();
            }
            Err(error) => {
                tracing::warn!(event = "bots.pool.failed", message = %error);
                failing.failed(&error.to_string());
            }
        }
        let mut waited = 0;
        while waited < BOT_POOL_REFRESH_INTERVAL_SECONDS {
            let step = if unleaned.is_empty() {
                BOT_POOL_REFRESH_INTERVAL_SECONDS - waited
            } else {
                BOT_POOL_WIN_RATES_RETRY_SECONDS.min(BOT_POOL_REFRESH_INTERVAL_SECONDS - waited)
            };
            tokio::time::sleep(Duration::from_secs(u64::try_from(step).unwrap_or(0))).await;
            waited += step;
            if !unleaned.is_empty() && crate::api::stats::kept_win_rates(&app).await.is_some() {
                break;
            }
        }
    }
}
