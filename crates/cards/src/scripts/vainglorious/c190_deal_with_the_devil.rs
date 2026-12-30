//! SPEC §8.16 VG #190 Deal with the Devil (R5865010, R7767003, R7767004, R7767005, R7767006, R7784009, R7784010,
//! R8389003, R767000, R9131012, R177, R4665000, R9067000, R9994005, R10343015).
//! Before #9131 (`script_before_9131`) Cast on Discard and its own "End of turn: Discard this" (E14). Since issue #8389 its four deals are declared
//! modes (R81): a play names one, and a cast that names none rolls one (R7784010), its discard cast asking
//! none (`discardCastRollsModes`, R8389003); an `optionTaken` cue names the deal as it begins (R8389003). Crowdsourced Help's Wardrum Blob
//! holds its off step in memory (S #147.2, R7784009). `script_before_balance_vg_i` rolls on every cast.
//! Since #8566 (R8566015, R8566016): Payday Loan stops crystal growth, and Midas's Touch lasts;
//! `script_before_balance_vg_ii` keeps the deals before. Since #9131 Midas's Touch gives Brittle `brittle` too, and
//! the card counts its plays (R429) for the AI (R9131020). Since #9305 (R7784010) Radiant Midas's Touch also reaches
//! its Field Spells and Traps in play, only Units gaining Fragile and Brittle; `script_before_9305` passes them by.
//! Since #9067 (R9067000) it also adds a `radiantPlays` modifier, so each later play, a Spell too, resolves on its
//! Radiant face (R214); the watch keeps the summons, the casts and Fragile. `script_before_9067` has the watch alone.
//! Since #9994 (R9994005) Midas's Touch makes the first card (Radiant: two) played each turn Radiant and gives every
//! permanent Brittle, Payday Loan pays its mana at once, and Metal Flesh and Crowdsourced Help changed their
//! numbers; `script_before_9994` keeps the deals before.
//! Since #10343 (R10343015) Midas's Touch gives no Brittle and the Wardrum Blob's acts come in a fixed round, one that
//! hurts and then one (Radiant: two) that helps; `script_before_10343` keeps the deals before.

use jackioh_engine::effects::{chosen_options, give_brittle};
use jackioh_engine::plague::reachable_permanents_on_field;
use jackioh_engine::prelude::*;
use jackioh_engine::query::zone_cards;
use jackioh_engine::zones::OffFieldZone;

use crate::scripts::stinkyscape::c147_2_wardrum_blob::ID as WARDRUM_BLOB;

pub const ID: &str = "vainglorious-190";

const DEALS: i32 = 4;
const METAL_FLESH: i32 = 0;
const MIDAS: i32 = 1;
const CROWDSOURCED: i32 = 2;
const DEAL_NAMES: [&str; 4] = ["Metal Flesh", "Midas's Touch", "Crowdsourced Help", "Payday Loan"];
/// "Set your HP to (1)", until #9994 declared `health`.
const METAL_FLESH_HEALTH: i32 = 1;
/// R9994005: "Your first (Radiant: two) card(s) you play each turn".
const MIDAS_PLAYS: i32 = 1;
const MIDAS_PLAYS_RADIANT: i32 = 2;
/// R7784009: each act's added chance to be harmful, in percent (Radiant: a little off).
const OFF_STEP_BASE: i32 = 25;
const OFF_STEP_RADIANT: i32 = 15;
const OFF_STEP_BASE_BEFORE_9994: i32 = 20;
const OFF_STEP_RADIANT_BEFORE_9994: i32 = 10;
/// R7784009: the Blob's memory keys.
pub const OFF_STEP: &str = "offStep";
const OFF_ACTS: &str = "offActs";
/// R10343015: how many helpful acts follow each harmful one, in the Blob's memory.
pub const OFF_ROUND: &str = "offRound";
const HELPS_A_ROUND: i32 = 1;
const HELPS_A_ROUND_RADIANT: i32 = 2;
/// "Reduce your max mana by 1".
const PAYDAY_UPKEEP: i32 = 1;
/// R8566016: Midas's Touch's watch step.
const MIDAS_STEP: &str = "midas";
/// R9131012: Midas's Touch's Brittle: its declared number, and the watch's data key.
const BRITTLE: &str = "brittle";

fn metal_flesh(ctx: &EffectContext<'_>) -> Vec<Effect> {
    vec![
        set_health(json_as(
            json!({ "to": { "of": "selfHero" }, "value": param_or(ctx, "health", METAL_FLESH_HEALTH) }),
        )),
        gain_hero_armor(json_as(json!({ "amount": param(ctx, "armor") }))),
    ]
}

/// R8566016: what Midas's Touch does to each card its controller summons or plays later; `made`: its play already
/// made it Radiant (R9067000).
fn midas_touch(instance_id: &str, unit: bool, made: bool, brittle: Option<i32>) -> Vec<Effect> {
    let mut effects = Vec::new();
    if !made {
        effects.push(set_radiant(json_as(json!({ "instanceId": instance_id }))));
    }
    if unit {
        effects.push(grant_keyword(json_as(json!({
            "target": { "of": "instance", "instanceId": instance_id },
            "keyword": { "kind": "Fragile" }
        }))));
        effects.extend(brittle.map(|n| make_brittle(instance_id, n)));
    }
    effects
}

/// R9067000: this action both played the card and told of its Radiance, so a second cue would only repeat it. Not
/// asked of its face alone: a Trap an effect puts down must be cued whichever it had (R177). A set one's play is
/// told of by its former id (R227).
fn made_radiant_as_played(ctx: &EffectContext<'_>, instance_id: &str) -> bool {
    let former = ctx.events.iter().find_map(|event| match event {
        GameEvent::CardPlayed { instance_id: id, former_id, .. } if id == instance_id => Some(former_id.as_deref()),
        _ => None,
    });
    let Some(former) = former else {
        return false;
    };
    find_instance(&*ctx.state, instance_id).is_some_and(|card| card.radiant)
        && ctx.events.iter().any(|event| match event {
            GameEvent::RadiantSet { instance_id: id, .. } => id == instance_id || Some(id.as_str()) == former,
            _ => false,
        })
}

/// R9067000: each later play Radiant as it is played, added once however often the deal is taken.
fn add_radiant_plays(ctx: &EffectContext<'_>) -> Option<Effect> {
    (!jackioh_engine::play_choices::radiant_plays(&*ctx.state, ctx.controller)).then(|| {
        add_player_modifier(json_as(json!({
            "mod": { "expiry": { "until": "never" }, "kind": "radiantPlays" },
        })))
    })
}

/// R9131012: Midas's Brittle, set as every "Brittle N" given is (R385).
fn make_brittle(instance_id: &str, n: i32) -> Effect {
    give_brittle(json_as(json!({ "instanceId": instance_id, "n": n })))
}

/// R9994005: Fragile on a Unit, for a permanent of another type has no Health, and `brittle` on every permanent.
fn midas_wear(instance_id: &str, unit: bool, brittle: Option<i32>) -> Vec<Effect> {
    let mut effects = Vec::new();
    if unit {
        effects.push(grant_keyword(json_as(json!({
            "target": { "of": "instance", "instanceId": instance_id },
            "keyword": { "kind": "Fragile" }
        }))));
    }
    effects.extend(brittle.map(|n| make_brittle(instance_id, n)));
    effects
}

/// R9994005: their first plays each turn are Radiant, and their permanents, now and later, wear thin.
fn midas_first_plays(ctx: &EffectContext<'_>, radiant: bool, brittle: Option<i32>) -> Vec<Effect> {
    let plays = if radiant { MIDAS_PLAYS_RADIANT } else { MIDAS_PLAYS };
    let mut effects = vec![add_player_modifier(json_as(json!({
        "mod": { "kind": "radiantFirstPlays", "plays": plays, "expiry": { "until": "never" } },
    })))];
    for card in reachable_permanents_on_field(ctx.state, ctx.controller) {
        if card.controller == ctx.controller {
            effects.extend(midas_wear(&card.id, card_type_of(&*ctx.state, card) == CardType::Unit, brittle));
        }
    }
    effects.push(watch_summons(WatchSummonsArgs {
        step: MIDAS_STEP.to_string(),
        label: match brittle {
            Some(n) => format!("Whenever a permanent enters under you, it gains Fragile and Brittle {n}"),
            None => "Whenever a Unit enters under you, it gains Fragile".to_string(),
        },
        hook: None,
        data: brittle.map(|n| IndexMap::from([(BRITTLE.to_string(), json!(n))])),
        units_only: brittle.is_none().then_some(true),
    }));
    effects
}

/// `since`: from #8566 it watches every later summon and play (R8566016), and from #9305 its Radiant face reaches the
/// Field Spells and Traps in play (R7784010) and from #9067 each later play (R9067000); `brittle`: #9131's
/// (R9131012).
fn midas(ctx: &EffectContext<'_>, radiant: bool, since: Since, brittle: Option<i32>) -> Vec<Effect> {
    let player = ctx.controller;
    let units: Vec<String> = jackioh_engine::zones::active_units_of(&*ctx.state, player)
        .into_iter()
        .map(|card| card.id.clone())
        .collect();
    let mut made: Vec<String> = units.clone();
    if radiant {
        for zone in [OffFieldZone::Hand, OffFieldZone::Library] {
            made.extend(zone_cards(ctx.state, player, zone).iter().map(|card| card.id.clone()));
        }
        if since >= Since::Issue9305 {
            let others: Vec<String> = reachable_permanents_on_field(ctx.state, player)
                .into_iter()
                .filter(|card| card.controller == player && !units.contains(&card.id))
                .map(|card| card.id.clone())
                .collect();
            made.extend(others);
        }
    }
    let mut effects: Vec<Effect> = made
        .iter()
        .map(|id| set_radiant(json_as(json!({ "instanceId": id }))))
        .collect();
    effects.extend(units.iter().map(|id| {
        grant_keyword(json_as(json!({
            "target": { "of": "instance", "instanceId": id },
            "keyword": { "kind": "Fragile" }
        })))
    }));
    if let Some(n) = brittle {
        effects.extend(units.iter().map(|id| make_brittle(id, n)));
    }
    if since >= Since::BalanceVgIi {
        let and_brittle = brittle.map(|n| format!(" and Brittle {n}")).unwrap_or_default();
        effects.push(watch_summons(WatchSummonsArgs {
            step: MIDAS_STEP.to_string(),
            label: if radiant {
                format!("Whenever you summon or play a card, it becomes Radiant; a Unit gains Fragile{and_brittle}")
            } else {
                format!("Whenever you summon or play a Unit, it becomes Radiant and gains Fragile{and_brittle}")
            },
            hook: None,
            data: brittle.map(|n| IndexMap::from([(BRITTLE.to_string(), json!(n))])),
            units_only: (!radiant).then_some(true),
        }));
    }
    if radiant && since >= Since::Issue9067 {
        effects.extend(add_radiant_plays(ctx));
    }
    effects
}

fn crowdsourced(radiant: bool, since: Since) -> Vec<Effect> {
    if since >= Since::Issue10343 {
        let helps = if radiant { HELPS_A_ROUND_RADIANT } else { HELPS_A_ROUND };
        return vec![summon(json_as(
            json!({ "defId": WARDRUM_BLOB, "memory": { OFF_ROUND: helps } }),
        ))];
    }
    let step = match (radiant, since >= Since::Issue9994) {
        (false, true) => OFF_STEP_BASE,
        (true, true) => OFF_STEP_RADIANT,
        (false, false) => OFF_STEP_BASE_BEFORE_9994,
        (true, false) => OFF_STEP_RADIANT_BEFORE_9994,
    };
    vec![summon(json_as(
        json!({ "defId": WARDRUM_BLOB, "memory": { OFF_STEP: step } }),
    ))]
}

/// S #147.2 Wardrum Blob's start-of-turn act: its helpful cast, or the harmful one, its perfect pool's last card, the
/// least helpful. Holding a round (R10343015) it hurts, then helps that many times, and so on; holding an off step
/// (R7784009) it hurts with a chance of the step times its acts so far.
pub fn blob_acts(ctx: &mut EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    let helpful = helpful_cast(HelpfulCastArgs {
        radiant: Some(radiant),
    });
    let count = |key: &str| {
        recalled(ctx, key)
            .and_then(|value| value.as_i64())
            .and_then(|value| i32::try_from(value).ok())
    };
    let acts = count(OFF_ACTS).unwrap_or(0);
    let acted = remember(json_as(json!({ "key": OFF_ACTS, "value": acts + 1 })));
    if let Some(helps) = count(OFF_ROUND) {
        let harmful = acts % (helps + 1) == 0;
        return vec![acted, if harmful { harmful_cast(radiant) } else { helpful }];
    }
    let Some(step) = count(OFF_STEP) else {
        return vec![helpful];
    };
    let chance = (step * acts).clamp(0, PERCENT);
    let harmful = chance > 0 && ctx.sink.rng.chance(f64::from(chance) / f64::from(PERCENT));
    let act = if harmful { harmful_cast(radiant) } else { helpful };
    vec![acted, act]
}

/// R7784009: `helpful_cast`'s ranking read from its other end.
fn harmful_cast(radiant: bool) -> Effect {
    cast_new(CastNewArgs {
        def: CastNewDef::Read(std::sync::Arc::new(move |ctx| {
            let self_def_id = ctx
                .live_self()
                .map(|card| card.def_id.clone())
                .or_else(|| ctx.def_id.clone());
            let options = subsystems::RankPerfectHandOptions {
                radiant: Some(radiant),
                self_def_id,
            };
            subsystems::perfect_pick(ctx.sink.state, ctx.controller, options, true).map(|def_id| CastDef {
                def_id,
                radiant: Some(radiant),
            })
        })),
        radiant: Some(radiant),
        how: CastHow::default(),
    })
}

/// Since #8566 its controller's crystals stop growing (R8566015); since #9994 the mana comes at once (R9994005).
fn payday_loan(ctx: &EffectContext<'_>, since: Since) -> Vec<Effect> {
    let mana = param(ctx, "mana");
    let mut effects = vec![set_max_mana(json_as(json!({ "amount": mana })))];
    if since >= Since::Issue9994 {
        effects.push(gain_mana(json_as(json!({ "amount": mana }))));
    }
    effects.push(lose_max_mana_each_turn(LoseMaxManaArgs {
        amount: PAYDAY_UPKEEP,
        player: None,
        no_growth: (since >= Since::BalanceVgIi).then_some(true),
    }));
    effects
}

/// Which patch's text a face runs: #8389's declared modes, #8566's deals (R8566015, R8566016), #9131's (R9131012),
/// #9305's Midas's Touch (R7784010), #9067's (R9067000), #9994's deals (R9994005), #10343's (R10343015).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Since {
    Start,
    BalanceVgI,
    BalanceVgIi,
    BalanceVgIv,
    Issue9305,
    Issue9067,
    Issue9994,
    Issue10343,
}

fn deal_effects(ctx: &mut EffectContext<'_>, deal: i32, radiant: bool, since: Since) -> Vec<Effect> {
    let brittle = (Since::BalanceVgIv..Since::Issue10343).contains(&since).then(|| param(&*ctx, BRITTLE));
    match deal {
        METAL_FLESH => metal_flesh(ctx),
        MIDAS if since >= Since::Issue9994 => midas_first_plays(ctx, radiant, brittle),
        MIDAS => midas(ctx, radiant, since, brittle),
        CROWDSOURCED => crowdsourced(radiant, since),
        _ => payday_loan(ctx, since),
    }
}

/// R8856000: the deal chance made.
fn deal_chance(deal: i32) -> Effect {
    let deals = DEAL_NAMES.map(|name| (name.to_string(), name.to_string(), 1.0));
    report_chance(ChanceRoll::new(DEAL_NAMES[deal as usize], 0, deals.to_vec()))
}

fn take_a_deal(ctx: &mut EffectContext<'_>, radiant: bool, since: Since) -> Vec<Effect> {
    let chosen = chosen_options(ctx)
        .into_iter()
        .next()
        .and_then(|name| DEAL_NAMES.iter().position(|deal| *deal == name));
    let (deal, random) = match chosen {
        Some(at) => (at as i32, false),
        None => (ctx.sink.rng.int(DEALS), true),
    };
    let mut effects = vec![option_taken_cue(DEAL_NAMES[deal as usize], random)];
    if random {
        effects.push(deal_chance(deal));
    }
    effects.extend(deal_effects(ctx, deal, radiant, since));
    effects
}

fn face(radiant: bool, since: Since) -> Script {
    let choose = since >= Since::BalanceVgI;
    let discards = since < Since::BalanceVgIv;
    Script {
        static_flags: Some(StaticFlags {
            cast_on_discard: discards.then_some(true),
            discard_cast_rolls_modes: (discards && choose).then_some(true),
            // R9131020: the AI reads the deals taken off the card.
            counts_plays: (!discards).then_some(true),
            ..StaticFlags::default()
        }),
        hand_triggers: if discards { vec![discard_this_trigger()] } else { Vec::new() },
        modes: if choose {
            vec![ModeDecl {
                kind: PromptKind::Mode,
                options: DEAL_NAMES.iter().map(|deal| deal.to_string()).collect(),
            }]
        } else {
            Vec::new()
        },
        cry: Some(hook(move |ctx| {
            if choose {
                return take_a_deal(ctx, radiant, since);
            }
            let deal = ctx.sink.rng.int(DEALS);
            let mut effects = vec![deal_chance(deal)];
            effects.extend(deal_effects(ctx, deal, radiant, since));
            effects
        })),
        resume: IndexMap::from([(
            MIDAS_STEP,
            hook(move |ctx| {
                let Some(id) = ctx.data.get("instanceId").and_then(Value::as_str).map(str::to_string) else {
                    return Vec::new();
                };
                let unit = find_instance(&*ctx.state, &id)
                    .is_some_and(|card| card_type_of(&*ctx.state, card) == CardType::Unit);
                let standing = jackioh_engine::zones::active_units_of(&*ctx.state, ctx.controller)
                    .iter()
                    .any(|card| card.id == id);
                if unit && !standing {
                    return Vec::new();
                }
                let brittle = ctx.data.get(BRITTLE).and_then(Value::as_i64).and_then(|n| i32::try_from(n).ok());
                if since < Since::Issue9994 {
                    let made = since >= Since::Issue9067 && made_radiant_as_played(ctx, &id);
                    return midas_touch(&id, unit, made, brittle);
                }
                let lies = find_instance(&*ctx.state, &id).is_some_and(|card| card.zone.z() == ZoneName::Field);
                if lies && (brittle.is_some() || since >= Since::Issue10343) {
                    midas_wear(&id, unit, brittle)
                } else {
                    Vec::new()
                }
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, Since::Issue10343),
        radiant: face(true, Since::Issue10343),
    }
}

/// Before #10343, kept for replays.
pub fn script_before_10343() -> CardScripts {
    CardScripts {
        base: face(false, Since::Issue9994),
        radiant: face(true, Since::Issue9994),
    }
}

pub fn script_before_9994() -> CardScripts {
    CardScripts {
        base: face(false, Since::Issue9067),
        radiant: face(true, Since::Issue9067),
    }
}

/// Before #9067, kept for replays.
pub fn script_before_9067() -> CardScripts {
    CardScripts {
        base: face(false, Since::Issue9305),
        radiant: face(true, Since::Issue9305),
    }
}

/// Before #9305, kept for replays.
pub fn script_before_9305() -> CardScripts {
    CardScripts {
        base: face(false, Since::BalanceVgIv),
        radiant: face(true, Since::BalanceVgIv),
    }
}

pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: face(false, Since::BalanceVgIi),
        radiant: face(true, Since::BalanceVgIi),
    }
}

pub fn script_before_balance_vg_i() -> CardScripts {
    CardScripts {
        base: face(false, Since::Start),
        radiant: face(true, Since::Start),
    }
}

/// Before #8566, kept for replays.
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: face(false, Since::BalanceVgI),
        radiant: face(true, Since::BalanceVgI),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const WALL: &str = "stand-in (1) 0/30";
    const SPELL: &str = "stand-in (1) Spell";

    fn devil(radiant: bool, deal: i32) -> Scenario {
        let mut s = scenario(json!({
            "seed": "devil",
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, SPELL],
                "field": [WALL],
                "library": filler(4),
                "mana": 5,
            },
            "p2": { "library": filler(4) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s.play(ID, json!({ "modes": [DEAL_NAMES[deal as usize]] }));
        s
    }

    fn deals_taken(events: &[GameEvent]) -> Vec<(String, bool)> {
        events
            .iter()
            .filter_map(|event| match event {
                GameEvent::OptionTaken { option, random, def_id, .. } if def_id == ID => {
                    Some((option.clone(), *random == Some(true)))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn r8389003_a_play_takes_the_declared_deal_and_names_it() {
        for (deal, name) in DEAL_NAMES.iter().enumerate() {
            let s = devil(false, deal as i32);
            assert_eq!(deals_taken(s.last_events()), vec![(name.to_string(), false)], "{name}");
        }
    }

    #[test]
    fn r8389003_a_play_must_declare_a_deal() {
        let mut s = scenario(json!({
            "seed": "devil-undeclared",
            "p1": { "hand": [ID, SPELL], "library": filler(4), "mana": 5 },
            "p2": { "library": filler(4) },
        }));
        s.expect_refused(|s| s.play(ID, json!({})));
    }

    /// R767000: the discard cast of before #9131.
    #[test]
    fn r8389003_r7784010_r767000_the_kept_scripts_discard_cast_rolls_a_deal_and_names_it() {
        crate::under_kept(ID, script_before_9131(), discard_cast_rolls);
    }

    fn discard_cast_rolls() {
        for i in 0..6 {
            let mut s = scenario(json!({
                "seed": format!("devil-discard-roll-{i}"),
                "p1": { "hand": [ID, SPELL], "field": [WALL], "library": filler(4) },
                "p2": { "library": filler(4) },
            }));
            s.state_mut().players[P1].auto_end_turn = Some(false);
            s.end_turn();
            let taken = deals_taken(s.events());
            assert_eq!(taken.len(), 1, "one deal: {taken:?}");
            assert!(DEAL_NAMES.contains(&taken[0].0.as_str()), "{taken:?}");
            assert!(taken[0].1, "a roll took it");
        }
    }

    fn discarded_at_end_of_turn(seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [ID, SPELL], "library": filler(4) },
            "p2": { "library": filler(4) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s.end_turn();
        s
    }

    #[test]
    fn r9131012_it_is_neither_cast_on_discard_nor_discarded_at_its_end_of_turn() {
        for face in [script().base, script().radiant] {
            assert_eq!(face.flags().cast_on_discard, None);
            assert!(face.hand_triggers.is_empty());
        }
        let s = discarded_at_end_of_turn("devil-stays");
        assert!(s.hand(P1).iter().any(|card| card.def_id == ID), "still in hand");
        assert!(deals_taken(s.events()).is_empty());
    }

    #[test]
    fn r5865010_r767000_the_kept_script_discards_itself_at_its_end_of_turn_and_is_cast() {
        crate::under_kept(ID, script_before_9131(), discards_itself);
    }

    fn discards_itself() {
        assert_eq!(script_before_9131().base.flags().cast_on_discard, Some(true));
        let seed = seed_where("devil-discard", |seed| {
            deals_taken(discarded_at_end_of_turn(seed).events()) == vec![(DEAL_NAMES[METAL_FLESH as usize].to_string(), true)]
        });
        let s = discarded_at_end_of_turn(&seed);
        assert!(
            s.hand(P1).iter().all(|card| card.def_id != ID),
            "discarded at its end of turn (R7767004)"
        );
        assert!(s.pile(P1, "graveyard").iter().any(|card| card.def_id == ID));
        assert!(
            s.events()
                .iter()
                .map(js)
                .any(|event| event["type"] == json!("cardPlayed") && event["defId"] == json!(ID)),
            "and cast as it is discarded"
        );
    }

    #[test]
    fn r9994005_metal_flesh_sets_its_heros_health_to_10_or_20_with_armor() {
        for (radiant, health, armor) in [(false, 10, 20), (true, 20, 40)] {
            let s = devil(radiant, METAL_FLESH);
            assert_eq!(s.state().players[P1].hero.health, health);
            assert_eq!(jackioh_engine::damage::hero_armor_of(s.state(), P1), armor);
        }
    }

    /// p1 plays the deal, then every other card of `hand`; which of them are Radiant.
    fn played_after_midas(radiant: bool, hand: &[&str]) -> (Scenario, Vec<bool>) {
        let mut cards = vec![json!({ "def": ID, "radiant": radiant })];
        cards.extend(hand.iter().map(|def| json!(def)));
        let mut s = scenario(json!({
            "seed": "devil-first-plays",
            "p1": { "hand": cards, "library": filler(6), "mana": 10 },
            "p2": { "library": filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let ids: Vec<String> = s.hand(P1).iter().skip(1).map(|card| card.id.clone()).collect();
        s.play(ID, json!({ "modes": [DEAL_NAMES[MIDAS as usize]] }));
        let made = ids
            .iter()
            .zip(1..)
            .map(|(id, zone)| {
                s.play(id, json!({ "zone": zone }));
                s.card(id.as_str()).radiant
            })
            .collect();
        (s, made)
    }

    #[test]
    fn r9994005_midas_makes_the_first_plays_of_each_turn_radiant_its_own_counting() {
        for (radiant, this_turn) in [(false, [false, false]), (true, [true, false])] {
            let (mut s, made) = played_after_midas(radiant, &[VANILLA, VANILLA]);
            assert_eq!(made, this_turn, "radiant {radiant}: the deal was the turn's first play");
            s.end_turn();
            s.end_turn();
            s.state_mut().players[P1].mana.current = 10;
            let drawn = s.hand(P1)[0].id.clone();
            assert!(!s.card(drawn.as_str()).radiant, "Radiant only as it is played");
            s.play(&drawn, json!({}));
            assert!(s.card(drawn.as_str()).radiant, "radiant {radiant}: the next turn's first");
        }
    }

    #[test]
    fn r9994005_a_first_play_already_radiant_is_not_cued_again() {
        for radiant in [false, true] {
            let mut s = midas_taken(true);
            let id = handed(&mut s, VANILLA, radiant);
            s.play(id.as_str(), json!({ "zone": 2 }));
            assert!(s.card(id.as_str()).radiant);
            assert_eq!(radiant_cues(&s).len(), usize::from(!radiant), "radiant {radiant}");
        }
    }

    #[test]
    fn r9994005_r10343015_midas_makes_every_unit_of_theirs_fragile_now_and_later_and_wears_nothing_out() {
        for radiant in [false, true] {
            midas_over_a_backrow(radiant, None);
            crate::under_kept_as(ID, script_before_10343(), brittle_2, || midas_over_a_backrow(radiant, Some(2)));
        }
    }

    /// The Brittle Midas's Touch gave before #10343.
    fn brittle_2(def: &mut CardDef) {
        let declared: Vec<Param> = json_as(json!([
            { "key": BRITTLE, "base": 2, "radiant": 2, "better": "up", "step": 1, "min": 1 }
        ]));
        def.params.get_or_insert_with(Vec::new).extend(declared);
    }

    /// Fragile on every Unit, `brittle` on every permanent, theirs alone, at once and as each enters.
    fn midas_over_a_backrow(radiant: bool, brittle: Option<i32>) {
        let mut s = devil_over_a_backrow(radiant, false);
        for lane in [1, 2] {
            let card = backrow_card(&s, P1, lane);
            assert!(!card.radiant, "it makes nothing Radiant where it lies");
            assert_eq!(brittle_of(&card), brittle, "{}", card.def_id);
            assert!(!fragile(&s, &card), "no Health to be Fragile: {}", card.def_id);
            assert_eq!(brittle_of(&backrow_card(&s, P2, lane)), None, "not the opponent's");
        }
        assert_ne!(backrow_card(&s, P1, 2).face_up, Some(true), "the Trap stays face-down");
        let wall = s.unit_at(P1, 1);
        assert!(!wall.radiant && fragile(&s, &wall));
        assert_eq!(brittle_of(&wall), brittle);
        let spare = s.hand(P1)[0].id.clone();
        s.play(&spare, json!({}));
        assert!(s.card(spare.as_str()).brittle.is_none(), "a Spell is no permanent");
        let (s, _) = played_after_midas(false, &[VANILLA, FIELD_SPELL]);
        let unit = s.unit_at(P1, 1);
        assert!(fragile(&s, &unit), "a Unit played later");
        assert_eq!(brittle_of(&unit), brittle);
        let spell = backrow_card(&s, P1, 2);
        assert!(!fragile(&s, &spell), "a Field Spell played later");
        assert_eq!(brittle_of(&spell), brittle);
    }

    #[test]
    fn r9994005_payday_loan_gives_its_mana_at_once() {
        for (radiant, mana) in [(false, 8), (true, 10)] {
            let s = devil(radiant, 3);
            assert_eq!(s.state().players[P1].mana.current, 5 - 1 + mana, "radiant {radiant}");
            crate::under_kept(ID, script_before_9994(), || {
                assert_eq!(devil(radiant, 3).state().players[P1].mana.current, 5 - 1, "R767000");
            });
        }
    }

    /// 100%, 75%, 50%, 25%, then never.
    #[test]
    fn r9994005_a_base_blob_never_helps_from_its_fifth_act_and_a_radiant_one_slips_by_15() {
        assert_eq!((OFF_STEP_BASE, OFF_STEP_RADIANT), (25, 15));
        assert_eq!((0..5).map(|act| PERCENT - OFF_STEP_BASE * act).collect::<Vec<_>>(), [100, 75, 50, 25, 0]);
        let kept = [
            (script_before_9994 as fn() -> CardScripts, [20, 10]),
            (script_before_10343, [OFF_STEP_BASE, OFF_STEP_RADIANT]),
        ];
        for (before, steps) in kept {
            crate::under_kept(ID, before(), || {
                for (radiant, step) in [false, true].into_iter().zip(steps) {
                    let s = devil(radiant, CROWDSOURCED);
                    assert_eq!(s.card(WARDRUM_BLOB).memory.get(OFF_STEP), Some(&json!(step)), "R767000");
                }
            });
        }
    }

    #[test]
    fn r7784010_metal_flesh_sets_its_heros_health_to_1_with_armor() {
        crate::under_kept_as(ID, script_before_9994(), crate::undeclared(&["health"]), || {
            let s = devil(false, METAL_FLESH);
            assert_eq!(s.state().players[P1].hero.health, METAL_FLESH_HEALTH);
            assert_eq!(jackioh_engine::damage::hero_armor_of(s.state(), P1), 20);
        });
    }

    #[test]
    fn r7784010_radiant_metal_flesh_sets_its_heros_health_to_1_with_armor_40() {
        crate::under_kept_as(ID, script_before_9994(), crate::undeclared(&["health"]), || {
            let s = devil(true, METAL_FLESH);
            assert_eq!(s.state().players[P1].hero.health, METAL_FLESH_HEALTH);
            assert_eq!(jackioh_engine::damage::hero_armor_of(s.state(), P1), 40);
        });
    }

    #[test]
    fn r7784010_midas_makes_its_units_radiant_and_fragile() {
        crate::under_kept(ID, script_before_9994(), || {
            let s = devil(false, MIDAS);
            let wall = s.unit_at(P1, 1);
            assert!(wall.radiant);
            assert!(jackioh_engine::layers::unit_has(
                s.state(),
                &wall,
                KeywordKind::Fragile
            ));
            assert!(
                s.hand(P1).iter().all(|card| !card.radiant),
                "the base face: its Units alone"
            );
        });
    }

    fn brittle_of(card: &CardInstance) -> Option<i32> {
        jackioh_engine::brittle_count::active_brittle_count(card)
    }

    #[test]
    fn r9131012_midas_gives_its_units_brittle_2_those_played_later_too_and_no_other_card() {
        crate::under_kept(ID, script_before_9994(), || {
            for radiant in [false, true] {
                let mut s = scenario(json!({
                    "seed": "devil-midas-brittle",
                    "p1": {
                        "hand": [{ "def": ID, "radiant": radiant }, VANILLA, SPELL],
                        "field": [WALL],
                        "library": filler(4),
                        "mana": 10,
                    },
                    "p2": { "field": [WALL], "library": filler(4) },
                }));
                s.state_mut().players[P1].auto_end_turn = Some(false);
                s.play(ID, json!({ "modes": [DEAL_NAMES[MIDAS as usize]] }));
                s.play(VANILLA, json!({ "zone": 2 }));
                for lane in [1, 2] {
                    assert_eq!(brittle_of(&s.unit_at(P1, lane)), Some(2), "radiant {radiant}, lane {lane}");
                }
                assert_eq!(brittle_of(&s.unit_at(P2, 1)), None, "not an enemy's");
                assert!(s.hand(P1).iter().all(|card| card.brittle.is_none()), "radiant {radiant}: no Spell");
            }
        });
    }

    #[test]
    fn r767000_the_kept_scripts_midas_gives_no_brittle() {
        crate::under_kept(ID, script_before_9131(), || {
            let s = devil(false, MIDAS);
            assert!(s.unit_at(P1, 1).radiant);
            assert_eq!(brittle_of(&s.unit_at(P1, 1)), None);
        });
    }

    #[test]
    fn r7784010_radiant_midas_makes_every_card_radiant() {
        crate::under_kept(ID, script_before_9994(), || {
            let s = devil(true, MIDAS);
            let side = &s.state().players[P1];
            for card in nonempty(side.hand.iter().chain(side.library.iter()).collect(), "cards") {
                assert!(card.radiant, "{}", card.def_id);
            }
            assert!(s.unit_at(P1, 1).radiant);
        });
    }

    /// core-006, a Field Spell, and core-041, a Trap.
    const FIELD_SPELL: &str = "core-006";
    const TRAP: &str = "core-041";
    const OTHER_TRAP: &str = "stand-in (1) Trap";

    /// Midas's Touch with a face-up Field Spell and a set Trap on each side's backrow.
    fn devil_over_a_backrow(radiant: bool, trap_radiant: bool) -> Scenario {
        let backrow = |trap: Value| json!([{ "def": FIELD_SPELL, "faceUp": true, "lane": 1 }, trap]);
        let mut s = scenario(json!({
            "seed": "devil-backrow",
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, SPELL],
                "field": [WALL],
                "backrow": backrow(json!({ "def": TRAP, "faceUp": false, "lane": 2, "radiant": trap_radiant })),
                "library": filler(4),
                "mana": 5,
            },
            "p2": {
                "backrow": backrow(json!({ "def": OTHER_TRAP, "faceUp": false, "lane": 2 })),
                "library": filler(4),
            },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s.play(ID, json!({ "modes": [DEAL_NAMES[MIDAS as usize]] }));
        s
    }

    fn backrow_card(s: &Scenario, player: PlayerId, lane: i32) -> CardInstance {
        s.backrow(player, lane).expect("a backrow card")
    }

    fn fragile(s: &Scenario, card: &CardInstance) -> bool {
        card.granted_keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Fragile)
            || jackioh_engine::layers::unit_has(s.state(), card, KeywordKind::Fragile)
    }

    #[test]
    fn r7784010_radiant_midas_reaches_field_spells_and_set_traps_without_fragile() {
        crate::under_kept(ID, script_before_9994(), || {
            let s = devil_over_a_backrow(true, false);
            for lane in [1, 2] {
                let card = backrow_card(&s, P1, lane);
                assert!(card.radiant, "{}", card.def_id);
                assert!(!fragile(&s, &card), "only Units gain Fragile: {}", card.def_id);
                assert_eq!(brittle_of(&card), None, "nor Brittle (R9131012): {}", card.def_id);
                assert!(!backrow_card(&s, P2, lane).radiant, "the opponent's stays");
            }
            assert_ne!(backrow_card(&s, P1, 2).face_up, Some(true), "the Trap stays face-down");
            assert!(fragile(&s, &s.unit_at(P1, 1)), "the Unit still gains it");
            assert_eq!(brittle_of(&s.unit_at(P1, 1)), Some(2));
        });
    }

    #[test]
    fn r7784010_base_midas_leaves_the_backrow_alone() {
        crate::under_kept(ID, script_before_9994(), || {
            let s = devil_over_a_backrow(false, false);
            for lane in [1, 2] {
                assert!(!backrow_card(&s, P1, lane).radiant);
            }
        });
    }

    #[test]
    fn r7784010_r177_midas_does_not_tell_the_opponent_about_a_set_trap() {
        crate::under_kept(ID, script_before_9994(), || {
            // The view carries the redacted events of the play too.
            let told = |trap_radiant: bool| js(&devil_over_a_backrow(true, trap_radiant).view(P2)).to_string();
            let view = told(false);
            assert!(view.contains("radiantSet"), "PREMISE: the view carries the Make Radiants: {view}");
            assert!(!view.contains(TRAP), "{view}");
            assert_eq!(told(true), view, "nor whether it was Radiant before");
        });
    }

    /// R4665000: S #9 Ticketed stacked on its own Unit lies on the unit zone, a Field Spell in play.
    #[test]
    fn r7784010_r4665000_radiant_midas_reaches_a_field_spell_lying_on_a_unit_zone() {
        crate::under_kept(ID, script_before_9994(), || {
            const TICKETED: &str = "stinkyscape-009";
            let mut s = scenario(json!({
                "seed": "devil-lying",
                "p1": {
                    "hand": [{ "def": ID, "radiant": true }, TICKETED, SPELL],
                    "field": [WALL, VANILLA],
                    "library": filler(4),
                    "mana": 10,
                },
                "p2": { "library": filler(4) },
            }));
            s.state_mut().players[P1].auto_end_turn = Some(false);
            let covered = s.unit_at(P1, 2).id;
            s.play(TICKETED, json!({ "targets": pick::id(&covered) }));
            let lying = s.card(TICKETED).clone();
            assert!(
                jackioh_engine::zones::lies_on_unit_zone(s.state(), &lying),
                "PREMISE: it lies there"
            );
            s.play(ID, json!({ "modes": [DEAL_NAMES[MIDAS as usize]] }));
            let lying = s.card(lying.id.as_str()).clone();
            assert!(lying.radiant);
            assert!(!fragile(&s, &lying));
            assert_eq!(brittle_of(&lying), None);
        });
    }

    /// Radiant under `kept`, a Field Spell and a set Trap beside the Wall. `declares`: it takes a declared
    /// deal (R8389003); before that it rolled one.
    fn kept_midas(seed: &str, declares: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": ID, "radiant": true }, SPELL],
                "field": [WALL],
                "backrow": [{ "def": FIELD_SPELL, "faceUp": true }, { "def": TRAP, "faceUp": false }],
                "library": filler(4),
                "mana": 5,
            },
            "p2": { "library": filler(4) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        let named = if declares {
            json!({ "modes": [DEAL_NAMES[MIDAS as usize]] })
        } else {
            json!({})
        };
        s.play(ID, named);
        s
    }

    #[test]
    fn r7784010_the_kept_scripts_leave_the_backrow_alone() {
        for (before, declares) in [
            (script_before_balance_vg_i as fn() -> CardScripts, false),
            (script_before_balance_vg_ii, true),
            (script_before_9131, true),
            (script_before_9305, true),
        ] {
            crate::under_kept(ID, before(), || {
                // Midas's Touch alone turns the Wall Radiant.
                let seed = seed_where("devil-backrow-kept", |seed| kept_midas(seed, declares).unit_at(P1, 1).radiant);
                let s = kept_midas(&seed, declares);
                for lane in [1, 2] {
                    assert!(!backrow_card(&s, P1, lane).radiant);
                }
            });
        }
    }

    #[test]
    fn r7784009_r10343015_crowdsourced_help_summons_an_off_wardrum_blob_which_holds_its_round() {
        for (radiant, helps) in [(false, 1), (true, 2)] {
            let s = devil(radiant, CROWDSOURCED);
            let backrow = &s.state().players[P1].backrow;
            let blob = must(backrow.iter().flatten().find(|card| card.def_id == WARDRUM_BLOB), "the Wardrum Blob");
            assert_eq!(blob.memory.get(OFF_ROUND), Some(&json!(helps)), "radiant {radiant}");
            assert!(blob.memory.get(OFF_STEP).is_none(), "no chance to roll");
        }
    }

    /// R10343015: what the act does is set by its number alone, one that hurts, then `helps` that help.
    #[test]
    fn r10343015_the_blob_hurts_then_helps_and_then_hurts_again() {
        let act = |memory: Value| {
            let casts = blob_casts_with(memory);
            assert!(casts.len() <= 1, "one act a turn: {casts:?}");
            casts
        };
        let helped = act(json!({}));
        assert_eq!(helped.len(), 1, "with nothing off, its helpful cast");
        for (helps, harmful) in [(1, vec![0, 2, 4]), (2, vec![0, 3, 6])] {
            for acts in 0..=6 {
                let casts = act(json!({ OFF_ROUND: helps, OFF_ACTS: acts }));
                assert_eq!(casts != helped, harmful.contains(&acts), "{helps} a round, act {acts}: {casts:?}");
            }
        }
    }

    fn blob_casts_for(acts: i32) -> Vec<String> {
        blob_casts_with(json!({ OFF_STEP: PERCENT, OFF_ACTS: acts }))
    }

    /// What a Wardrum Blob holding `memory` casts as p1's next turn starts.
    fn blob_casts_with(memory: Value) -> Vec<String> {
        let mut s = scenario(json!({
            "seed": "devil-blob",
            "p1": { "backrow": [{ "def": WARDRUM_BLOB, "faceUp": true }], "library": filler(6) },
            "p2": { "library": filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s.card_mut(WARDRUM_BLOB).memory.extend(json_as::<IndexMap<String, Value>>(memory));
        s.end_turn();
        s.end_turn();
        s.last_events()
            .iter()
            .map(js)
            .filter(|event| event["type"] == json!("cardPlayed") && event["player"] == json!("p1"))
            .filter_map(|event| event["defId"].as_str().map(str::to_string))
            .collect()
    }

    #[test]
    fn r7784009_its_first_act_helps_and_a_sure_harmful_one_never_makes_the_helpful_cast() {
        let helped = blob_casts_for(0);
        assert_eq!(
            helped.len(),
            1,
            "the first act is its helpful cast, for its controller"
        );
        let harmed = blob_casts_for(1);
        assert!(harmed.len() <= 1, "at most the one least helpful cast");
        assert!(
            !harmed.contains(&helped[0]),
            "a sure harmful act never casts the helpful card"
        );
    }

    #[test]
    fn r7767006_payday_loan_sets_max_mana_then_loses_one_each_end_of_turn() {
        let mut s = devil(false, 3);
        assert_eq!(s.state().players[P1].mana.max, 8);
        s.end_turn();
        assert_eq!(s.state().players[P1].mana.max, 7);
        let s = devil(true, 3);
        assert_eq!(s.state().players[P1].mana.max, 10);
    }

    fn room_to_grow(s: &mut Scenario) {
        let side = &mut s.state_mut().players[P1];
        let before = jackioh_engine::mana::mana_crystal_count(side).min(jackioh_engine::mana::mana_cap_of(side));
        side.turns_started = ROOM_TO_GROW;
        let after = jackioh_engine::mana::mana_crystal_count(side).min(jackioh_engine::mana::mana_cap_of(side));
        side.mana.perm_mod += before - after;
        assert!(after < jackioh_engine::mana::mana_cap_of(side), "a crystal can grow");
    }

    const ROOM_TO_GROW: i32 = 3;

    fn to_my_next_turn(s: &mut Scenario) {
        s.state_mut().players[P2].auto_end_turn = Some(false);
        s.end_turn();
        s.end_turn();
        assert_eq!(s.state().active, P1);
    }

    #[test]
    fn r8566015_payday_loan_stops_the_crystals_so_max_mana_walks_down_a_step_a_turn() {
        let mut s = devil(false, 3);
        room_to_grow(&mut s);
        assert_eq!(s.state().players[P1].mana.max, 8);
        to_my_next_turn(&mut s);
        assert_eq!(s.state().players[P1].mana.max, 7, "the upkeep, and no crystal at the turn's start");
        to_my_next_turn(&mut s);
        assert_eq!(s.state().players[P1].mana.max, 6);
    }

    #[test]
    fn r8566016_midas_touch_makes_each_unit_summoned_or_played_later_radiant_and_fragile() {
        crate::under_kept(ID, script_before_9994(), || {
            let mut s = scenario(json!({
                "seed": "devil-midas-lasts",
                "p1": { "hand": [ID, VANILLA, SPELL], "field": [WALL], "library": filler(4), "mana": 10 },
                "p2": { "library": filler(4) },
            }));
            s.state_mut().players[P1].auto_end_turn = Some(false);
            s.play(ID, json!({ "modes": [DEAL_NAMES[MIDAS as usize]] }));
            s.play(VANILLA, json!({ "zone": 2 }));
            let played = s.unit_at(P1, 2);
            assert!(played.radiant, "a Unit played later is Radiant");
            assert!(jackioh_engine::layers::unit_has(s.state(), &played, KeywordKind::Fragile));
            assert!(
                s.hand(P1).iter().all(|card| !card.radiant),
                "the base face reaches no card in hand"
            );
        });
    }

    #[test]
    fn r8566016_a_unit_destroyed_in_its_own_play_keeps_no_fragile_in_the_graveyard() {
        let mut s = scenario(json!({
            "seed": "devil-midas-dies",
            "p1": { "hand": [ID, VANILLA], "field": [WALL], "library": filler(4), "mana": 10 },
            "p2": {
                "backrow": [{ "def": "traininggrounds-014", "faceUp": false }],
                "library": filler(4),
            },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s.play(ID, json!({ "modes": [DEAL_NAMES[MIDAS as usize]] }));
        s.play(VANILLA, json!({ "zone": 2 }));
        let dead = s.state().players[P1]
            .graveyard
            .iter()
            .find(|card| card.def_id == VANILLA)
            .cloned()
            .expect("PREMISE: Explosive Runes destroys the Vanilla");
        assert!(dead.granted_keywords.is_empty(), "{:?}", dead.granted_keywords);
    }

    #[test]
    fn r8566016_the_script_kept_from_before_balance_vg_ii_touches_only_the_units_of_the_moment() {
        crate::under_kept(ID, script_before_balance_vg_ii(), || {
            let mut s = scenario(json!({
                "seed": "devil-midas-kept",
                "p1": { "hand": [ID, VANILLA, SPELL], "field": [WALL], "library": filler(4), "mana": 10 },
                "p2": { "library": filler(4) },
            }));
            s.state_mut().players[P1].auto_end_turn = Some(false);
            s.play(ID, json!({ "modes": [DEAL_NAMES[MIDAS as usize]] }));
            s.play(VANILLA, json!({ "zone": 2 }));
            assert!(!s.unit_at(P1, 2).radiant);
            let mut s = devil(false, 3);
            room_to_grow(&mut s);
            to_my_next_turn(&mut s);
            assert_eq!(s.state().players[P1].mana.max, 8, "a crystal gained, one lost");
        });
    }

    /// Core #44 True Strike, 4 damage (8 Radiant), and Core #48 5pek Controller, whose Radiant face alone chooses.
    const STRIKE: &str = "core-044";
    const PEK: &str = "core-048";

    /// Midas's Touch taken by p1, on either face of the card.
    fn midas_taken(radiant: bool) -> Scenario {
        midas_taken_times(radiant, 1)
    }

    fn midas_taken_times(radiant: bool, deals: usize) -> Scenario {
        let mut s = scenario(json!({
            "seed": "devil-midas-later",
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, SPELL],
                "field": [WALL],
                "library": filler(6),
                "mana": 10,
            },
            "p2": { "hand": [STRIKE, SPELL], "field": [WALL], "library": filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s.play(ID, json!({ "modes": [DEAL_NAMES[MIDAS as usize]] }));
        for _ in 1..deals {
            let again = handed(&mut s, ID, radiant);
            s.play(again.as_str(), json!({ "modes": [DEAL_NAMES[MIDAS as usize]] }));
        }
        s
    }

    /// A card that reaches p1's hand after the deal, which it never touched; its id.
    fn handed(s: &mut Scenario, def: &str, radiant: bool) -> String {
        let mut card = jackioh_engine::state::new_instance(s.state_mut(), def, P1, Zone::Hand { player: P1 });
        card.radiant = radiant;
        let id = card.id.clone();
        s.state_mut().players[P1].hand.push(card);
        id
    }

    /// The health True Strike, given to p1 now, takes from p2's hero.
    fn strike(s: &mut Scenario) -> i32 {
        let id = handed(s, STRIKE, false);
        let before = s.state().players[P2].hero.health;
        s.play(id.as_str(), json!({ "targets": pick::hero("p2") }));
        before - s.state().players[P2].hero.health
    }

    fn radiant_cues(s: &Scenario) -> Vec<String> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::RadiantSet { instance_id, .. } => Some(instance_id.clone()),
                _ => None,
            })
            .collect()
    }

    fn radiant_plays_held(s: &Scenario, player: PlayerId) -> usize {
        let mods = &s.state().players[player].mods;
        mods.iter().filter(|modifier| matches!(modifier.kind, ModifierKind::RadiantPlays)).count()
    }

    /// Runs with `PEK`'s Cry as this effect, so a play of it stands in for any card that casts or summons.
    fn with_pek_doing(effect: fn() -> Effect, run: impl FnOnce()) {
        let face = || Script { cry: Some(hook(move |_ctx| vec![effect()])), ..Script::default() };
        let pek = CardScripts { base: face(), radiant: face() };
        crate::under_kept_all(vec![(ID, script_before_9994()), (PEK, pek)], run);
    }

    fn cast_of(def_id: &str, radiant: bool) -> Effect {
        cast_new(CastNewArgs {
            def: CastNewDef::Def(CastDef { def_id: def_id.to_string(), radiant: Some(radiant) }),
            radiant: Some(radiant),
            how: CastHow::default(),
        })
    }

    #[test]
    fn r9067000_a_spell_reaching_the_hand_later_resolves_on_its_radiant_face() {
        crate::under_kept(ID, script_before_9994(), || {
            let mut s = midas_taken(true);
            assert_eq!(strike(&mut s), 8, "on the deal's turn");
            assert_eq!(strike(&mut s), 8, "and no play spends it");
            to_my_next_turn(&mut s);
            assert_eq!(strike(&mut s), 8, "nor a turn's end");
            let badges: Vec<String> = s.view(P1).you.modifiers.iter().map(|held| held.label.clone()).collect();
            assert!(badges.contains(&"Each card you play becomes Radiant".to_string()), "{badges:?}");
        });
    }

    #[test]
    fn r9067000_r214_a_later_play_offers_its_radiant_faces_choices() {
        crate::under_kept(ID, script_before_9994(), || {
            let mut s = midas_taken(true);
            let pek = handed(&mut s, PEK, false);
            s.expect_refused(|s| s.play(pek.as_str(), json!({})));
            s.play(pek.as_str(), json!({ "modes": ["enemy"] }));
            assert_eq!(s.unit_at(P1, 1).position, Some(Position::Atk), "its own Units stay");
            assert_eq!(s.unit_at(P2, 1).position, Some(Position::Def));
        });
    }

    #[test]
    fn r9067000_a_later_unit_turns_radiant_once_and_gains_fragile() {
        crate::under_kept(ID, script_before_9994(), || {
            let mut s = midas_taken(true);
            let played = handed(&mut s, VANILLA, false);
            s.play(played.as_str(), json!({ "zone": 2 }));
            let unit = s.unit_at(P1, 2);
            assert!(unit.radiant && fragile(&s, &unit));
            assert_eq!(brittle_of(&unit), Some(2));
            assert_eq!(radiant_cues(&s), vec![played.clone()]);
            assert!(
                s.last_events().iter().any(|event| matches!(
                    event,
                    GameEvent::CardResolved { instance_id, radiant: Some(true), .. } if *instance_id == played
                )),
                "Radiant before its Cry, not after"
            );

            with_pek_doing(
                || summon(json_as(json!({ "defId": VANILLA }))),
                || {
                    let mut s = midas_taken(true);
                    let pek = handed(&mut s, PEK, true);
                    s.play(pek.as_str(), json!({}));
                    let unit = s.unit_at(P1, 2);
                    assert!(unit.radiant && fragile(&s, &unit), "a summoned Unit");
                    assert_eq!(radiant_cues(&s), vec![unit.id]);
                },
            );
        });
    }

    #[test]
    fn r9067000_r177_a_trap_set_later_is_cued_once_whichever_face_it_had() {
        crate::under_kept(ID, script_before_9994(), || {
            let set = |deals: usize, radiant: bool| {
                let mut s = midas_taken_times(true, deals);
                assert_eq!(radiant_plays_held(&s, P1), 1, "{deals} deals");
                let trap = handed(&mut s, TRAP, radiant);
                s.play(trap.as_str(), json!({ "zone": 1 }));
                let card = backrow_card(&s, P1, 1);
                assert!(card.radiant && card.face_up != Some(true));
                assert_ne!(card.id, trap, "PREMISE: a set Trap takes a fresh id (R227)");
                assert_eq!(radiant_cues(&s), vec![trap], "{deals} deals, Radiant {radiant}");
                let told = js(&s.view(P2)).to_string();
                assert!(told.contains("radiantSet") && !told.contains(TRAP), "{told}");
                told
            };
            for deals in [1, 2] {
                assert_eq!(set(deals, false), set(deals, true), "{deals} deals");
            }
        });
    }

    /// A Trap no play set is still cued on either face: its silence would tell a Radiant one (R177).
    #[test]
    fn r9067000_r177_a_trap_cast_by_an_effect_is_cued_whichever_face_it_had() {
        crate::under_kept(ID, script_before_9994(), || {
            let cast = |deals: usize, effect: fn() -> Effect| {
                let mut told = String::new();
                with_pek_doing(effect, || {
                    let mut s = midas_taken_times(true, deals);
                    let pek = handed(&mut s, PEK, true);
                    s.play(pek.as_str(), json!({}));
                    let card = backrow_card(&s, P1, 1);
                    assert!(card.radiant, "the watch reaches it");
                    assert_eq!(radiant_cues(&s), vec![card.id], "{deals} deals");
                    told = js(&s.view(P2)).to_string();
                });
                told
            };
            for deals in [1, 2] {
                assert_eq!(cast(deals, || cast_of(TRAP, false)), cast(deals, || cast_of(TRAP, true)));
            }
        });
    }

    #[test]
    fn r9067000_an_already_radiant_card_played_face_up_is_not_cued_again() {
        crate::under_kept(ID, script_before_9994(), || {
            let mut s = midas_taken(true);
            for (def, opts) in [(VANILLA, json!({ "zone": 2 })), (STRIKE, json!({ "targets": pick::hero("p2") }))] {
                let id = handed(&mut s, def, true);
                s.play(id.as_str(), opts);
                assert!(radiant_cues(&s).is_empty(), "{def}");
            }
        });
    }

    #[test]
    fn r9067000_a_spell_cast_by_an_effect_keeps_its_face() {
        with_pek_doing(
            || cast_of(STRIKE, false),
            || {
                let mut s = midas_taken(true);
                let pek = handed(&mut s, PEK, true);
                let before = s.state().players[P2].hero.health;
                s.play(pek.as_str(), json!({}));
                s.answer(pick::hero("p2"));
                assert_eq!(before - s.state().players[P2].hero.health, 4);
                assert!(radiant_cues(&s).is_empty());
            },
        );
    }

    /// Classic #23 Devil's Pact makes the card a base Book of Flame, 4 damage (8 Radiant).
    #[test]
    fn r9067000_a_replaced_play_is_still_a_play() {
        crate::under_kept(ID, script_before_9994(), || {
            let mut s = midas_taken(true);
            s.state_mut().players[P1].mods.push(json_as(json!({
                "id": "m-pact",
                "expiry": { "until": "never" },
                "kind": "replacePlays",
                "defId": "classic-016",
                "radiant": false,
            })));
            let id = handed(&mut s, VANILLA, false);
            let before = s.state().players[P2].hero.health;
            s.play(id.as_str(), json!({ "zone": 2 }));
            s.answer(pick::hero("p2"));
            assert_eq!(before - s.state().players[P2].hero.health, 8);
        });
    }

    #[test]
    fn r9067000_the_base_face_leaves_later_spells_alone() {
        crate::under_kept(ID, script_before_9994(), || {
            let mut s = midas_taken(false);
            assert_eq!(radiant_plays_held(&s, P1), 0);
            assert_eq!(strike(&mut s), 4);
            let trap = handed(&mut s, TRAP, false);
            s.play(trap.as_str(), json!({ "zone": 1 }));
            assert!(!backrow_card(&s, P1, 1).radiant);
            assert!(radiant_cues(&s).is_empty());
        });
    }

    #[test]
    fn r9067000_the_opponents_plays_keep_their_faces() {
        crate::under_kept(ID, script_before_9994(), || {
            let mut s = midas_taken(true);
            s.end_turn();
            let before = s.state().players[P1].hero.health;
            s.play(STRIKE, json!({ "targets": pick::hero("p1") }));
            assert_eq!(before - s.state().players[P1].hero.health, 4);
            assert_eq!(radiant_plays_held(&s, P2), 0);
        });
    }

    #[test]
    fn r9067000_r767000_the_kept_scripts_leave_later_spells_alone() {
        for before in [
            script_before_balance_vg_ii as fn() -> CardScripts,
            script_before_9131,
            script_before_9305,
            script_before_9067,
        ] {
            crate::under_kept(ID, before(), || {
                let mut s = midas_taken(true);
                assert_eq!(radiant_plays_held(&s, P1), 0);
                assert_eq!(strike(&mut s), 4);
            });
        }
    }
}
