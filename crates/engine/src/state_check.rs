//! Deaths and the state check (SPEC §4.5, SURFACE §4), run after each action, effect, trigger, cast-on-draw
//! cast and combat, never between one effect's hits (R59).
//!
//! A Death hook (§4.5 step 3) can open a prompt (§9.3), so the pass resumes through `state.work` alone
//! (R113): the hook parks its tail and the pass's rest (R68's order, reserved zones, report) rides in the
//! same item as plain JSON. It carries whole instances (R78, R89): the pre-move snapshot stays `ctx.self`. R117: the pass is owed the moment it pauses, never in
//! advance, so a loop in its hooks cannot re-run its step.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::{BACKROW_ZONES, STATE_CHECK_PASS_CAP, UNIT_ZONES};
use crate::layers::AuraTable;
use crate::prompts::{ListStatus, ResumePlan, SELF_KEY, run_resumable_list};
use crate::resolve::{HookOptions, make_context};
use crate::script::{EngineSink, HookArgs};
use crate::state::{
    CardInstance, GameState, NamedDeaths, Resume, WorkItem, active_first, find_instance, find_instance_mut,
};
use crate::texts::Feature;
use crate::wire::{
    AttackHealth, CardType, DeathPlace, GameEvent, GameOverReason, HookKind, Keyword, KeywordKind,
    PLAYER_IDS, PlayerId, Position, Row, Winner, Zone, ZoneName, ZoneRef, has_keyword,
};
use crate::work::{PAUSE_KEY, PausedStep, WorkPlan, engine_resume, paused_of};
use crate::zones::{BOTH_ROWS, MoveResult, OffFieldZone, PlaceOnFieldOptions, ZoneSlot, live_or};

/// Every unit on the field: unit zone tops by lane, the Units carriers hold (R446), then Units in backrow
/// zones (R1081000), collected from here, not `backrow_of`. A card dormant under a Stack is off the field
/// (§3.2, R13, R174), bar a Two-Man rear (R10343020), and §4.5 step 1 skips it: it keeps its damage, cannot be marked (R90) and, buried, does
/// not return Reborn (R175).
pub(crate) fn units_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    let side = &state.players[player];
    let mut units: Vec<&CardInstance> = Vec::new();
    for lane in 1..=UNIT_ZONES {
        // R4665000: a card lying on a unit zone is no Unit.
        if let Some(pile) = side.units.get((lane - 1) as usize).and_then(|pile| pile.as_ref()) {
            units.extend(
                crate::zones::acting_in(pile)
                    .iter()
                    .filter(|card| !crate::zones::lies_on_unit_zone(state, card)),
            );
        }
    }
    units.extend(side.carried.iter().flatten().flatten());
    units.extend(crate::zones::standing_units_of(state, player));
    units.extend(backrow_rears_of(state, player).filter(|rear| crate::zones::is_standing_unit(state, rear)));
    units
}

/// R10343020: the Two-Man rears in `player`'s backrow, by lane.
fn backrow_rears_of(state: &GameState, player: PlayerId) -> impl Iterator<Item = &CardInstance> {
    crate::zones::slots_of(player, Row::Backrow)
        .into_iter()
        .flat_map(|slot| crate::zones::rears_at(state, slot))
}

/// §4.5 step 1: health 0 or less, or a destroy mark; Indestructible only at max health 0 or less (R69) or
/// after a no-room steal (R4205000).
pub(crate) fn is_dying(auras: &AuraTable<'_>, unit: &CardInstance) -> bool {
    if unit.unpreventable_destroy == Some(true) {
        return true;
    }
    // R3539003: only a destroy mark judges a Dormant card.
    if crate::slumber::is_slumbering(unit) {
        return unit.marked_destroyed == Some(true);
    }
    let view = auras.read(unit);
    let indestructible = has_keyword(&view.keywords, KeywordKind::Indestructible);
    if indestructible {
        return view.max_health <= 0;
    }
    view.health <= 0 || unit.marked_destroyed == Some(true)
}

fn hero_check(sink: &mut EngineSink<'_>) -> bool {
    let dead: Vec<PlayerId> = PLAYER_IDS
        .into_iter()
        .filter(|player| sink.state.players[*player].hero.health <= 0)
        // R2201000: a floored seat never dies.
        .filter(|player| crate::state::can_lose(sink.state, *player))
        .collect();
    if dead.is_empty() {
        return false;
    }
    let winner = if dead.len() == 2 {
        Winner::Draw
    } else if dead[0] == PlayerId::P1 {
        Winner::P2
    } else {
        Winner::P1
    };
    let reason = if dead.len() == 2 {
        GameOverReason::BothHeroesDead
    } else {
        GameOverReason::HeroDeath
    };
    crate::game_over::end_game(sink, winner, reason);
    true
}

/// The backrow cards by lane (§3), then the cards lying on unit zones (R4665000).
fn backrow_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    let side = &state.players[player];
    let mut cards: Vec<&CardInstance> = (1..=BACKROW_ZONES)
        .filter_map(|lane| side.backrow.get((lane - 1) as usize).and_then(Option::as_ref))
        .collect();
    cards.extend(
        side.units
            .iter()
            .flatten()
            .flat_map(|pile| crate::zones::acting_in(pile))
            .filter(|card| crate::zones::lies_on_unit_zone(state, card)),
    );
    // R10343020: a Unit behind a front is in `units_of`.
    cards.extend(backrow_rears_of(state, player).filter(|rear| !crate::zones::is_standing_unit(state, rear)));
    cards
}

/// R46: a marked Indestructible unit switches to Attack Position and loses Taunt for the turn; a Field Spell
/// only drops its mark. §10.3 reports both: `positionSwitched` on a real switch (R91), the Taunt as
/// `keywordGranted` with `lost`, since it decides targets (§4.2 step 3). R4205000: a no-room steal's mark
/// stays.
fn resolve_indestructible_marks(sink: &mut EngineSink<'_>) {
    for player in PLAYER_IDS {
        let awaiting = |card: &&CardInstance| {
            card.marked_destroyed == Some(true) && card.unpreventable_destroy != Some(true)
        };
        // Only a card this will change is copied, here and below: each check walks both sides.
        let marked: Vec<CardInstance> = units_of(sink.state, player)
            .into_iter()
            .filter(awaiting)
            .cloned()
            .collect();
        for unit in marked {
            let view = crate::layers::unit_view(sink.state, &unit);
            if !has_keyword(&view.keywords, KeywordKind::Indestructible) || view.max_health <= 0 {
                continue;
            }
            if let Some(card) = find_instance_mut(sink.state, &unit.id) {
                card.marked_destroyed = Some(false);
            }
            // R5432000: later deaths are not the mark's, in the fuzz monitor's record.
            crate::causes::forget_doomed(sink, &unit.id);
            #[cfg(feature = "testkit")]
            crate::testkit::seams::forget_destroy_mark(sink, &unit.id);
            // R91: §10.10's 90° turn, none from Attack Position.
            if view.position != Position::Atk {
                if let Some(card) = find_instance_mut(sink.state, &unit.id) {
                    card.position = Some(Position::Atk);
                }
                sink.events.push(GameEvent::PositionSwitched {
                    instance_id: unit.id.clone(),
                    position: Position::Atk,
                });
            }
            // R347: Indestructible has no Taunt; the stamp counts if it loses that this turn (a Vanilla).
            let now = live_or(sink.state, &unit);
            let had_taunt = has_keyword(
                &crate::layers::unit_view(sink.state, &now).keywords,
                KeywordKind::Taunt,
            );
            let turn = sink.state.turn;
            if let Some(card) = find_instance_mut(sink.state, &unit.id) {
                card.taunt_suppressed_turn = Some(turn);
            }
            if had_taunt {
                sink.events.push(GameEvent::KeywordGranted {
                    instance_id: unit.id.clone(),
                    keyword: Keyword::Taunt,
                    lost: Some(true),
                });
            }
        }
        let marked: Vec<CardInstance> = backrow_of(sink.state, player)
            .into_iter()
            .filter(awaiting)
            .cloned()
            .collect();
        for card in marked {
            // R4594001: a guarded face-down card keeps its mark off too.
            if !has_keyword(
                &crate::layers::unit_view(sink.state, &card).keywords,
                KeywordKind::Indestructible,
            ) && !crate::face_down::face_down_indestructible(sink.state, &card)
            {
                continue;
            }
            if let Some(live_card) = find_instance_mut(sink.state, &card.id) {
                live_card.marked_destroyed = Some(false);
            }
            crate::causes::forget_doomed(sink, &card.id);
            #[cfg(feature = "testkit")]
            crate::testkit::seams::forget_destroy_mark(sink, &card.id);
        }
    }
}

/// R1849006: while an aura bars Defense Position (Stinkyscape #23), every Unit in it switches to Attack
/// Position, active player's first (R68): an effect's switch (R20), no exertion, reported as
/// `positionSwitched`. So do, aura or not, Indestructible (R2179000), Can't Defend (R2657000) and Evasive
/// (R3543002) and Wide (R10308001) Units. A Dormant card waits (R4454005).
fn leave_defense(sink: &mut EngineSink<'_>) {
    let barred = crate::restrictions::defense_barred(sink.state);
    for player in active_first(sink.state) {
        // R4454005: nothing reaches a Dormant card (R1839000) until it awakens.
        let defending: Vec<CardInstance> = units_of(sink.state, player)
            .into_iter()
            .filter(|unit| unit.position == Some(Position::Def) && !crate::slumber::is_slumbering(unit))
            .cloned()
            .collect();
        for unit in defending {
            let keeps_defending = || {
                let keywords = crate::layers::unit_view(sink.state, &unit).keywords;
                (crate::layers::taunt_works(&unit) || !has_keyword(&keywords, KeywordKind::Indestructible))
                    && !has_keyword(&keywords, KeywordKind::CantDefend)
                    && !has_keyword(&keywords, KeywordKind::Evasive)
                    && !has_keyword(&keywords, KeywordKind::Wide)
            };
            if !barred && keeps_defending() {
                continue;
            }
            if let Some(card) = find_instance_mut(sink.state, &unit.id) {
                card.position = Some(Position::Atk);
            }
            sink.events.push(GameEvent::PositionSwitched {
                instance_id: unit.id.clone(),
                position: Position::Atk,
            });
        }
    }
}

// One pass of §4.5 steps 3 to 5, and the remainder it owes (R113, R117)

/// R113: the `resume.hook` of a parked state-check pass, an engine name no `Script` can hold; `work.rs`
/// resumes it with `run_owed_deaths`, else R113's order is lost.
pub const DEATHS_WORK: &str = "@deaths";

const DEATHS_STEP: &str = "hooks";

/// The pass's key in `resume.data`.
const PASS_KEY: &str = "pass";

/// What a pass owes once its collected cards have moved (§4.5 steps 3 to 5):
///
/// - `owed`: step 3's Death hooks in R68's order, pre-move snapshots (`ctx.self` after R78's reset, R89,
///   R127).
/// - `reborn`: step 4's returns by id with reserved zones (R64), lest a removed body return.
/// - `collected`: step 5's `enteredGraveyard` report, less what Reborn took (R47).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct DeathPass {
    pub owed: Vec<CardInstance>,
    pub reborn: Vec<RebornEntry>,
    pub collected: Vec<CollectedEntry>,
    /// A Sacrifice's pass (§6.3), one effect of its list: finishing it runs no check (owed after the list,
    /// §4.5, R59); only the check's own pass repeats (§4.5 step 5). Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sacrificed: Option<bool>,
    /// R1852000: dead Starship Pieces as they died (R89), in R68's order, fused at the end; absent when none
    /// (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pieces: Option<Vec<CardInstance>>,
}

/// R4589003 (IA #118): a doubled Reborn keeps Reborn once, returning twice. Only ever `Some(true)`.
pub const REBORN_KEPT_KEY: &str = "@rebornKept";

/// One of step 4's returns. `token`: a unit token as it left, unfindable by id once gone (R11); `face`: its
/// summoned X/X (§7), the printed face (§10.4 layer 1) it returns with (R175).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RebornEntry {
    pub id: String,
    pub at: ZoneRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<CardInstance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<RebornFace>,
    /// R1081000: it stood in a backrow zone and returns there. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standing: Option<bool>,
    /// R3546003: the other three zones a returning GIGA holds, released at its return.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub giga_zones: Option<Vec<ZoneRef>>,
    /// R3996100: the Brittle a card summoned with Brittle returns with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brittle: Option<i32>,
    /// R4207000: it died into its exile pile and returns from there. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exiled: Option<bool>,
    /// R4589003: it returns Reborn and comes back again. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keeps: Option<bool>,
}

/// One of step 5's reports (`DeathPass.collected`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct CollectedEntry {
    pub id: String,
    pub def_id: String,
    pub owner: PlayerId,
}

/// R175: a Reborn body's summoned X/X face; §10.4 layer 1 reads it off `statsOverride`, which outlasts R78's
/// reset, lest a 0/0 token die again.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "camelCase")]
pub struct RebornFace {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats_override: Option<AttackHealth>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armor_override: Option<i32>,
}

fn reborn_face_of(state: &GameState, unit: &CardInstance) -> Option<RebornFace> {
    crate::zones::summoned_token_face(state, unit).map(|face| RebornFace {
        stats_override: face.stats_override,
        armor_override: face.armor_override,
    })
}

/// Plain JSON: what is parked must survive a round trip (§9.3, §10.1).
fn pass_json(pass: &DeathPass) -> Value {
    serde_json::to_value(pass).expect("a death pass is plain JSON (§9.3)")
}

fn instances_of(raw: Option<&Value>) -> Vec<CardInstance> {
    let Some(Value::Array(items)) = raw else {
        return Vec::new();
    };
    items
        .iter()
        .filter(|card| {
            card.as_object()
                .is_some_and(|card| card.get("id").is_some_and(Value::is_string))
        })
        .filter_map(|card| serde_json::from_value::<CardInstance>(card.clone()).ok())
        .collect()
}

fn entries_of<T: serde::de::DeserializeOwned>(raw: Option<&Value>) -> Vec<T> {
    let Some(Value::Array(items)) = raw else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| serde_json::from_value::<T>(item.clone()).ok())
        .collect()
}

/// What a `DEATHS_WORK` item owes (`None` for another), read defensively off JSON (§10.1).
pub fn owed_deaths_of(resume: &Resume) -> Option<DeathPass> {
    if resume.hook != DEATHS_WORK {
        return None;
    }
    let raw = resume.data.get(PASS_KEY)?;
    if !(raw.is_object() || raw.is_array()) {
        return None;
    }
    Some(DeathPass {
        owed: instances_of(raw.get("owed")),
        reborn: entries_of(raw.get("reborn")),
        collected: entries_of(raw.get("collected")),
        sacrificed: if raw.get("sacrificed") == Some(&Value::Bool(true)) {
            Some(true)
        } else {
            None
        },
        pieces: raw.get("pieces").map(|pieces| instances_of(Some(pieces))),
    })
}

/// The pass's continuation as `run_resumable_list`'s plan: a Death hook that asks parks its rest and the
/// pass's as one item (R113's order).
fn plan_for(pass: &DeathPass, owner: PlayerId) -> ResumePlan {
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert(PASS_KEY.to_string(), pass_json(pass));
    WorkPlan::new(engine_resume(DEATHS_WORK, DEATHS_STEP, data), owner)
}

/// Parks the pass's rest (R113), owned by the active player, at the work cursor: behind what the pausing hook
/// parked, ahead of the rest. R117: called the moment it pauses.
fn owe_deaths(sink: &mut EngineSink<'_>, pass: &DeathPass, step: Option<&PausedStep>) {
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert(PASS_KEY.to_string(), pass_json(pass));
    if let Some(step) = step {
        data.insert(
            PAUSE_KEY.to_string(),
            serde_json::to_value(step).expect("a paused step is plain JSON (§9.3)"),
        );
    }
    let resume = engine_resume(DEATHS_WORK, DEATHS_STEP, data);
    crate::work::push_work(sink, resume, None);
}

/// §4.5 step 4 and R175: no Reborn unless it `keeps` it (R4589003), no Vanilla, an X/X token's `face` kept.
fn prepare_body(card: &mut CardInstance, keeps: bool, face: Option<RebornFace>) {
    // R4589003: a kept Reborn stays.
    if !keeps {
        card.granted_keywords
            .retain(|keyword| keyword.kind() != KeywordKind::Reborn);
    }
    card.vanilla = false;
    if let Some(face) = face {
        if let Some(stats) = face.stats_override {
            card.stats_override = Some(stats);
        }
        if let Some(armor) = face.armor_override {
            card.armor_override = Some(armor);
        }
    }
}

/// §4.5 step 4: each collected Reborn unit returns to its reserved zone (Locked too: no play, R688) at 1
/// health without Reborn, reset (R78), Cry unfired, summoning sick (R83).
fn reborn_step(sink: &mut EngineSink<'_>, pass: &DeathPass) {
    // All return before any is set to 1 health, so layers reading others (R116) leave each at 1 (R89).
    let mut back: Vec<(String, ZoneRef)> = Vec::new();
    for entry in &pass.reborn {
        // R563: a C+ #35 that let the zone go gave it away; no return.
        if !crate::zones::is_reserved(sink.state, entry.at) {
            continue;
        }
        crate::zones::release_zone(sink.state, entry.at);
        // R3546003: a GIGA's other three zones.
        if let Some(zones) = &entry.giga_zones {
            for slot in zones {
                crate::zones::release_zone(sink.state, *slot);
            }
        }
        // R127: by id, lest a removed body return; a token rides in the pass (R11, R175), reset (R78).
        let mut copy = match &entry.token {
            None => match find_instance(sink.state, &entry.id) {
                Some(card) => card.clone(),
                None => continue,
            },
            Some(token) => reborn_token(crate::recursion_log::kept(sink.state), token),
        };
        // §4.5 step 4: only from the pile it died into (R4207000), lest a body a Death hook moved be in two
        // zones (§10.1).
        let pile = if entry.exiled == Some(true) {
            ZoneName::Exile
        } else {
            ZoneName::Graveyard
        };
        if entry.token.is_none() && copy.zone.z() != pile {
            continue;
        }
        prepare_body(&mut copy, entry.keeps == Some(true), entry.face);
        // R3996100: full Brittle N (the move reset it, R441), its cycle started by the return (R638).
        if let Some(count) = entry.brittle {
            crate::brittle_count::give_brittle_count(&*sink.state, &mut copy, count);
        }
        if entry.token.is_none()
            && let Some(card) = find_instance_mut(sink.state, &entry.id)
        {
            prepare_body(card, entry.keeps == Some(true), entry.face);
        }
        // R175: a unit that died atop a Stack returns on top, the card beneath (in the zone R64 reserved,
        // §3.2, R1829000) dormant again.
        let slot = ZoneSlot {
            player: entry.at.player,
            row: entry.at.row,
            lane: entry.at.lane,
        };
        // R7619008: a token's body is its snapshot, still naming the unit zone it died in, which placing it
        // would read as lying there (R4665000); it returns in Attack Position, as a body from its pile does.
        if entry.token.is_some() && slot.row == Row::Units && copy.position.is_none() {
            copy.position = Some(Position::Atk);
        }
        let options = PlaceOnFieldOptions { stack: Some(true) };
        let landed = if entry.standing == Some(true) {
            crate::zones::place_standing_on_field(sink.state, &mut copy, slot, options)
        } else {
            crate::zones::place_on_field(sink.state, &mut copy, slot, options)
        };
        if !landed {
            continue;
        }
        let owner = copy.owner;
        let id = copy.id.clone();
        let side = &mut sink.state.players[owner];
        side.graveyard.retain(|card| card.id != id);
        side.exile.retain(|card| card.id != id);
        let turn = sink.state.turn;
        // R4589003: a kept return is marked and regranted Reborn (R78 cleared grants), not spent.
        let keeps = entry.keeps == Some(true);
        if let Some(body) = find_instance_mut(sink.state, &id) {
            if keeps {
                body.memory
                    .insert(REBORN_KEPT_KEY.into(), serde_json::json!(true));
                crate::effects::buff::grant_onto(body, &Keyword::Reborn);
            } else {
                body.reborn_spent = Some(true);
            }
            body.summoned_turn = Some(turn);
        }
        back.push((id, entry.at));
    }
    for (id, _) in &back {
        let Some(body) = find_instance(sink.state, id).cloned() else {
            continue;
        };
        let max_health = crate::layers::unit_view(sink.state, &body).max_health;
        if let Some(card) = find_instance_mut(sink.state, id) {
            card.damage = (max_health - 1).max(0);
        }
    }
    for (id, at) in &back {
        let Some(body) = find_instance(sink.state, id) else {
            continue;
        };
        let event = GameEvent::Summoned {
            player: body.controller,
            instance_id: body.id.clone(),
            def_id: body.def_id.clone(),
            row: at.row,
            lane: at.lane,
            former_id: None,
            source_id: None,
            arrived_during: None,
            exits_from: None,
            creator: None,
            // R2783001.
            via: Some(KeywordKind::Reborn),
        };
        sink.events.push(event);
        // R783010: a Crater body Locks the zone it came back into.
        crate::crater::lock_on_arrival(sink, id);
    }
}

/// R4798000: the card `unit` (Reborn unspent) as `reborn_step` would return it if destroyed now (R78, R175,
/// R2618000), for the AI's kill prices. Placement is not modelled (zone, position, sickness, 1 health, a
/// doubled Reborn's keep R4589003, a Reborn Brittle R3996100).
pub fn reborn_body_of(state: &GameState, unit: &CardInstance) -> CardInstance {
    let face = reborn_face_of(state, unit);
    let kept = crate::recursion_log::kept(state);
    let mut body = if crate::zones::is_unit_token(state, unit) {
        let mut snapshot = unit.clone();
        crate::zones::forget_set_stats(&mut snapshot);
        reborn_token(kept, &snapshot)
    } else {
        let mut card = reborn_token(kept, unit);
        crate::zones::reset_price(&mut card);
        card
    };
    prepare_body(&mut body, false, face);
    body
}

/// R175: the body a Reborn unit token returns as: its snapshot with R78's reset applied here, as it reached
/// no pile, the card of the player it died under (R2618000).
fn reborn_token(kept: bool, snapshot: &CardInstance) -> CardInstance {
    let mut body = snapshot.clone();
    crate::origin::note_origin(kept, &mut body);
    body.owner = body.controller;
    crate::zones::reset_instance(&mut body);
    body
}

/// Reports only the cards still in a graveyard (R688: a Reborn return never stayed).
fn graveyard_step(sink: &mut EngineSink<'_>, pass: &DeathPass) {
    for entry in &pass.collected {
        let stayed = sink.state.players[entry.owner]
            .graveyard
            .iter()
            .any(|card| card.id == entry.id);
        if !stayed {
            continue;
        }
        sink.events.push(GameEvent::EnteredGraveyard {
            instance_id: entry.id.clone(),
            def_id: entry.def_id.clone(),
            owner: entry.owner,
        });
    }
}

/// §4.5 steps 3 to 5 for one pass: false when a prompt or the game's end stopped it, the rest on
/// `state.work`. `at` resumes the first `owed` card mid-list, with the pause's selections.
fn run_death_pass(sink: &mut EngineSink<'_>, pass: &mut DeathPass, at: Option<PausedStep>) -> bool {
    let mut resume_at = at;

    loop {
        if sink.state.result.is_some() {
            return false;
        }
        // R3925000: at the loop cap card text is off, so the Deaths still owed never run.
        if crate::loop_cap::capped(sink) {
            pass.owed.clear();
            break;
        }

        let Some(snapshot) = pass.owed.first().cloned() else {
            break;
        };

        // §9.3: the cards left wait for an open prompt (R113), all of step 3 if it opened first.
        if sink.state.pending.is_some() {
            owe_deaths(sink, pass, resume_at.as_ref());
            return false;
        }

        // §5.2: the snapshot's face; ME-GRANT (MD-D13): own Death, then each grant.
        let Some(hook) = crate::grants::death_hook_of(sink.state, &snapshot) else {
            pass.owed.remove(0);
            resume_at = None;
            continue;
        };

        let paused = resume_at.take();
        // R8517000: a Death answers its card's `destroyed`.
        let destroyed = crate::causes::latest(
            sink,
            |event| matches!(event, GameEvent::Destroyed { instance_id, .. } if *instance_id == snapshot.id),
        );
        // R2783000: a Death's first run is marked before its effects.
        if paused.is_none() {
            crate::hook_marks::mark_hook(sink, &snapshot, snapshot.controller, HookKind::Death);
            crate::causes::anchor_last(sink, destroyed);
        }
        let plan = plan_for(pass, snapshot.controller);
        let mut data: IndexMap<String, Value> = IndexMap::new();
        data.insert(
            SELF_KEY.to_string(),
            serde_json::to_value(&snapshot).expect("an instance is plain JSON (§10.1)"),
        );

        // A fused Death runs every ingredient's list (R77, R102). A pause parks the hook's rest with the
        // pass, or the pass alone if its last effect asked; the status tells which, as a nested pass parks
        // its own item (R156).
        let first_event = sink.events.len();
        let status = {
            let mut ctx = make_context(
                sink,
                Some(&snapshot),
                HookOptions {
                    controller: Some(snapshot.controller),
                    targets: Some(
                        paused
                            .as_ref()
                            .map(|step| step.targets.clone())
                            .unwrap_or_default(),
                    ),
                    modes: Some(paused.as_ref().map(|step| step.modes.clone()).unwrap_or_default()),
                    // R89: after R78's reset, the step it re-enters reads this snapshot.
                    data: Some(data),
                    parent: destroyed,
                },
            );
            // R174: a split hook keeps the mark its list began with.
            if let Some(exits_from) = paused.as_ref().and_then(|step| step.exits_from) {
                ctx.exits_from = Some(exits_from);
            }
            // R136: and what its head summoned before the pause.
            if let Some(summoned) = paused.as_ref().and_then(|step| step.summoned.clone()) {
                ctx.summoned = Some(summoned);
            }
            let effects = hook(&mut ctx);
            run_resumable_list(&mut ctx, &plan, effects, paused)
        };
        // R4265001: the copies still owed read this run's fresh ids.
        if let Some(events) = sink.events.get(first_event..) {
            crate::state::follow_fresh_ids(&mut pass.owed, events);
        }
        if status == ListStatus::Done {
            pass.owed.remove(0);
            continue;
        }
        if status == ListStatus::Over || sink.state.result.is_some() {
            return false;
        }
        if status == ListStatus::Asked {
            pass.owed.remove(0);
            owe_deaths(sink, pass, None);
        }
        return false;
    }

    // These ask nothing. R3925000: at the loop cap neither runs and the held zones go free.
    if crate::loop_cap::capped(sink) {
        release_reborn_zones(sink, pass);
        graveyard_step(sink, pass);
        return true;
    }
    reborn_step(sink, pass);
    graveyard_step(sink, pass);
    starship_step(sink, pass);
    true
}

/// R3925000: frees the zones `collect` held for Reborn returns (R64), with no body back.
fn release_reborn_zones(sink: &mut EngineSink<'_>, pass: &DeathPass) {
    for entry in &pass.reborn {
        if !crate::zones::is_reserved(sink.state, entry.at) {
            continue;
        }
        crate::zones::release_zone(sink.state, entry.at);
        for slot in entry.giga_zones.iter().flatten() {
            crate::zones::release_zone(sink.state, *slot);
        }
    }
}

/// R1852000: the pass's last step: each dead Starship Piece fuses a copy into its owner's Dormant Starship in
/// R68's order, after the Reborn bodies took their zones. Asks nothing.
fn starship_step(sink: &mut EngineSink<'_>, pass: &DeathPass) {
    for snapshot in pass.pieces.iter().flatten() {
        if sink.state.result.is_some() {
            return;
        }
        crate::starship::fuse_dead_piece(sink, snapshot);
    }
}

/// `work.rs`'s handler for `DEATHS_WORK` (SURFACE §6.6): the parked pass (R113, R122), then the check (§4.5
/// step 5), except after a Sacrifice's pass, whose list's rest comes first (§4.5, R59): a later heal in its
/// Cry lands first, and a Tribute paid at §10.5 step 2 leaves the check to step 4's loop (R118).
pub fn run_owed_deaths(sink: &mut EngineSink<'_>, item: &WorkItem) {
    let Some(mut pass) = owed_deaths_of(&item.resume) else {
        return;
    };
    if !run_death_pass(sink, &mut pass, paused_of(&item.resume.data)) {
        return;
    }
    if pass.sacrificed != Some(true) {
        state_check(sink);
    }
}

// The check itself (§4.5)

// §4.5 loops until nothing changes; `STATE_CHECK_PASS_CAP` (rule 9) bounds a runaway loop loudly (R69, R89).

/// How a collected card left (§6.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DeathCause {
    Collected,
    Sacrificed,
}

/// One collected card as read before any moved.
struct ReadCard {
    unit: CardInstance,
    reborn: bool,
    /// R1852000: it dies as a Starship Piece.
    piece: bool,
    attack: i32,
    max_health: i32,
    at: Option<ZoneRef>,
    token: bool,
    standing: bool,
    /// R4395001: a Field Spell, Trap or Field Trap dying in a unit zone (Animated, R383).
    animated: bool,
    /// R4423000: when not its face's printed type.
    died_as: Option<CardType>,
    /// R1849002, R4207000: a destroy-to-exile aura exiles it.
    exiled: bool,
    snapshot: CardInstance,
}

/// R9234000: the `death_name` of the card it is (R9157000, R3538002), whatever text runs on it.
fn death_name_of(state: &GameState, card: &CardInstance) -> Option<String> {
    let id = crate::catalog::past_card_of(crate::catalog::identity_of(&card.def_id));
    crate::scripts::script_of(state, id)
        .base
        .flags()
        .death_name
        .clone()
}

/// R9234000: counted before any Death runs; those with a Death first, else in R68's order.
fn note_named_deaths(sink: &mut EngineSink<'_>, read: &[ReadCard]) {
    let mut named: Vec<(bool, String, String)> = read
        .iter()
        .filter_map(|card| {
            let name = death_name_of(sink.state, &card.snapshot)?;
            let silent = crate::grants::death_hook_of(sink.state, &card.snapshot).is_none();
            Some((silent, name, card.snapshot.id.clone()))
        })
        .collect();
    named.sort_by_key(|(silent, ..)| *silent);
    let turn = sink.state.turn;
    for (_, name, id) in named {
        let record = sink
            .state
            .named_deaths
            .get_or_insert_with(IndexMap::new)
            .entry(name)
            .or_default();
        if record.turn != turn {
            *record = NamedDeaths {
                turn,
                ids: Vec::new(),
            };
        }
        record.ids.push(id);
    }
}

/// R4423000: the type it dies as when not its printed one (a set Cloaked card a Trap or Field Trap, R3777000;
/// one in a unit zone a Unit, R383), read before any leaves (R89).
fn died_as(state: &GameState, card: &CardInstance) -> Option<CardType> {
    let now = crate::faces::card_type_of(state, card);
    (now != crate::faces::card_type_of_face(state, &card.def_id, card.radiant)).then_some(now)
}

/// R9983002.
fn death_place(at: ZoneRef, card: &CardInstance) -> DeathPlace {
    let lanes = crate::giga::lanes_of(card);
    DeathPlace {
        row: at.row,
        first: lanes.first().copied().unwrap_or(at.lane),
        last: lanes.last().copied().unwrap_or(at.lane),
    }
}

/// §4.5 step 1: moves the collected cards at once in R68's order, returning what steps 3 to 5 owe. All are
/// read before any moves, as layers read the others, so what each "was as it died" (R89) is not up to lane
/// order. A Sacrifice (§6.3) names no killer (R42) and bypasses Indestructible. A card a destroy-to-exile
/// aura (R1849002) or a "would go to a graveyard" replacement (B5 E5) sends elsewhere still died (R4207000).
fn collect(sink: &mut EngineSink<'_>, dying: &[CardInstance], cause: DeathCause) -> DeathPass {
    let mut pass = DeathPass::default();

    let read: Vec<ReadCard> = dying
        .iter()
        .map(|card| {
            let unit = live_or(sink.state, card);
            let view = crate::layers::unit_view(sink.state, &unit);
            ReadCard {
                reborn: has_keyword(&view.keywords, KeywordKind::Reborn),
                piece: crate::starship::dies_as_piece(sink.state, &unit),
                attack: view.attack,
                max_health: view.max_health,
                at: crate::zones::slot_of(sink.state, &unit),
                token: crate::zones::is_unit_token(sink.state, &unit),
                standing: crate::zones::stands_in_backrow(sink.state, &unit),
                // R4665000: a card lying on a unit zone dies as a backrow card.
                animated: matches!(unit.zone, Zone::Field { row: Row::Units, .. })
                    && crate::faces::card_type_of_face(sink.state, &unit.def_id, unit.radiant)
                        != crate::CardType::Unit
                    && !crate::zones::lies_on_unit_zone(sink.state, &unit),
                // R1849002: judged before any moves, so a dying aura card exiles itself; not a Sacrifice.
                exiled: cause == DeathCause::Collected
                    && crate::replacements::destroy_exiles(sink.state, &unit),
                died_as: died_as(sink.state, &unit),
                // R78 resets it as it leaves; step 3's Death reads this (R89).
                snapshot: unit.clone(),
                unit,
            }
        })
        .collect();

    // R2396000: killers whose "Whenever this destroys a Unit" answers once gone, as they stand.
    let gone_killers: IndexMap<String, CardInstance> = if cause == DeathCause::Sacrificed {
        IndexMap::new()
    } else {
        read.iter()
            .filter_map(|card| card.snapshot.last_damaged_by.as_deref())
            .filter_map(|killer_id| {
                read.iter()
                    .find(|other| other.unit.id == killer_id)
                    .map(|other| other.snapshot.clone())
                    .or_else(|| {
                        find_instance(sink.state, killer_id)
                            .filter(|killer| matches!(killer.zone, Zone::Field { .. }))
                            .cloned()
                    })
            })
            .filter(|killer| crate::triggers::answers_kills_when_gone(sink.state, killer))
            .map(|killer| (killer.id.clone(), killer))
            .collect()
    };

    // R8974001: who controlled a killer that will not tell once moved: a token is gone (R11), a stolen card
    // exiled is its owner's again (R78; not in a graveyard, R2618000).
    let lost_controllers: IndexMap<String, PlayerId> = read
        .iter()
        .filter(|killer| {
            killer.token || (killer.exiled && killer.snapshot.controller != killer.snapshot.owner)
        })
        .map(|killer| (killer.unit.id.clone(), killer.snapshot.controller))
        .collect();

    // R9983002: read before any leaves, so a teller dying with them tells too.
    let told = PLAYER_IDS.into_iter().any(|player| {
        crate::damage::acting_texts_with(sink.state, player, Feature::tells_death_places)
            .into_iter()
            .any(|card| crate::scripts::flags_of(sink.state, card).tells_death_places == Some(true))
    });

    // R463: all collected cards leave the field before any lands, so a "would go to a graveyard" replacement
    // (B5 E5) reads them all gone, a dying Voidwalker's aura too.
    for card in &read {
        crate::zones::remove_from_field(sink.state, &card.unit, Default::default());
    }
    // R823 (Meditative #10): a Death reruns per extra run of its controller's multiplier, on the same
    // snapshot (R89), read once all are gone (R463); R4589003 reads the Death-only one too.
    let mut extra: IndexMap<PlayerId, usize> = IndexMap::new();
    for player in PLAYER_IDS {
        let runs = crate::multipliers::death_runs(sink.state, player);
        extra.insert(player, runs.max(0) as usize);
    }
    // R4589003 (IA #118): whose Reborns happen twice (R823).
    let mut doubled: IndexMap<PlayerId, bool> = IndexMap::new();
    for player in PLAYER_IDS {
        doubled.insert(player, crate::multipliers::reborns_doubled(sink.state, player));
    }

    note_named_deaths(sink, &read);

    for mut card in read {
        // R2783001: the keyword its death came by; a Sacrifice has none.
        let via = sink
            .frontier
            .get_mut()
            .death_via
            .shift_remove(&card.snapshot.id)
            .filter(|_| cause != DeathCause::Sacrificed);
        let to = if card.exiled {
            OffFieldZone::Exile
        } else {
            OffFieldZone::Graveyard
        };
        let landed = crate::zones::move_to_zone(sink.state, &mut card.unit, to, Default::default());
        // R55, R11: counted as `zones::exile_to_pile` counts; a redirect counts its own.
        if card.exiled && landed == MoveResult::Moved {
            sink.state.counters.exiled += 1;
        }
        // R4207000 (superseding R461): it died; step 5's `enteredGraveyard` is not its own.
        let elsewhere = card.exiled || landed == MoveResult::Replaced;
        pass.owed.push(card.snapshot.clone());
        // R7770007: its linked partner is destroyed, dying at the next pass.
        crate::effects::lanes::destroy_linked_partner(sink.state, &card.snapshot);
        // R1852000: fused by the pass's last step.
        if card.piece {
            pass.pieces
                .get_or_insert_with(Vec::new)
                .push(card.snapshot.clone());
        }
        let runs = extra.get(&card.snapshot.controller).copied().unwrap_or(0);
        // R823, R1107: a granted Death reruns too (own first, then each grant).
        if runs > 0 && crate::grants::death_hook_of(sink.state, &card.snapshot).is_some() {
            for _ in 0..runs {
                pass.owed.push(card.snapshot.clone());
            }
        }
        if !elsewhere {
            pass.collected.push(CollectedEntry {
                id: card.unit.id.clone(),
                def_id: card.unit.def_id.clone(),
                owner: card.unit.owner,
            });
        }
        if card.reborn
            && let Some(at) = card.at
        {
            crate::zones::reserve_zone(sink.state, at);
            // R3546003, R9762001: a GIGA or a wide Unit holds every other zone it fills.
            let rest: Vec<ZoneRef> = crate::giga::size_of(&card.snapshot)
                .slots(at)
                .unwrap_or_default()
                .into_iter()
                .filter(|slot| *slot != at)
                .collect();
            for slot in &rest {
                crate::zones::reserve_zone(sink.state, *slot);
            }
            let giga_zones = (!rest.is_empty()).then_some(rest);
            // R175: a token in no pile, its summoned X/X off the snapshot (R78).
            let face = reborn_face_of(sink.state, &card.snapshot);
            pass.reborn.push(RebornEntry {
                id: card.unit.id.clone(),
                at,
                token: if card.token {
                    let mut body = card.snapshot.clone();
                    crate::zones::forget_set_stats(&mut body);
                    Some(body)
                } else {
                    None
                },
                face,
                standing: if card.standing { Some(true) } else { None },
                giga_zones,
                brittle: card
                    .snapshot
                    .memory
                    .get(crate::effects::summon::REBORN_BRITTLE_KEY)
                    .and_then(Value::as_i64)
                    .and_then(|count| i32::try_from(count).ok()),
                // R4207000: died into its exile pile.
                exiled: (card.unit.zone.z() == ZoneName::Exile).then_some(true),
                // R4589003: a doubled Reborn with no marker keeps Reborn once.
                keeps: (doubled[&card.snapshot.controller]
                    && !card.snapshot.memory.contains_key(REBORN_KEPT_KEY))
                .then_some(true),
            });
        }
        sink.state.counters.destroyed += 1;
        // R42, R89: the unit whose hit took it from above 0 health to 0 or less (or Poisonous marked it); a
        // destroy mark clears it, so a spell's, an aura's or a sacrifice's kill has no killer.
        let killer_id = if cause == DeathCause::Sacrificed {
            None
        } else {
            card.snapshot.last_damaged_by.clone()
        };
        // R2396000: a gone killer that answers this kill waits for its dispatch.
        if let Some(killer) = killer_id.as_ref().and_then(|id| gone_killers.get(id)) {
            sink.state
                .kill_snapshots
                .get_or_insert_with(IndexMap::new)
                .insert(card.unit.id.clone(), killer.clone());
        }
        // R3550006: a credited kill meets the killer's kill deadlines before the event.
        if let Some(killer) = killer_id.as_ref() {
            crate::effects::delay::meet_kill_deadlines(sink.state, killer);
        }
        let killer_controller = killer_id
            .as_ref()
            .and_then(|id| lost_controllers.get(id))
            .copied();
        // R89: what the card was, as R78 resets it.
        sink.events.push(GameEvent::Destroyed {
            instance_id: card.unit.id.clone(),
            def_id: card.unit.def_id.clone(),
            owner: card.unit.owner,
            // The move reset the controller (R78).
            controller: card.snapshot.controller,
            attack: card.attack,
            max_health: card.max_health,
            killer_id,
            // R89: its face at death, which a gone token cannot tell (C+ #12.8, R409).
            radiant: if card.snapshot.radiant { Some(true) } else { None },
            // R4395001: an Animated card died as a Unit (R383).
            animated: card.animated.then_some(true),
            // R4423000: when not its printed type.
            died_as: card.died_as,
            // R8817000: off the snapshot, before R78's reset.
            token_face: crate::zones::copied_token_face(sink.state, &card.snapshot),
            killer_controller,
            fell: card.at.filter(|_| told).map(|at| death_place(at, &card.snapshot)),
            via,
        });
        // R8517000: a death answers what doomed it (a lethal hit, a Destroy mark's list).
        crate::causes::anchor_death(sink, &card.unit.id);
        // R4589000: the Unit deaths the Recursion cards read back.
        if let Some(died) = sink.events.last().cloned()
            && crate::query::is_unit_death(sink.state, &died)
        {
            crate::recursion_log::note_death(sink.state, &died);
        }
        // R4207000: where it went, as `zones::exile_to_pile` and B5 E5 report.
        if card.exiled {
            sink.events.push(GameEvent::Exiled {
                instance_id: card.unit.id.clone(),
                def_id: card.unit.def_id.clone(),
                owner: card.unit.owner,
            });
        } else if landed == MoveResult::Replaced {
            crate::zones::report_graveyard_landing(sink, &card.unit, landed);
        }
    }

    pass
}

/// §6.3 Sacrifice: the card goes to its controller's graveyard at once (R2618000), bypassing Indestructible,
/// and "counts as a death": §4.5's in full, with the destroyed counter (R55), `destroyed` (R89), its Death
/// off the snapshot (R78) and §6.1's Reborn at 1 health (R64, R83). A Death hook that asks parks the rest
/// (R113). The hero check waits for the check after the effect (R59).
pub fn sacrifice_now(sink: &mut EngineSink<'_>, card: &CardInstance) {
    // R1220: an Untributable card is not sacrificed.
    if crate::query::is_untributable(sink.state, card) {
        return;
    }
    let mut pass = collect(sink, std::slice::from_ref(card), DeathCause::Sacrificed);
    pass.sacrificed = Some(true);
    run_death_pass(sink, &mut pass, None);
}

/// §6.3 Tribute: "sacrifice X of your units" is one payment (R101), dying together as in §4.5 step 1, Deaths
/// in R68's order, not the client's listing.
pub fn sacrifice_together(sink: &mut EngineSink<'_>, cards: &[CardInstance]) {
    // R1220: Untributable cards drop out first.
    let cards: Vec<CardInstance> = cards
        .iter()
        .filter(|card| !crate::query::is_untributable(sink.state, card))
        .cloned()
        .collect();
    if cards.is_empty() {
        return;
    }
    // R68: active side first; units, then backrow; lane 1 up.
    let order = active_first(sink.state);
    let mut ordered: Vec<CardInstance> = Vec::new();
    for player in order {
        for row in BOTH_ROWS {
            for lane in 1..=crate::zones::row_size(row) {
                for card in &cards {
                    if let Some(at) = crate::zones::slot_of(sink.state, card)
                        && at.player == player
                        && at.row == row
                        && at.lane == lane
                    {
                        ordered.push(card.clone());
                    }
                }
            }
        }
    }
    let mut pass = collect(sink, &ordered, DeathCause::Sacrificed);
    pass.sacrificed = Some(true);
    run_death_pass(sink, &mut pass, None);
}

/// R4154205 (Stinkyscape #70): runs `cards`' Death hooks now, in order, as §4.5 step 3 does, off each as it
/// stands (R89). None dies: no Reborn, `destroyed`, graveyard step or state check (the list's follows, R59).
/// The multiplier (R823) reruns each; a hook that asks parks the rest (R113).
pub fn run_death_hooks(sink: &mut EngineSink<'_>, cards: &[CardInstance]) {
    let mut owed: Vec<CardInstance> = Vec::new();
    for card in cards {
        if crate::grants::death_hook_of(sink.state, card).is_none() {
            continue;
        }
        let extra = crate::multipliers::death_runs(sink.state, card.controller).max(0) as usize;
        for _ in 0..=extra {
            owed.push(card.clone());
        }
    }
    if owed.is_empty() {
        return;
    }
    let mut pass = DeathPass {
        owed,
        sacrificed: Some(true),
        ..DeathPass::default()
    };
    run_death_pass(sink, &mut pass, None);
}

/// MD-D31, R1124: §4.5 step 1 exiles damage-marked units before deaths, in R68's order, by §6.3 Exile's move
/// (R11, R55): no Death, Reborn or `destroyed` (R1124), even after a lethal hit.
fn exile_marked(sink: &mut EngineSink<'_>) {
    let order = active_first(sink.state);
    let mut marked: Vec<CardInstance> = Vec::new();
    for player in order {
        marked.extend(
            units_of(sink.state, player)
                .into_iter()
                .filter(|unit| unit.marked_exiled == Some(true))
                .cloned(),
        );
    }
    for unit in marked {
        let Some(live) = find_instance(sink.state, &unit.id).cloned() else {
            continue;
        };
        if live.marked_exiled != Some(true) {
            continue;
        }
        crate::zones::exile_to_pile(sink, live);
    }
}

/// R42: a survivor above 0 health drops `last_damaged_by`, so a later death by layers has no killer.
fn forget_spent_killers(sink: &mut EngineSink<'_>, survivors: &[CardInstance]) {
    for unit in survivors {
        if crate::layers::unit_view(sink.state, unit).health > 0
            && let Some(card) = find_instance_mut(sink.state, &unit.id)
        {
            card.last_damaged_by = None;
        }
    }
}

/// The cards acting on the field, active side first (units, backrow, lane 1 up).
pub(crate) fn permanents_in_play(state: &GameState) -> Vec<&CardInstance> {
    let first = state.active;
    let mut out: Vec<&CardInstance> = Vec::new();
    for player in [first, first.opponent()] {
        for lane in 1..=UNIT_ZONES {
            // R4665000: with the backrow cards.
            if let Some(pile) = state.players[player]
                .units
                .get((lane - 1) as usize)
                .and_then(|pile| pile.as_ref())
            {
                out.extend(
                    crate::zones::acting_in(pile)
                        .iter()
                        .filter(|card| !crate::zones::lies_on_unit_zone(state, card)),
                );
            }
        }
        out.extend(
            backrow_rears_of(state, player).filter(|rear| crate::zones::is_standing_unit(state, rear)),
        );
        out.extend(backrow_of(state, player));
    }
    out
}

pub fn state_check(sink: &mut EngineSink<'_>) {
    // R5432000: the check's events are the game's, in the fuzz monitor's record; R8517000: and its causes.
    let frame = crate::causes::open_game(sink, crate::causes::Step::Root);
    #[cfg(feature = "testkit")]
    let run_from = crate::testkit::seams::open_span(sink);
    state_check_now(sink);
    #[cfg(feature = "testkit")]
    crate::testkit::seams::close_game_span(sink, run_from, crate::testkit::seams::GameStep::StateCheck);
    crate::causes::close(sink, frame);
}

fn state_check_now(sink: &mut EngineSink<'_>) {
    // R6554000: no card holds both Lucky and Unlucky, whatever changed its face since it was last settled.
    crate::luck::settle_all(sink.state);
    // R7771000: natural ranks for the cards that need one, while a ranked Field Spell stands; R7771003: Always
    // Radiant.
    crate::ranks::settle_ranks(sink);
    // R3925000: at the loop cap the dead go with their text off.
    if crate::loop_cap::capped(sink) {
        capped_check(sink);
        return;
    }
    // R460, R1875006: cards whose would-die replacement fired this check, once each.
    let mut resolved_first: Vec<String> = Vec::new();
    for pass in 0..STATE_CHECK_PASS_CAP {
        if sink.state.result.is_some() {
            return;
        }
        // R3925000: a check still going at the loop cap stops; the trip judged the board.
        if crate::loop_cap::halted(sink, pass) {
            capped_check(sink);
            return;
        }
        // R446: a carrierless Unit steps down, or is marked destroyed with no zone.
        crate::carriers::settle_carried(sink);
        resolve_indestructible_marks(sink);
        leave_defense(sink);
        crate::afflictions::hold_duo_burns(sink);
        crate::modifiers::end_orphaned_modifiers(sink);
        crate::modifiers::install_lasting_modifiers(sink);
        // R403: a permanent (face-down too, not Vanilla) whose `tribute_when` holds is sacrificed first; R1839000:
        // never a Dormant one, whose text is off.
        let tributes: Vec<CardInstance> = {
            let state = &*sink.state;
            // #892: one aura table for all.
            let auras = AuraTable::lazy(state);
            let sacrificed_when =
                |card: &&CardInstance| crate::scripts::declares(state, card, Feature::tribute_when);
            let standing = if state.may_have(Feature::tribute_when) {
                permanents_in_play(state)
            } else {
                Vec::new()
            };
            standing
                .into_iter()
                .filter(sacrificed_when)
                .filter(|card| {
                    !crate::slumber::is_slumbering(card)
                        // R1220: else it loops to the pass cap.
                        && !crate::query::is_untributable_in(&auras, card)
                        && crate::scripts::script_of(state, *card)
                            .tribute_when
                            .as_ref()
                            .is_some_and(|when| {
                                when(HookArgs {
                                    state,
                                    self_: card,
                                    radiant: card.radiant,
                                })
                            })
                })
                .cloned()
                .collect()
        };
        if !tributes.is_empty() {
            // R5453000: I18 learns each Tribute (testkit::seams).
            #[cfg(feature = "testkit")]
            for card in &tributes {
                crate::testkit::seams::record_hook_run(
                    sink,
                    &card.id,
                    crate::testkit::seams::HookRunKind::TributeWhen,
                );
            }
            sacrifice_together(sink, &tributes);
            if sink.state.result.is_some() || sink.state.pending.is_some() {
                return;
            }
            continue;
        }

        // R5865311: an exile aura's low-cost permanents go first, restarting the check.
        if crate::exile_aura::exile_cheap_permanents(sink) {
            continue;
        }
        // MD-D31, R1124: it asks nothing, so an open prompt (R156) is no bar.
        exile_marked(sink);
        if sink.state.result.is_some() {
            return;
        }
        // R1850003, R1850002, R1850005: card-on-card rules, restarting on change; then R2280001's animations.
        if crate::card_on_card::release_held(sink)
            || crate::card_on_card::standing_text(sink)
            || crate::animated::animate_owed(sink)
            || crate::geometry::swallow_standing(sink)
        {
            continue;
        }

        let dying = dying_now(sink);

        if dying.is_empty() {
            // R2783001: nothing died, so no keyword says how.
            sink.frontier.get_mut().death_via.clear();
            crate::causes::forget_all_doomed(sink);
            // R850: a hero at 0 loses first, then a held win wins.
            if hero_check(sink) || crate::win_conditions::win_check(sink) {
                return;
            }
            // R3569000: Tears of the Kwzki Tree turns every card Radiant; R3908000: that can change what
            // dies, so the check restarts.
            if crate::effects::radiant::radiate_world(sink) {
                continue;
            }
            // R7770011: a bulwark's Vanilla follows the zones it covers, which can change what dies.
            if crate::effects::lanes::sync_bulwarks(sink.state) {
                continue;
            }
            // R5236002: a spent non-Unit goes to its owner's graveyard by a plain move after its activation
            // resolved.
            if crate::subsystems::activate::send_spent_out_to_graveyard(sink) {
                if sink.state.result.is_some() || sink.state.pending.is_some() {
                    return;
                }
                continue;
            }
            // R3536001, R3536002: standing "Evolves when" and marked cards evolve.
            crate::evolution::evolve_standing(sink);
            // R3558001, R3558002, R3558007: lends sync, pairs meet, deck casts queue.
            crate::hand_order::sync_hand_auras(sink);
            // R5865203: the heroes' health auras.
            crate::items::sync_hero_health_auras(sink);
            crate::hand_order::meet_pairs(sink);
            crate::deck_cast::queue_deck_casts(sink);
            // B5 E33, R404: a quest completed by what happened is noticed now.
            crate::subsystems::quests::notice_quests(sink);
            return;
        }

        // B5 E5: before any moves, the dying meet "would die" replacements (Classic #14), which may pull them
        // out (R462); R4205000: not a no-room steal's card, kept out as R462 keeps a Sacrifice, lest a
        // flicker keep it. It dies in R68's order.
        let preventable: Vec<CardInstance> = dying
            .iter()
            .filter(|card| card.unpreventable_destroy != Some(true))
            .cloned()
            .collect();
        let remaining: Vec<CardInstance> =
            match crate::replacements::would_die_window(sink, &preventable, &mut resolved_first) {
                crate::replacements::WouldDie::Die(left) => dying
                    .into_iter()
                    .filter(|card| {
                        card.unpreventable_destroy == Some(true) || left.iter().any(|kept| kept.id == card.id)
                    })
                    .collect(),
                // R1875006: a replacement resolved first: judge again.
                crate::replacements::WouldDie::StartOver => {
                    if sink.state.result.is_some() || sink.state.pending.is_some() {
                        return;
                    }
                    continue;
                }
            };
        let mut collected = collect(sink, &remaining, DeathCause::Collected);
        // R2783001: every keyword, before the death pass: one for a unit a "would die" replacement spared
        // says nothing of a later death; one a Death hook's hit records is the next pass's.
        sink.frontier.get_mut().death_via.clear();
        crate::causes::forget_all_doomed(sink);

        // Step 2: heroes.
        if hero_check(sink) {
            return;
        }

        // Steps 3 to 5; a Death hook's prompt pauses them and `run_owed_deaths` resumes the check.
        if !run_death_pass(sink, &mut collected, None) {
            return;
        }
    }

    // §4.5 repeats "until nothing changes"; the loop cap (R3925000) halts first, so play never gets here.
    panic!("the board did not settle in {STATE_CHECK_PASS_CAP} passes");
}

/// §4.5 step 1's collection in R68's order, kept by §4.5 step 3's Deaths: active side first, units then
/// backrow by lane, so a backrow Death (Classic+ #61, #12.8) fires in its side's place. A survivor forgets a
/// spent killer (R42).
fn dying_now(sink: &mut EngineSink<'_>) -> Vec<CardInstance> {
    let order = active_first(sink.state);
    let (dying_ids, survivors) = {
        let units: Vec<&CardInstance> = order
            .iter()
            .flat_map(|player| units_of(sink.state, *player))
            .collect();
        // #892: one aura table for all.
        let auras = AuraTable::lazy(&*sink.state);
        let dying_ids: Vec<String> = units
            .iter()
            .filter(|unit| is_dying(&auras, unit))
            .map(|unit| unit.id.clone())
            .collect();
        // Copied only with a killer to forget.
        let survivors: Vec<CardInstance> = units
            .into_iter()
            .filter(|unit| unit.last_damaged_by.is_some() && !dying_ids.contains(&unit.id))
            .cloned()
            .collect();
        (dying_ids, survivors)
    };
    forget_spent_killers(sink, &survivors);
    let mut dying: Vec<CardInstance> = Vec::new();
    for player in order {
        dying.extend(
            units_of(sink.state, player)
                .into_iter()
                .filter(|unit| dying_ids.contains(&unit.id))
                .cloned(),
        );
        // R1081000: a backrow Unit is in `units_of` already.
        dying.extend(
            backrow_of(sink.state, player)
                .into_iter()
                .filter(|card| card.marked_destroyed == Some(true))
                .filter(|card| !crate::zones::is_standing_unit(sink.state, card))
                .cloned(),
        );
    }
    dying
}

/// R3925000: the check at the loop cap, text off: the dead are collected (§4.5 step 1) with no replacement,
/// Death, Reborn or fusion; the hero check, then a held win (R850), still end the game. It adds no card, so
/// it settles.
fn capped_check(sink: &mut EngineSink<'_>) {
    for _pass in 0..STATE_CHECK_PASS_CAP {
        if sink.state.result.is_some() {
            return;
        }
        let dying = dying_now(sink);
        if dying.is_empty() {
            sink.frontier.get_mut().death_via.clear();
            crate::causes::forget_all_doomed(sink);
            let _ = hero_check(sink) || crate::win_conditions::win_check(sink);
            return;
        }
        let mut collected = collect(sink, &dying, DeathCause::Collected);
        sink.frontier.get_mut().death_via.clear();
        crate::causes::forget_all_doomed(sink);
        if hero_check(sink) {
            return;
        }
        // Step 3 runs no Death while capped; Reborn's zones go free.
        run_death_pass(sink, &mut collected, None);
    }
    panic!("the capped board did not settle in {STATE_CHECK_PASS_CAP} passes (R3925000)");
}
