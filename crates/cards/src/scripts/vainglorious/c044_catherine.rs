//! SPEC §8.16 VG #44 Catherine (R5865100, R5865020, R5865400, R5865403, R5865451, R5865452, R5865754,
//! R7759001, R7759003; §6.3, R2396000).
//! Heroic; Mighty's premium is Tribute 5 (3 before #9131, `script_before_9131`; Radiant 1, the tuned `tribute`,
//! R5865754, R767000). When it attacks, it
//! Vanillas then Freezes a Unit target (R1174000). Options: Captain of the Guard's Armor is her controller's
//! count of Freezes and Vanillas of enemy cards this game (R5865451, R7759003); Merciless Pursuit: Rush,
//! Windfury, First Strike; Stormguard: Immune to Spells, and an attacker's hit on her is dealt back to it
//! (R5865452); Blast Tremor Vanillas every enemy Unit, then deals 2 to each enemy, the hero too (R7759001).
//! R9023000: the count Captain of the Guard reads, in hand and on the field while she has it.

use std::sync::Arc;

use jackioh_engine::freeze::subdued_count;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-044";

const CAPTAIN: &str = "captainOfTheGuard";
const PURSUIT: &str = "mercilessPursuit";
const STORMGUARD: &str = "stormguard";
const TREMOR: &str = "blastTremor";
const OPTIONS: [&str; 4] = [CAPTAIN, PURSUIT, STORMGUARD, TREMOR];

const TRIBUTE: i32 = 5;
const TRIBUTE_BEFORE_9131: i32 = 3;
const RADIANT_TRIBUTE: i32 = 1;
const TREMOR_DAMAGE: i32 = 2;
const CAPTAIN_ARMOR: i32 = 1;
fn instance(id: &str) -> Value {
    json!({ "of": "instance", "instanceId": id })
}

/// A Unit target only (a hero is neither).
fn when_attacks(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let Some(target) = ctx.data.get("targetId").and_then(Value::as_str).map(str::to_string) else {
        return vec![];
    };
    let enemy_unit = find_instance(ctx.state, &target)
        .is_some_and(|card| card.controller != ctx.controller && card.zone.z() == ZoneName::Field);
    if !enemy_unit {
        return vec![];
    }
    vec![
        // A Vanilla thaws a Freeze (R1174000), so the Freeze lands second and holds.
        vanilla(json_as(json!({ "instanceId": target }))),
        freeze(json_as(json!({ "target": instance(&target) }))),
    ]
}

fn blast_tremor(ctx: &EffectContext<'_>) -> Vec<Effect> {
    let enemies: Vec<String> = active_units_of(ctx.state, opponent_of(ctx.controller))
        .into_iter()
        .map(|card| card.id.clone())
        .collect();
    let mut effects: Vec<Effect> = enemies
        .iter()
        .map(|id| vanilla(json_as(json!({ "instanceId": id }))))
        .collect();
    effects.push(damage_all(json_as(json!({
        "amount": param_or(ctx, "damage", TREMOR_DAMAGE),
        "side": "enemy",
        "heroes": true,
    }))));
    effects
}

fn option_keywords() -> ConditionalKeywordsHook {
    Arc::new(|args: HookArgs<'_>| {
        let mut keywords = Vec::new();
        if has_option(args.self_, CAPTAIN) {
            let armor =
                param_or(&args, "armor", CAPTAIN_ARMOR) * subdued_count(args.state, args.self_.controller);
            if armor > 0 {
                keywords.push(Keyword::Armor { n: armor });
            }
        }
        if has_option(args.self_, PURSUIT) {
            keywords.extend([Keyword::Rush, Keyword::Windfury, Keyword::FirstStrike]);
        }
        if has_option(args.self_, STORMGUARD) {
            keywords.push(Keyword::ImmuneToSpells);
        }
        keywords
    })
}

/// R5865452: combat damage an attacking enemy Unit lands on Catherine, while she holds Stormguard.
fn struck_by_attacker(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    let Some(this) = ctx.self_.as_ref() else {
        return false;
    };
    let GameEvent::Damage { source_id: Some(source), target_id, amount, combat: true, .. } = event else {
        return false;
    };
    *target_id == this.id
        && *amount > 0
        && ctx.live_self().is_some_and(|card| has_option(card, STORMGUARD))
        && find_instance(ctx.state, source).is_some_and(|attacker| {
            attacker.controller != ctx.controller && attacker.controller == ctx.state.active
        })
}

fn stormguard() -> TriggerDef {
    TriggerDef::new("catherine-stormguard", &[GameEventType::Damage], |ctx, event| match event {
        GameEvent::Damage { source_id: Some(source), amount, .. } if struck_by_attacker(ctx, event) => {
            vec![damage(json_as(json!({ "to": instance(source), "amount": amount })))]
        }
        _ => vec![],
    })
    .with_when(struck_by_attacker)
}

fn face(tribute: i32) -> Script {
    Script {
        modes: vec![heroic_modes(&OPTIONS)],
        static_flags: Some(json_as(json!({ "mighty": { "tribute": tribute }, "countsSubdued": true }))),
        conditional_keywords: Some(option_keywords()),
        when_attacks: Some(hook(when_attacks)),
        triggers: vec![stormguard()],
        cry: Some(hook(|ctx| {
            heroic_option_effects(ctx, &OPTIONS, |option| match option {
                TREMOR => blast_tremor(ctx),
                _ => vec![],
            })
        })),
        preview: Some(preview()),
        ..Script::default()
    }
}

fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone == ConditionZone::Field && !has_option(ctx.self_, CAPTAIN) {
            return vec![];
        }
        let subdued = subdued_count(ctx.state, ctx.controller);
        vec![count_preview("you've Frozen or Vanilla'd an enemy", subdued)]
    })
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(TRIBUTE),
        radiant: face(RADIANT_TRIBUTE),
    }
}

pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: face(TRIBUTE_BEFORE_9131),
        radiant: face(RADIANT_TRIBUTE),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::*;

    fn board(radiant: bool, mine: Value, theirs: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "field": mine, "mana": 10, "library": filler(6) },
            "p2": { "hand": filler(1), "field": theirs, "mana": 10, "library": filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn catherine(s: &Scenario) -> CardInstance {
        s.card(ID).clone()
    }

    fn has(s: &Scenario, card: &CardInstance, keyword: &Keyword) -> bool {
        s.stats(card).keywords.contains(keyword)
    }

    fn armor(s: &Scenario, card: &CardInstance) -> i32 {
        s.stats(card).keywords.iter().map(|keyword| match keyword {
            Keyword::Armor { n } => *n,
            _ => 0,
        }).sum()
    }

    #[test]
    fn the_tribute_constants_are_the_catalogs_param() {
        let def = card_def(ID);
        let param = def.params.iter().flatten().find(|param| param.key == "tribute").expect("a tribute param");
        assert_eq!((param.base, param.radiant), (TRIBUTE, RADIANT_TRIBUTE));
    }

    #[test]
    fn merciless_pursuit_gives_rush_windfury_and_first_strike_and_nothing_else() {
        let mut s = board(false, json!([]), json!([]));
        s.play(ID, json!({ "modes": [PURSUIT] }));
        let me = catherine(&s);
        for keyword in [Keyword::Rush, Keyword::Windfury, Keyword::FirstStrike] {
            assert!(has(&s, &me, &keyword), "{keyword:?}");
        }
        assert!(!has(&s, &me, &Keyword::ImmuneToSpells));
    }

    /// R5865451: her attack Freezes and Vanillas the Unit, and Captain of the Guard counts both.
    #[test]
    fn r5865451_an_attack_freezes_and_vanillas_its_target_and_captain_counts_them() {
        let mut s = board(false, json!([]), json!(["core-019"]));
        s.play(ID, json!({ "modes": [CAPTAIN] }));
        let me = catherine(&s);
        assert_eq!(armor(&s, &me), 0);
        s.end_turn();
        s.end_turn();
        let target = s.unit_at(P2, 1);
        s.attack(&me, &target);
        assert!(s.card(&target).frozen.is_some(), "Frozen");
        assert!(s.card(&target).vanilla, "Vanilla'd");
        assert_eq!(armor(&s, &catherine(&s)), 2);
    }

    /// R7759003: Captain counts every Freeze and Vanilla her controller put on an enemy this game, another
    /// card's included and before she was played; one on their own Unit counts nothing.
    #[test]
    fn r7759003_captain_counts_her_controllers_freezes_of_enemies_this_game() {
        const ZERO: &str = "stinkyscape-002"; // Absolute Zero: a Freeze of another card's
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": ID, "radiant": radiant }, ZERO, ZERO], "field": [VANILLA], "mana": 10, "library": filler(6) },
                "p2": { "field": [VANILLA], "library": filler(6) },
            }));
            let (mine, theirs) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
            let zeros: Vec<String> =
                s.hand(P1).iter().filter(|card| card.def_id == ZERO).map(|card| card.id.clone()).collect();
            s.play(zeros[0].as_str(), json!({ "targets": pick::instance(&theirs) }));
            s.play(zeros[1].as_str(), json!({ "targets": pick::instance(&mine) }));
            assert_eq!(subdued_count(s.state(), P1), 1, "radiant {radiant}");
            s.play(ID, json!({ "modes": [CAPTAIN], "zone": 2 }));
            assert_eq!(armor(&s, &catherine(&s)), 1, "radiant {radiant}");
        }
    }

    /// R7759003: a game with no card reading the count keeps none.
    #[test]
    fn r7759003_a_game_without_captain_keeps_no_count() {
        let mut s = scenario(json!({
            "p1": { "hand": ["stinkyscape-002"], "mana": 10, "library": filler(6) },
            "p2": { "field": [VANILLA], "library": filler(6) },
        }));
        let theirs = s.unit_at(P2, 1);
        s.play("stinkyscape-002", json!({ "targets": pick::instance(&theirs) }));
        assert!(s.card(&theirs).frozen.is_some());
        assert_eq!(s.state().players[P1].subdued, None);
    }

    const HRIMTHURR: &str = "vainglorious-215-6"; // Hrimthurr: "Can't be Frozen"
    const WALL: &str = "stand-in (1) 0/99";

    /// Catherine in P1's hand, so the game counts (R7759003's gate), beside `hand`.
    fn counting(hand: &[&str], mine: Value, theirs: Value) -> Scenario {
        let mut cards = vec![ID];
        cards.extend(hand);
        let mut s = scenario(json!({
            "p1": { "hand": cards, "field": mine, "mana": 10, "library": filler(6) },
            "p2": { "hand": filler(1), "field": theirs, "library": filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    /// R7759003, R7781000: a Freeze a Unit refuses never landed, so it neither starts the count nor adds to it.
    #[test]
    fn r7759003_a_freeze_refused_by_cant_be_frozen_counts_nothing() {
        const ZERO: &str = "stinkyscape-002"; // Absolute Zero
        let mut s = counting(&[ZERO, ZERO, ZERO], json!([]), json!([HRIMTHURR, WALL]));
        let (giant, wall) = (s.unit_at(P2, 1), s.unit_at(P2, 2));
        let zeros: Vec<String> =
            s.hand(P1).iter().filter(|card| card.def_id == ZERO).map(|card| card.id.clone()).collect();
        for (zero, target, count) in [(0, &giant, None), (1, &wall, Some(1)), (2, &giant, Some(1))] {
            s.play(zeros[zero].as_str(), json!({ "targets": pick::instance(target) }));
            assert_eq!(s.state().players[P1].subdued, count, "Absolute Zero {zero}");
        }
        assert!(s.card(&giant).frozen.is_none());
        assert!(s.card(&wall).frozen.is_some());
        s.play(ID, json!({ "modes": [CAPTAIN] }));
        assert_eq!(armor(&s, &catherine(&s)), 1);
    }

    /// R7759003: a board Freeze counts each Unit it Froze, through `freezeAll` (Flash Freeze) and
    /// `freezeAllFor` (Bob).
    #[test]
    fn r7759003_a_board_freeze_counts_only_the_units_it_froze() {
        for (freezer, play) in [
            ("stinkyscape-146", json!({})),
            ("meditativeplus-024", json!({ "zone": 1, "modes": ["freeze"] })),
        ] {
            let mut s = counting(&[freezer], json!([]), json!([HRIMTHURR, WALL]));
            let (giant, wall) = (s.unit_at(P2, 1), s.unit_at(P2, 2));
            s.play(freezer, play);
            assert!(s.card(&giant).frozen.is_none(), "{freezer}");
            assert!(s.card(&wall).frozen.is_some(), "{freezer}");
            assert_eq!(s.state().players[P1].subdued, Some(1), "{freezer}");
        }
    }

    /// `attacker` (a sure crit when `crit`) hits Hrimthurr in one game and an ordinary Unit in another.
    fn a_freezing_hit_counts_only_a_unit_it_froze(attacker: &str, crit: bool) {
        for (target, count) in [(HRIMTHURR, None), (WALL, Some(1))] {
            let mut s = counting(&[], json!([attacker]), json!([target]));
            if crit {
                s.card_mut(attacker).granted_keywords.push(Keyword::Crit { n: 75 });
            }
            let hit = s.unit_at(P2, 1);
            s.attack(attacker, &hit);
            assert!(s.card(&hit).damage > 0, "{target} was hit");
            assert_eq!(s.card(&hit).frozen.is_some(), count.is_some(), "{target}");
            assert_eq!(s.state().players[P1].subdued, count, "{target}");
        }
    }

    /// R7759003, R3550002: "Damage also Freezes" (Mimicked Elemental).
    #[test]
    fn r7759003_damage_that_freezes_counts_only_a_unit_it_froze() {
        a_freezing_hit_counts_only_a_unit_it_froze("vainglorious-081-2", false);
    }

    /// R7759003, R5865218: a freezing crit (Ringo, whose Crit 25 and 75 more is sure).
    #[test]
    fn r7759003_a_freezing_crit_counts_only_a_unit_it_froze() {
        a_freezing_hit_counts_only_a_unit_it_froze("vainglorious-072", true);
    }

    /// R7759003, R7781000: her Vanilla strips "Can't be Frozen" before her Freeze, so both land and count.
    #[test]
    fn r7759003_her_attack_on_a_unit_that_cant_be_frozen_counts_both() {
        let mut s = scenario(json!({
            "p1": { "hand": filler(1), "field": [ID], "library": filler(6) },
            "p2": { "hand": filler(1), "field": [HRIMTHURR], "library": filler(6) },
        }));
        let giant = s.unit_at(P2, 1);
        s.attack(ID, &giant);
        assert!(s.card(&giant).vanilla, "Vanilla'd");
        assert!(s.card(&giant).frozen.is_some(), "Frozen");
        assert_eq!(s.state().players[P1].subdued, Some(2));
    }

    /// R7759001: Blast Tremor's 2 damage reaches every enemy, the hero too; only the Units are Vanilla'd.
    #[test]
    fn r7759001_blast_tremor_also_hits_the_enemy_hero() {
        for radiant in [false, true] {
            let mut s = board(radiant, json!([]), json!([VANILLA]));
            let hero = s.state().players[P2].hero.health;
            s.play(ID, json!({ "modes": [TREMOR] }));
            assert_eq!(s.state().players[P2].hero.health, hero - TREMOR_DAMAGE, "radiant {radiant}");
            let enemy = s.unit_at(P2, 1);
            assert!(s.card(&enemy).vanilla, "radiant {radiant}");
            assert_eq!(s.card(&enemy).damage, TREMOR_DAMAGE, "radiant {radiant}");
        }
    }

    /// R5865452: Stormguard deals what an attacker's hit lands on her back to the attacker.
    #[test]
    fn r5865452_stormguard_deals_an_attackers_hit_back_to_it() {
        let mut s = board(false, json!([]), json!([{ "def": "stand-in (1) 3/20 R3/20", "lane": 1 }]));
        s.play(ID, json!({ "modes": [STORMGUARD], "zone": 1 }));
        let me = catherine(&s);
        assert!(has(&s, &me, &Keyword::ImmuneToSpells));
        s.end_turn();
        let attacker = s.unit_at(P2, 1);
        s.attack(&attacker, &me);
        // Catherine's 2 back in combat, then the 3 she took dealt again.
        assert_eq!(s.card(&attacker).damage, 2 + 3);
        assert_eq!(s.card(&me).damage, 3);
    }

    /// R5865400: Mighty pays Tribute 3 and runs every option.
    #[test]
    fn mighty_pays_tribute_5_and_runs_every_option() {
        let fodder = json!(vec!["stand-in (0) 1/1"; 5]);
        let mut s = board(false, fodder, json!(["core-019", VANILLA]));
        let tributes: Vec<String> = (1..=5).map(|lane| s.unit_at(P1, lane).id).collect();
        let enemies = [s.unit_at(P2, 1), s.unit_at(P2, 2)];
        s.play(ID, json!({ "embiggen": true, "modes": [MIGHTY], "tributes": tributes }));
        let me = catherine(&s);
        for enemy in &enemies {
            assert!(s.card(enemy).vanilla);
            assert_eq!(s.card(enemy).damage, TREMOR_DAMAGE);
        }
        assert_eq!(armor(&s, &me), 2, "Captain counts Blast Tremor's two Vanillas");
        for keyword in [Keyword::Rush, Keyword::Windfury, Keyword::FirstStrike, Keyword::ImmuneToSpells] {
            assert!(has(&s, &me, &keyword), "{keyword:?}");
        }
    }

    /// R5865754: a Buff of `tribute` lowers the Mighty Tribute to 2, so two Units pay it.
    #[test]
    fn r5865754_mighty_pays_the_tuned_tribute() {
        let fodder = json!(vec!["stand-in (0) 1/1"; 5]);
        let mut s = board(false, fodder, json!([VANILLA]));
        jackioh_engine::params::step_param(s.card_mut(ID), "tribute", -1);
        let tributes: Vec<String> = (1..=4).map(|lane| s.unit_at(P1, lane).id).collect();
        s.play(ID, json!({ "embiggen": true, "modes": [MIGHTY], "tributes": tributes }));
        assert!(s.unit(P1, 5).is_some(), "the fifth Unit was not asked for");
        assert!(s.card(s.unit_at(P2, 1)).vanilla, "Mighty ran");
    }

    /// R5865400: the Radiant face's Mighty asks Tribute 1.
    #[test]
    fn radiant_mighty_pays_tribute_1() {
        let mut s = board(true, json!(["stand-in (0) 1/1"]), json!([VANILLA]));
        let tribute = s.unit_at(P1, 1).id;
        s.play(ID, json!({ "embiggen": true, "modes": [MIGHTY], "tributes": [tribute] }));
        let enemy = s.unit_at(P2, 1);
        assert!(s.card(&enemy).vanilla);
        assert_eq!(s.stats(catherine(&s)).health, 24);
    }

    #[test]
    fn r9023000_it_counts_what_captain_of_the_guards_armor_then_reads() {
        const ZERO: &str = "stinkyscape-002";
        let shown = |n: i32| format!("you've Frozen or Vanilla'd an enemy {{{n}}}");
        for radiant in [false, true] {
            for option in [CAPTAIN, PURSUIT] {
                let mut s = scenario(json!({
                    "p1": { "hand": [{ "def": ID, "radiant": radiant }, ZERO, FILLER], "mana": 10, "library": filler(6) },
                    "p2": { "field": [VANILLA], "library": filler(6) },
                }));
                assert_eq!(braced_in_hand(&s, P1, ID), shown(0));
                let theirs = s.unit_at(P2, 1);
                s.play(ZERO, json!({ "targets": pick::instance(&theirs) }));
                assert_eq!(braced_in_hand(&s, P1, ID), shown(1));
                s.play(ID, json!({ "modes": [option], "zone": 2 }));
                let captain = option == CAPTAIN;
                assert_eq!(armor(&s, &catherine(&s)), i32::from(captain));
                for viewer in [P1, P2] {
                    assert_eq!(braced(&s, viewer, ID), if captain { shown(1) } else { String::new() });
                }
            }
        }
    }
}
