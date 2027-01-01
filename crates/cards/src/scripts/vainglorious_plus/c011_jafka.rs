//! SPEC §8.19 VG+ #11 Jafka (R9663050, R9663051, R9663052, R5865403, R3540001, R81, R2198003, R10232009, R10742001, R767000;
//! §6.3).
//! Heroic, Mighty once her controller's cards have dealt damage `instances` times this game (`MightyTerms.hits`,
//! R9663050; the count shows in hand). All her damage also applies Toxic (`damage_also_toxic`). Options, by key:
//! Mercy Is Not Forgiveness gives every enemy Toxic; Caressing Moonlight hits a declared Unit and the Units
//! beside it, with Pierce since #10232 (R10232009); Twilight Trill runs the start-of-turn tick on the opponent's side (`trigger_toxic`, R9663051);
//! Gentle but Cruel answers another friendly Unit's attack with her own on its target (`follow_attacks`,
//! R9663052), never one such a line made, the first `attacks` such attacks of a turn since #10742 (R10742001).

use jackioh_engine::combat::ally_attack_of;
use jackioh_engine::effects::{
    BoardScope, FollowAttacksArgs, TargetSpec, TriggerToxicArgs, adjacent_to_aimed, follow_attacks, trigger_toxic,
};
use jackioh_engine::heroic::hits_dealt;
use jackioh_engine::prelude::*;

pub const ID: &str = "vaingloriousplus-011";

const MERCY: &str = "mercyIsNotForgiveness";
const MOONLIGHT: &str = "caressingMoonlight";
const TRILL: &str = "twilightTrill";
const GENTLE: &str = "gentleButCruel";
const OPTIONS: [&str; 4] = [MERCY, MOONLIGHT, TRILL, GENTLE];

/// The Mighty term's hits, by face.
const HITS: i32 = 30;
const RADIANT_HITS: i32 = 20;
/// R767000: before #10742.
const HITS_BEFORE_10742: i32 = 25;
const HITS_BEFORE_10232: i32 = 20;
const RADIANT_HITS_BEFORE_10232: i32 = 15;

/// Memory: the turn Gentle but Cruel last answered an attack in, and how many it has answered then (R10742001).
const FOLLOWED_TURN: &str = "followedTurn";
const FOLLOWED: &str = "followed";

fn moonlight(ctx: &EffectContext<'_>, pierces: bool) -> Vec<Effect> {
    let amount = param(ctx, "damage");
    let hit = |to: Value| damage(json_as(json!({ "to": to, "amount": amount, "ignoreArmor": pierces })));
    let chosen = TargetSpec::Chosen { index: None };
    let beside = adjacent_to_aimed(ctx, &chosen, &BoardScope::default(), TargetAim::Harm);
    let mut hits = vec![hit(json!({ "of": "chosen" }))];
    hits.extend(beside.into_iter().map(|unit| hit(json!({ "of": "instance", "instanceId": unit.id }))));
    hits
}

fn option_effects(ctx: &EffectContext<'_>, option: &str, pierces: bool) -> Vec<Effect> {
    match option {
        MERCY => vec![toxic_all(json_as(json!({ "amount": param(ctx, "toxic"), "side": "enemy", "heroes": true })))],
        MOONLIGHT => moonlight(ctx, pierces),
        TRILL => vec![trigger_toxic(TriggerToxicArgs { player: PlayerSpec::Enemy, times: param(ctx, "times") })],
        _ => vec![],
    }
}

/// How many attacks Gentle but Cruel has answered this turn.
fn followed_this_turn(ctx: &EffectContext<'_>) -> i32 {
    let read = |key: &str| ctx.live_self().and_then(|me| me.memory.get(key)?.as_i64());
    if read(FOLLOWED_TURN) == Some(i64::from(ctx.state.turn)) { read(FOLLOWED).unwrap_or(0) as i32 } else { 0 }
}

/// R10742001: one attack for each of the turn's first `attacks` it can answer.
fn after_ally_attacks(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let followed = followed_this_turn(ctx);
    if followed >= param(&*ctx, "attacks") {
        return vec![];
    }
    let mut effects = follow_each_attack(ctx, 1);
    if !effects.is_empty() {
        let note = |key: &str, value: i32| remember(json_as(json!({ "key": key, "value": value })));
        effects.splice(0..0, [note(FOLLOWED_TURN, ctx.state.turn), note(FOLLOWED, followed + 1)]);
    }
    effects
}

/// R767000: before #10742 each attack was answered `attacks` times.
fn after_ally_attacks_before_10742(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let times = param(&*ctx, "attacks");
    follow_each_attack(ctx, times)
}

fn follow_each_attack(ctx: &EffectContext<'_>, times: i32) -> Vec<Effect> {
    let Some(facts) = ally_attack_of(ctx) else {
        return vec![];
    };
    let answers = ctx.live_self().is_some_and(|me| me.id != facts.attacker_id && has_option(me, GENTLE));
    if !answers || facts.following || facts.target_gone {
        return vec![];
    }
    follow_attacks(FollowAttacksArgs { target_id: facts.target_id, times })
}

fn preview(hits: i32) -> PreviewHook {
    condition_hook(move |ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Hand {
            return vec![];
        }
        let label = match param_or(&ctx, "instances", hits) {
            1 => "dealt damage 1 time this game".to_string(),
            needed => format!("dealt damage {needed} times this game"),
        };
        vec![count_preview(&label, hits_dealt(ctx.state, ctx.controller))]
    })
}

fn face(hits: i32, pierces: bool, answers: fn(&mut EffectContext<'_>) -> Vec<Effect>) -> Script {
    let mut unit = TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }));
    unit.for_modes = Some(vec![MOONLIGHT.to_string(), MIGHTY.to_string()]);
    Script {
        modes: vec![heroic_modes(&OPTIONS)],
        targets: vec![unit],
        static_flags: Some(json_as(json!({
            "mighty": { "hits": hits },
            "countsHits": true,
            "damageAlsoToxic": true,
        }))),
        cry: Some(hook(move |ctx| heroic_option_effects(ctx, &OPTIONS, |option| option_effects(ctx, option, pierces)))),
        ally_attack: Some(hook(answers)),
        preview: Some(preview(hits)),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(HITS, true, after_ally_attacks),
        radiant: face(RADIANT_HITS, true, after_ally_attacks),
    }
}

/// R767000: before #10742, Gentle but Cruel answered every attack.
pub fn script_before_10742() -> CardScripts {
    CardScripts {
        base: face(HITS_BEFORE_10742, true, after_ally_attacks_before_10742),
        radiant: face(RADIANT_HITS, true, after_ally_attacks_before_10742),
    }
}

/// R767000: before #10232, Mighty at fewer hits and a Caressing Moonlight without Pierce.
pub fn script_before_10232() -> CardScripts {
    CardScripts {
        base: face(HITS_BEFORE_10232, false, after_ally_attacks_before_10742),
        radiant: face(RADIANT_HITS_BEFORE_10232, false, after_ally_attacks_before_10742),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::*;

    const WALL: &str = "stand-in (1) 0/90";
    /// The engine's mark of an attack that follows another (R9663052).
    const FOLLOWING: &str = "@following";
    const ALLY: &str = "stand-in (1) 1/30 Rush";
    const SMALL: &str = "stand-in (1) 0/1";

    fn board(radiant: bool, mine: Value, theirs: Value) -> Scenario {
        let mut s = scenario(json!({
            "seed": "jafka",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "field": mine, "mana": 10, "library": filler(6) },
            "p2": { "hand": filler(1), "field": theirs, "mana": 10, "library": filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn walls() -> Value {
        json!([{ "def": WALL, "lane": 1 }, { "def": WALL, "lane": 2 }, { "def": WALL, "lane": 4 }])
    }

    fn toxic_at(s: &Scenario, lane: i32) -> i32 {
        toxic_on(&s.unit_at(P2, lane))
    }

    /// Jafka played in lane 5 with Gentle but Cruel beside an ally in lane 1, by the ally's id.
    fn gentle(radiant: bool, theirs: Value) -> (Scenario, String) {
        let mut s = board(radiant, json!([{ "def": ALLY, "lane": 1 }]), theirs);
        s.play(ID, json!({ "modes": [GENTLE], "zone": 5 }));
        let ally = s.unit_at(P1, 1).id;
        (s, ally)
    }

    #[test]
    fn mercy_gives_every_enemy_toxic() {
        for (radiant, toxic) in [(false, 3), (true, 6)] {
            let mut s = board(radiant, json!([ALLY]), walls());
            s.play(ID, json!({ "modes": [MERCY] }));
            assert_eq!([1, 2, 4].map(|lane| toxic_at(&s, lane)), [toxic; 3]);
            assert_eq!(hero_toxic_of(s.state(), P2), toxic);
            assert_eq!(hero_toxic_of(s.state(), P1), 0);
            assert_eq!(toxic_on(&s.unit_at(P1, 1)), 0);
        }
    }

    #[test]
    fn moonlight_hits_a_unit_and_its_neighbors_and_applies_toxic() {
        for (radiant, amount) in [(false, 4), (true, 8)] {
            let mut s = board(radiant, json!([]), walls());
            let target = s.unit_at(P2, 1);
            s.play(ID, json!({ "modes": [MOONLIGHT], "targets": pick::instance(&target) }));
            assert_eq!([1, 2, 4].map(|lane| s.unit_at(P2, lane).damage), [amount, amount, 0]);
            assert_eq!([1, 2, 4].map(|lane| toxic_at(&s, lane)), [amount, amount, 0]);
        }
    }

    #[test]
    fn r10232009_moonlight_pierces_armor_on_the_unit_and_beside_it() {
        const ARMORED: &str = "stand-in (1) 0/60 Armor 3";
        let hit = |radiant: bool| {
            let mut s = board(radiant, json!([]), json!([{ "def": ARMORED, "lane": 1 }, { "def": ARMORED, "lane": 2 }]));
            let target = s.unit_at(P2, 1);
            s.play(ID, json!({ "modes": [MOONLIGHT], "targets": pick::instance(&target) }));
            [1, 2].map(|lane| s.unit_at(P2, lane).damage)
        };
        assert_eq!([false, true].map(hit), [[4; 2], [8; 2]]);
        crate::under_kept(ID, script_before_10232(), || {
            assert_eq!([false, true].map(hit), [[1; 2], [5; 2]], "R767000: its Armor met it");
        });
    }

    #[test]
    fn r9663051_trill_ticks_the_opponent_s_toxic_which_stays() {
        for (radiant, times) in [(false, 1), (true, 2)] {
            let mut s = board(radiant, json!([ALLY]), walls());
            let (poisoned, mine) = (s.unit_at(P2, 2).id, s.unit_at(P1, 1).id);
            s.card_mut(poisoned.as_str()).counters.toxic = Some(2);
            s.card_mut(mine.as_str()).counters.toxic = Some(2);
            s.state_mut().players.p2.hero_toxic = Some(1);
            let health = s.state().players.p2.hero.health;
            s.play(ID, json!({ "modes": [TRILL] }));
            assert_eq!(s.card(poisoned.as_str()).damage, 2 * times);
            assert_eq!(toxic_on(s.card(poisoned.as_str())), 2, "it stays");
            assert_eq!(s.state().players.p2.hero.health, health - times);
            assert_eq!(s.card(mine.as_str()).damage, 0, "the opponent's alone");
        }
    }

    #[test]
    fn trill_with_no_toxic_and_an_empty_board_does_nothing() {
        let mut s = board(false, json!([]), json!([]));
        let health = s.state().players.p2.hero.health;
        s.play(ID, json!({ "modes": [TRILL] }));
        assert_eq!(s.state().players.p2.hero.health, health);
    }

    #[test]
    fn r9663052_she_follows_an_ally_s_attack_on_a_unit() {
        for (radiant, attack) in [(false, 2), (true, 4)] {
            let (mut s, ally) = gentle(radiant, walls());
            let target = s.unit_at(P2, 2).id;
            s.attack(ally.as_str(), target.as_str());
            assert_eq!(s.card(target.as_str()).damage, 1 + attack);
            assert_eq!(toxic_on(s.card(target.as_str())), attack, "her damage applies Toxic");
            assert_eq!(s.count(GameEventType::AttackDeclared), 2);
            assert!(!s.card(ID).memory.contains_key(FOLLOWING), "the mark is off");
        }
    }

    #[test]
    fn r9663052_she_follows_an_ally_s_attack_on_the_hero() {
        for (radiant, dealt) in [(false, 1 + 2), (true, 1 + 4)] {
            let (mut s, _) = gentle(radiant, json!([]));
            s.end_turn();
            s.end_turn();
            let ally = s.unit_at(P1, 1).id;
            let health = s.state().players.p2.hero.health;
            s.attack(ally.as_str(), "hero");
            assert_eq!(s.state().players.p2.hero.health, health - dealt);
        }
    }

    /// R10742001: each turn's first 1 (Radiant 2) friendly attacks are followed once each.
    #[test]
    fn r10742001_only_the_first_attacks_of_a_turn_are_followed() {
        let followed = |radiant: bool| {
            let allies = json!([{ "def": ALLY, "lane": 1 }, { "def": ALLY, "lane": 2 }, { "def": ALLY, "lane": 3 }]);
            let mut s = board(radiant, allies, walls());
            s.play(ID, json!({ "modes": [GENTLE], "zone": 5 }));
            let target = s.unit_at(P2, 4).id;
            [0, 1].map(|turn| {
                if turn > 0 {
                    s.end_turn();
                    s.end_turn();
                }
                [1, 2, 3].map(|lane| {
                    let ally = s.unit_at(P1, lane).id;
                    let before = s.count(GameEventType::AttackDeclared);
                    s.attack(ally.as_str(), target.as_str());
                    s.count(GameEventType::AttackDeclared) - before - 1
                })
            })
        };
        assert_eq!(followed(false), [[1, 0, 0]; 2]);
        assert_eq!(followed(true), [[1, 1, 0]; 2]);
        crate::under_kept(ID, script_before_10742(), || {
            assert_eq!(followed(false), [[1; 3]; 2], "R767000: each attack, `attacks` times");
            assert_eq!(followed(true), [[2; 3]; 2]);
        });
    }

    /// R10742001: an attack she cannot answer uses none of the turn's.
    #[test]
    fn r10742001_an_attack_whose_target_died_uses_nothing() {
        let allies = json!([{ "def": ALLY, "lane": 1 }, { "def": ALLY, "lane": 2 }]);
        let mut s = board(false, allies, json!([{ "def": SMALL, "lane": 1 }, { "def": WALL, "lane": 2 }]));
        s.play(ID, json!({ "modes": [GENTLE], "zone": 5 }));
        for lane in [1, 2] {
            let (ally, target) = (s.unit_at(P1, lane).id, s.unit_at(P2, lane).id);
            s.attack(ally.as_str(), target.as_str());
        }
        assert_eq!(s.count(GameEventType::AttackDeclared), 3);
    }

    #[test]
    fn r9663052_a_target_that_died_is_not_followed() {
        let (mut s, ally) = gentle(true, json!([{ "def": SMALL, "lane": 1 }, { "def": WALL, "lane": 2 }]));
        let target = s.unit_at(P2, 1).id;
        s.attack(ally.as_str(), target.as_str());
        assert_eq!(s.count(GameEventType::AttackDeclared), 1);
    }

    #[test]
    fn r9663052_a_target_reborn_is_not_followed() {
        let (mut s, ally) = gentle(false, json!([{ "def": "stand-in (1) 0/1 Reborn", "lane": 1 }]));
        let target = s.unit_at(P2, 1).id;
        s.attack(ally.as_str(), target.as_str());
        assert_eq!(s.count(GameEventType::AttackDeclared), 1);
        assert!(s.unit(P2, 1).is_some(), "it came back");
    }

    #[test]
    fn r9663052_her_own_attack_is_not_followed_and_without_the_option_she_follows_none() {
        let (mut s, _) = gentle(false, walls());
        s.end_turn();
        s.end_turn();
        let target = s.unit_at(P2, 2).id;
        s.attack(ID, target.as_str());
        assert_eq!(s.count(GameEventType::AttackDeclared), 1);

        let mut s = board(false, json!([{ "def": ALLY, "lane": 1 }]), walls());
        s.play(ID, json!({ "modes": [MERCY], "zone": 5 }));
        let (ally, target) = (s.unit_at(P1, 1).id, s.unit_at(P2, 2).id);
        s.attack(ally.as_str(), target.as_str());
        assert_eq!(s.count(GameEventType::AttackDeclared), 1);
    }

    /// Two of her each follow the ally's attack once and never each other's.
    #[test]
    fn r9663052_two_of_her_do_not_echo() {
        let mut s = scenario(json!({
            "p1": { "hand": [ID, ID, FILLER], "field": [{ "def": ALLY, "lane": 1 }], "mana": 20, "library": filler(6) },
            "p2": { "hand": filler(1), "field": [{ "def": WALL, "lane": 1 }], "library": filler(6) },
        }));
        s.state_mut().players.p1.auto_end_turn = Some(false);
        let held: Vec<String> = s.hand(P1).into_iter().filter(|card| card.def_id == ID).map(|card| card.id).collect();
        for (at, id) in held.iter().enumerate() {
            s.play(id.as_str(), json!({ "modes": [GENTLE], "zone": 2 + at }));
        }
        let (ally, target) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id);
        s.attack(ally.as_str(), target.as_str());
        assert_eq!(s.count(GameEventType::AttackDeclared), 3);
        assert_eq!(s.card(target.as_str()).damage, 1 + 2 + 2);
    }

    #[test]
    fn r9663050_each_target_of_each_hit_counts_and_only_her_controller_s() {
        let mut s = board(false, json!([]), walls());
        assert_eq!(hits_dealt(s.state(), P1), 0);
        let target = s.unit_at(P2, 1);
        s.play(ID, json!({ "modes": [MOONLIGHT], "targets": pick::instance(&target) }));
        assert_eq!(hits_dealt(s.state(), P1), 2, "Cleave hit two");
        assert_eq!(hits_dealt(s.state(), P2), 0);
    }

    #[test]
    fn r9663050_at_the_count_she_is_mighty_with_every_option() {
        for (radiant, hits, toxic, damage, times) in [(false, HITS, 3, 4, 1), (true, RADIANT_HITS, 6, 8, 2)] {
            let mut s = board(radiant, json!([]), walls());
            let id = s.card(ID).id.clone();
            s.state_mut().players.p1.hits_dealt = Some(hits - 1);
            assert_eq!(embiggens_in(s.state(), P1, &id), vec![false], "one short");
            assert_eq!(braced(&s, P1, ID), format!("dealt damage {hits} times this game {{{}}}", hits - 1));
            s.state_mut().players.p1.hits_dealt = Some(hits);
            assert_eq!(embiggens_in(s.state(), P1, &id), vec![true]);
            let target = s.unit_at(P2, 1);
            s.play(ID, json!({ "embiggen": true, "modes": [MIGHTY], "targets": pick::instance(&target) }));
            assert_eq!(s.unit_at(P2, 1).damage, damage + times * (toxic + damage));
            assert_eq!(s.unit_at(P2, 4).damage, times * toxic);
            assert!(has_option(s.card(ID), GENTLE));
        }
    }

    #[test]
    fn mighty_on_an_empty_board_asks_no_target() {
        let mut s = board(false, json!([]), json!([]));
        s.state_mut().players.p1.hits_dealt = Some(HITS);
        s.play(ID, json!({ "embiggen": true, "modes": [MIGHTY] }));
        assert_eq!(s.state().players.p2.hero_toxic, Some(3));
    }
}
