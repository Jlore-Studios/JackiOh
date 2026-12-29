//! #89 Corpse Eater (SPEC §8.4, §6.2, §10.3, §10.4, R4, R11, R38, R68, R78, R89, R219, R4423000, R4423001,
//! R10232006). Both keyword lists are printed in `catalog.json` (§10.4 layer 1, §8), so no script grants them;
//! only the gain doubles. Since #10232 only a friendly Unit's death feeds it, a Unit token's too (R10232006).
//! `script_before_10232` keeps its "attack again", an `after_attack` hook, Tmack Trav's (R3139004, R2285001,
//! R2521002): it runs only for a surviving attacker, and after a Unit target it is `may_attack_again` itself, an
//! attack back with `keepSick`, so on arrival its Rush still allows a Unit, never the hero, with no cap on
//! repeats. `script_v0_5_11o` keeps the Eater before that, for replays (R767000).
//! A hand-zone trigger: "while in your hand" is the registry's doing (§10.3, R68). It reads the event, not
//! the instance (R78 resets an instance leaving the field): R89's `destroyed` carries the attack and max
//! health the layers computed at death (R38). A discard, burn or bounce is no death (§4.5 step 1, §6.2).
//! `def_of` includes a transient Fuse def (R77).
//! R4423000: a death is read by what the card was on the field as it died (`is_unit_death`): a Cloaked
//! Unit destroyed face-down feeds nothing; an Animated Field Spell or Trap killed in a unit zone does.
//! `script_v0_6_9i` keeps the definition's type for v0.6.9l and before (R767000).
//! R4423001: the gain is capped at `MULTIPLIED_STAT_CAP`, as R4079000's doublings stop: Eaters feeding
//! each other grew without bound. `script_v0_6_9i` has no cap.

use jackioh_engine::prelude::*;

pub const ID: &str = "core-089";

/// Which deaths feed it: `Friendly` its controller's (R10232006); the rest either side's but a token's, `Printed`
/// those v0.6.9l and before counted (R767000): definition-typed deaths, no cap (R4423001).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Feeds {
    Friendly,
    AnySide,
    Printed,
}

/// `factor` is the radiant text: 1 gains its stats, 2 double.
fn feed(factor: i32, feeds: Feeds) -> TriggerDef {
    let kept = feeds == Feeds::Printed;
    TriggerDef::new("corpse-eater-feed", &[GameEventType::Destroyed], move |ctx, event| {
        let GameEvent::Destroyed {
            def_id,
            attack,
            max_health,
            controller,
            ..
        } = event
        else {
            return vec![];
        };
        if feeds == Feeds::Friendly && *controller != ctx.controller {
            return vec![];
        }

        let dead = def_of(Some(&*ctx.state), def_id);
        // Only units feed it (R4423000).
        let unit = if kept {
            dead.type_ == CardType::Unit
        } else {
            is_unit_death(&*ctx.state, event)
        };
        if !unit {
            return vec![];
        }
        // R11: before #10232 a Unit token never died for this.
        if feeds != Feeds::Friendly && dead.token {
            return vec![];
        }

        // R38, R89: the stats the layers computed at death. R219: a gain is never a loss, so a unit #46
        // starved below 0 max health gives nothing (§10.4 floors attack at 0).
        let factor = param_or(&*ctx, "multiple", factor);
        let mut gained_attack = (*attack).max(0) * factor;
        let mut gained_health = (*max_health).max(0) * factor;
        // R4423001: capped at `MULTIPLIED_STAT_CAP` (the doublings R4079000 bounds); with nothing left to
        // gain it buffs nothing.
        if !kept && let Some(eater) = ctx.live_self() {
            let now = unit_view(&*ctx.state, eater);
            let attack = gained_attack.min(MULTIPLIED_STAT_CAP - now.attack).max(0);
            let health = gained_health.min(MULTIPLIED_STAT_CAP - now.max_health).max(0);
            if (attack, health) == (0, 0) && (gained_attack, gained_health) != (0, 0) {
                return vec![];
            }
            (gained_attack, gained_health) = (attack, health);
        }
        vec![buff(json_as(json!({
            "target": { "of": "self" },
            "attack": gained_attack,
            "health": gained_health,
        })))]
    })
}

const HERO_TARGET: &str = "hero-";

/// `keepSick`, as Tmack Trav's (R2521002); the hook runs for a survivor only (R2285001).
fn attack_again() -> Hook {
    hook(|ctx| {
        let Some(combat) = after_attack_of(ctx) else {
            return Vec::new();
        };
        if !combat.survived || combat.target_id.starts_with(HERO_TARGET) {
            return Vec::new();
        }
        vec![may_attack_again(json_as(json!({ "target": { "of": "self" }, "keepSick": true })))]
    })
}

pub fn script() -> CardScripts {
    grows(Feeds::Friendly)
}

fn grows(feeds: Feeds) -> CardScripts {
    let face = |factor| Script {
        hand_triggers: vec![feed(factor, feeds)],
        ..Script::default()
    };
    CardScripts {
        base: face(1),
        radiant: face(2),
    }
}

fn eater(feeds: Feeds) -> CardScripts {
    let CardScripts { base, radiant } = grows(feeds);
    let again = |face: Script| Script {
        after_attack: Some(attack_again()),
        ..face
    };
    CardScripts {
        base: again(base),
        radiant: again(radiant),
    }
}

/// R767000: before #10232.
pub fn script_before_10232() -> CardScripts {
    eater(Feeds::AnySide)
}

/// R767000: v0.6.9i and before (back to `script_v0_5_11o`'s), reading a death by the dead card's definition (R4423000).
pub fn script_v0_6_9i() -> CardScripts {
    eater(Feeds::Printed)
}

/// R767000: v0.5.11r and before: hand growth alone, no repeat attack.
pub fn script_v0_5_11o() -> CardScripts {
    grows(Feeds::Printed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const EATER: &str = "core-089"; // Corpse Eater: changed in patch v0.3.10

    const FENDER: &str = "core-001"; // Big D-fender: a Unit to attack that hits back for nothing.

    const GARY: &str = "core-004";
    const RENO: &str = "core-053";
    const STRAAZA: &str = "core-054";
    const FELINOR_TOKEN: &str = "core-t-felinor"; // Felinor Token: unit token (§7)
    const SUPPRESSIVE_AURA: &str = "core-046"; // Suppressive Aura: shrinks enemy units

    const SEED: &str = "eater-89";

    fn count_of(s: &Scenario, type_: GameEventType) -> usize {
        s.events().iter().filter(|event| event.event_type() == type_).count()
    }

    fn kinds(keywords: &[Keyword]) -> Vec<KeywordKind> {
        keywords.iter().map(|keyword| keyword.kind()).collect()
    }

    /// R767000: `run` on the card as it was before #10232: Brittle 1 (Radiant 3), no Frenzy, and its script.
    fn before_10232(run: impl FnOnce()) {
        let old = |def: &mut CardDef| {
            def.base.keywords.push(Keyword::Brittle { n: 1 });
            def.radiant.keywords.retain(|keyword| keyword.kind() != KeywordKind::Frenzy);
            def.radiant.keywords.push(Keyword::Brittle { n: 3 });
        };
        crate::under_kept_as(ID, script_before_10232(), old, run);
    }

    mod n89_corpse_eater_r10232006 {
        use super::*;

        /// `player`'s Unit of `def` is attacked by the other's Duplicating Felinors and dies; p1 holds the Eater.
        fn fed_by(player: PlayerId, def: &str, radiant: bool) -> Scenario {
            let hand = json!([{ "def": EATER, "radiant": radiant }, FILLER]);
            let victim = json!([{ "def": def, "lane": 1 }]);
            let killer = json!([{ "def": FELINORS, "lane": 1 }]);
            let mine = player == P1;
            let mut s = scenario(json!({
                "seed": SEED,
                "active": if mine { "p2" } else { "p1" },
                "p1": { "hand": hand, "field": if mine { victim.clone() } else { killer.clone() } },
                "p2": { "hand": [FILLER], "field": if mine { killer } else { victim } },
            }));
            let victim = s.unit_at(player, 1);
            s.attack(FELINORS, &victim);
            assert_eq!(count_of(&s, GameEventType::Destroyed), 1);
            s
        }

        #[test]
        fn r10232006_it_has_rush_radiant_frenzy_too_and_neither_brittle_nor_a_second_attack() {
            crate::register_all();
            let def = crate::card_def(ID);
            assert_eq!(kinds(&def.base.keywords), vec![KeywordKind::Rush]);
            assert_eq!(kinds(&def.radiant.keywords), vec![KeywordKind::Rush, KeywordKind::Frenzy]);
            let now = script();
            assert!(now.base.after_attack.is_none() && now.radiant.after_attack.is_none());
        }

        #[test]
        fn r10232006_an_enemy_units_death_feeds_it_nothing() {
            for (radiant, printed) in [(false, 2), (true, 4)] {
                let mut s = fed_by(P2, GARY, radiant);
                s.expect_stats(EATER, json!({ "attack": printed, "maxHealth": printed }));
            }
        }

        #[test]
        fn r10232006_a_friendly_unit_tokens_death_feeds_it() {
            for (radiant, printed, factor) in [(false, 2, 1), (true, 4, 2)] {
                let token = crate::card_def(FELINOR_TOKEN);
                let (attack, health) = (token.base.attack.unwrap_or(0), token.base.health.unwrap_or(0));
                let mut s = fed_by(P1, FELINOR_TOKEN, radiant);
                s.expect_stats(
                    EATER,
                    json!({ "attack": printed + factor * attack, "maxHealth": printed + factor * health }),
                );
            }
        }
    }

    mod n89_corpse_eater_base {
        use super::*;

        #[test]
        fn r89_in_hand_it_gains_an_ally_unit_s_attack_and_max_health_when_it_dies() {
            let mut s = scenario(json!({
                "seed": SEED,
                "active": "p2",
                "p1": { "hand": [EATER, FILLER], "field": [{ "def": GARY, "lane": 1 }] },
                "p2": { "hand": [FILLER], "field": [{ "def": FELINORS, "lane": 1 }] },
            }));

            s.expect_stats(EATER, json!({ "attack": 2, "maxHealth": 2 }));
            s.attack(FELINORS, GARY);

            s.expect_stats(EATER, json!({ "attack": 3, "maxHealth": 3 }));
            assert_eq!(s.card(EATER).zone.z(), ZoneName::Hand);
            s.expect_events(json!(["destroyed", "buffed"]));
        }

        #[test]
        fn r767000_before_10232_an_enemy_unit_dying_feeds_it_too() {
            before_10232(|| {
            let mut s = scenario(json!({
                "seed": SEED,
                "p1": { "hand": [EATER, FILLER], "field": [{ "def": FELINORS, "lane": 1 }] },
                "p2": { "hand": [FILLER], "field": [{ "def": GARY, "lane": 1 }] },
            }));

            s.attack(FELINORS, GARY);

            s.expect_stats(EATER, json!({ "attack": 3, "maxHealth": 3 }));
            });
        }

        #[test]
        fn r38_counts_the_dying_unit_s_current_attack_and_max_health_not_its_remaining_health() {
            let mut s = scenario(json!({
                "seed": SEED,
                "active": "p2",
                "p1": { "hand": [EATER, FILLER], "field": [{ "def": RENO, "damage": 5, "lane": 1 }] },
                "p2": { "hand": [FILLER], "field": [{ "def": STRAAZA, "lane": 1 }] },
            }));
            s.expect_stats(RENO, json!({ "attack": 4, "health": 1, "maxHealth": 6 }));

            s.attack(STRAAZA, RENO);

            // 2/2 + 4/6 (current health would give 6/3).
            s.expect_stats(EATER, json!({ "attack": 6, "maxHealth": 8 }));
        }

        #[test]
        fn r89_r10232006_of_two_deaths_in_one_state_check_the_friendly_one_feeds_it() {
            let mut s = scenario(json!({
                "seed": SEED,
                "active": "p2",
                "p1": { "hand": [EATER, FILLER], "field": [{ "def": GARY, "lane": 1 }] },
                "p2": { "hand": [FILLER], "field": [{ "def": GARY, "lane": 1 }] },
            }));

            let attacker = s.unit(P2, 1).expect("p2's Gary");
            let defender = s.unit(P1, 1).expect("p1's Gary");
            s.attack(&attacker, &defender);

            // Both 1/1s die in the same check, and the Eater eats its holder's: 2/2 + 1/1.
            s.expect_stats(EATER, json!({ "attack": 3, "maxHealth": 3 }));
        }

        #[test]
        fn r11_r767000_before_10232_a_unit_token_never_feeds_the_eater() {
            before_10232(|| {
            let mut s = scenario(json!({
                "seed": SEED,
                "active": "p2",
                "p1": { "hand": [EATER, FILLER], "field": [{ "def": FELINOR_TOKEN, "lane": 1 }] },
                "p2": { "hand": [FILLER], "field": [{ "def": FELINORS, "lane": 1 }] },
            }));
            let token = s.card(FELINOR_TOKEN).clone();

            s.attack(FELINORS, &token);

            s.expect_in_zone(&token, "gone");
            s.expect_stats(EATER, json!({ "attack": 2, "maxHealth": 2 }));
            assert_eq!(count_of(&s, GameEventType::Buffed), 0);
            });
        }

        #[test]
        fn s8_5_a_card_reaching_a_graveyard_from_a_hand_never_died_so_a_burn_does_not_count_r4() {
            let mut s = scenario(json!({
                "seed": SEED,
                // HAND_CAP is 10: the hand is already full, so the draw below is burned (§2.4, R4).
                "p1": {
                    "hand": [EATER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER],
                    "library": [GARY],
                },
                "p2": { "hand": [FILLER] },
            }));

            s.start_turn();

            s.expect_events(json!(["drawn", "burned"]));
            assert_eq!(count_of(&s, GameEventType::Destroyed), 0);
            s.expect_stats(EATER, json!({ "attack": 2, "maxHealth": 2 }));
        }

        #[test]
        fn stops_once_it_is_on_the_field_the_hand_trigger_is_not_registered_from_a_unit_zone_s10_3() {
            let mut s = scenario(json!({
                "seed": SEED,
                "p1": { "hand": [EATER, FILLER], "field": [{ "def": STRAAZA, "lane": 2 }] },
                "p2": { "hand": [FILLER], "field": [{ "def": GARY, "lane": 1 }] },
            }));

            s.play(EATER, json!({}));
            s.expect_in_zone(EATER, "field");

            s.attack(STRAAZA, GARY);

            s.expect_stats(EATER, json!({ "attack": 2, "maxHealth": 2 }));
        }

        #[test]
        fn r78_the_gain_travels_from_hand_onto_the_field_buffs_are_layer_4_on_the_instance() {
            let mut s = scenario(json!({
                "seed": SEED,
                "active": "p2",
                "p1": { "hand": [EATER, FILLER], "field": [{ "def": GARY, "lane": 1 }] },
                "p2": { "hand": [FILLER], "field": [{ "def": FELINORS, "lane": 2 }] },
            }));

            s.attack(FELINORS, GARY);
            s.expect_stats(EATER, json!({ "attack": 3, "maxHealth": 3 }));

            // Entering the field resets nothing (R78 resets a card LEAVING), so it arrives at the stats it ate.
            s.end_turn();
            s.play(EATER, json!({}));

            s.expect_in_zone(EATER, "field");
            s.expect_stats(EATER, json!({ "attack": 3, "maxHealth": 3 }));
        }
    }

    mod n89_corpse_eater_radiant {
        use super::*;

        #[test]
        fn gains_double_the_radiant_4_4_takes_twice_the_dying_unit_s_attack_and_max_health() {
            let mut s = scenario(json!({
                "seed": SEED,
                "active": "p2",
                "p1": { "hand": [{ "def": EATER, "radiant": true }, FILLER], "field": [{ "def": GARY, "lane": 1 }] },
                "p2": { "hand": [FILLER], "field": [{ "def": FELINORS, "lane": 1 }] },
            }));

            s.expect_stats(EATER, json!({ "attack": 4, "maxHealth": 4 }));
            s.attack(FELINORS, GARY);

            s.expect_stats(EATER, json!({ "attack": 6, "maxHealth": 6 }));
        }

        #[test]
        fn r38_doubles_the_current_attack_and_max_health_from_either_side() {
            let mut s = scenario(json!({
                "seed": SEED,
                "active": "p2",
                "p1": {
                    "hand": [{ "def": EATER, "radiant": true }, FILLER],
                    "field": [{ "def": RENO, "damage": 5, "lane": 1 }],
                },
                "p2": { "hand": [FILLER], "field": [{ "def": STRAAZA, "lane": 1 }] },
            }));

            s.attack(STRAAZA, RENO);

            s.expect_stats(EATER, json!({ "attack": 12, "maxHealth": 16 }));
        }

        #[test]
        fn r11_r767000_before_10232_the_radiant_face_excludes_tokens_too() {
            before_10232(|| {
            let mut s = scenario(json!({
                "seed": SEED,
                "active": "p2",
                "p1": {
                    "hand": [{ "def": EATER, "radiant": true }, FILLER],
                    "field": [{ "def": FELINOR_TOKEN, "lane": 1 }],
                },
                "p2": { "hand": [FILLER], "field": [{ "def": FELINORS, "lane": 1 }] },
            }));
            let token = s.card(FELINOR_TOKEN).clone();

            s.attack(FELINORS, &token);

            s.expect_in_zone(&token, "gone");
            s.expect_stats(EATER, json!({ "attack": 4, "maxHealth": 4 }));
            });
        }

        #[test]
        fn stops_once_on_the_field_and_prints_no_divine_shield_since_issue_4292() {
            let mut s = scenario(json!({
                "seed": SEED,
                "p1": { "hand": [{ "def": EATER, "radiant": true }, FILLER], "field": [{ "def": STRAAZA, "lane": 2 }] },
                "p2": { "hand": [FILLER], "field": [{ "def": GARY, "lane": 1 }] },
            }));

            s.play(EATER, json!({}));
            assert_eq!(kinds(&s.stats(EATER).keywords), vec![KeywordKind::Rush, KeywordKind::Frenzy]);
            assert!(s.card(EATER).granted_keywords.is_empty());

            s.attack(STRAAZA, GARY);

            s.expect_stats(EATER, json!({ "attack": 4, "maxHealth": 4 }));
        }
    }

    fn fielded(radiant: bool, enemy: &[&str]) -> Scenario {
        let enemy: Vec<Value> = enemy.iter().enumerate().map(|(at, def)| json!({ "def": def, "lane": at + 1 })).collect();
        scenario(json!({
            "seed": SEED,
            "p1": { "hand": [FILLER], "field": [{ "def": EATER, "radiant": radiant }], "library": crate::filler(4) },
            "p2": { "hand": [FILLER], "field": enemy, "library": crate::filler(4) },
        }))
    }

    fn in_hand(radiant: bool, enemy: &[&str]) -> Scenario {
        let enemy: Vec<Value> = enemy.iter().enumerate().map(|(at, def)| json!({ "def": def, "lane": at + 1 })).collect();
        scenario(json!({
            "seed": SEED,
            "p1": { "hand": [{ "def": EATER, "radiant": radiant }, FILLER], "library": crate::filler(4) },
            "p2": { "hand": [FILLER], "field": enemy, "library": crate::filler(4) },
        }))
    }

    fn offers(s: &Scenario, target: &str) -> bool {
        let eater = s.card(EATER).id.clone();
        legal_actions(s.state(), P1).iter().any(|action| {
            matches!(
                action,
                ActionBody::Attack { attacker_id, target_id, .. } if *attacker_id == eater && target_id == target
            )
        })
    }

    mod n89_corpse_eater_attacks_again_r3139004 {
        use super::*;

        /// R3139004: an attack on a Unit it survives gives another, uncapped: the Eater hits the 0/7 fender as
        /// often as it likes.
        #[test]
        fn r3139004_an_attack_on_a_unit_it_survives_frees_it_to_attack_again_with_no_cap() {
            before_10232(|| {
            for radiant in [false, true] {
                let mut s = fielded(radiant, &[FENDER, FENDER, FENDER]);
                let first = s.unit_at(P2, 1);
                let second = s.unit_at(P2, 2);
                let third = s.unit_at(P2, 3);

                s.attack(EATER, &first);
                assert!(!s.card(EATER).exertion.attacked, "radiant {radiant}: a fresh exertion after the first");
                s.attack(EATER, &second);
                assert!(!s.card(EATER).exertion.attacked, "radiant {radiant}: and after the second");
                s.attack(EATER, &third);
                assert!(!s.card(EATER).exertion.attacked, "radiant {radiant}: and after the third");
                s.attack(EATER, &first);
                assert!(!s.card(EATER).exertion.attacked, "radiant {radiant}");
            }
            });
        }

        #[test]
        fn r3139004_a_kill_also_frees_it_to_attack_again() {
            before_10232(|| {
            let mut s = fielded(true, &[GARY, GARY]);
            let (first, second) = (s.unit_at(P2, 1), s.unit_at(P2, 2));

            s.attack(EATER, &first);
            s.expect_in_zone(&first, "graveyard");
            assert!(!s.card(EATER).exertion.attacked);
            s.attack(EATER, &second);

            s.expect_in_zone(&second, "graveyard");
            assert!(!s.card(EATER).exertion.attacked);
            });
        }

        #[test]
        fn r3139004_an_attack_on_the_hero_gives_no_other() {
            before_10232(|| {
            for radiant in [false, true] {
                let mut s = fielded(radiant, &[FENDER]);

                s.attack(EATER, "hero");

                assert!(s.card(EATER).exertion.attacked, "radiant {radiant}");
                let fender = s.unit_at(P2, 1);
                assert!(!offers(&s, &fender.id), "radiant {radiant}");
                s.expect_refused(|s| s.attack(EATER, &fender));
            }
            });
        }

        /// A dead attacker runs no `after_attack` (R2285001).
        #[test]
        fn r3139004_an_eater_that_dies_in_the_combat_attacks_no_more() {
            before_10232(|| {
            let mut s = fielded(false, &[MENACE, FENDER]);

            s.attack(EATER, s.unit_at(P2, 1));

            s.expect_in_zone(EATER, "graveyard");
            });
        }

        /// The turn it arrives its Rush still allows a Unit only (§6.1): the repeat keeps its summoning sickness.
        #[test]
        fn r3139004_r2521002_on_its_summon_turn_the_extra_attack_hits_a_unit_and_never_the_hero() {
            before_10232(|| {
            for radiant in [false, true] {
                let mut s = in_hand(radiant, &[FENDER, FENDER]);
                s.play(EATER, json!({ "zone": 1 }));
                let (first, second) = (s.unit_at(P2, 1), s.unit_at(P2, 2));
                assert!(!offers(&s, "hero-p2"), "radiant {radiant}: Rush, a Unit and not the hero");

                s.attack(EATER, &first);
                assert!(!s.card(EATER).exertion.attacked, "radiant {radiant}");
                assert!(!offers(&s, "hero-p2"), "radiant {radiant}: still summoning sick");
                s.expect_refused_with(|s| s.attack(EATER, "hero"), "Rush cannot hit the hero");
                s.attack(EATER, &second);
                assert!(!s.card(EATER).exertion.attacked, "radiant {radiant}");
            }
            });
        }
    }

    mod n89_corpse_eater_brittle_r3139004 {
        use super::*;

        /// A printed Brittle starts on arrival and first ticks at t + 2 or later: Brittle 1 destroys it at its
        /// controller's next turn start (R638).
        #[test]
        fn r3139004_brittle_1_destroys_the_base_face_at_its_controllers_next_turn_start() {
            before_10232(|| {
            let mut s = in_hand(false, &[FENDER]);
            s.play(EATER, json!({ "zone": 1 }));
            s.expect_in_zone(EATER, "field");
            s.end_turn();
            s.expect_in_zone(EATER, "field");

            s.end_turn();

            assert_eq!(s.state().active, P1);
            s.expect_in_zone(EATER, "graveyard");
            });
        }

        #[test]
        fn r3139004_brittle_3_destroys_the_radiant_face_at_its_controllers_third_turn_start() {
            before_10232(|| {
            let mut s = in_hand(true, &[FENDER]);
            s.play(EATER, json!({ "zone": 1 }));
            for _ in 0..2 {
                s.end_turn();
                s.end_turn();
                assert_eq!(s.state().active, P1);
                s.expect_in_zone(EATER, "field");
            }

            s.end_turn();
            s.end_turn();

            s.expect_in_zone(EATER, "graveyard");
            });
        }
    }

    /// R767000: through v0.5.11r hand growth alone; the catalog it folds under prints no Brittle.
    #[test]
    fn r767000_the_script_kept_for_v0_5_11o_grows_in_hand_and_never_attacks_again() {
        let kept = script_v0_5_11o();
        assert!(kept.base.after_attack.is_none() && kept.radiant.after_attack.is_none());
        assert_eq!(kept.base.hand_triggers.len(), 1);
        assert_eq!(kept.radiant.hand_triggers.len(), 1);
        let next = script_before_10232();
        assert!(next.base.after_attack.is_some() && next.radiant.after_attack.is_some());
        let old = |def: &mut CardDef| {
            def.base.keywords.retain(|keyword| keyword.kind() != KeywordKind::Brittle);
            def.radiant.keywords.retain(|keyword| keyword.kind() != KeywordKind::Brittle);
        };
        crate::under_kept_as(ID, kept, old, || {
            let mut s = fielded(false, &[FENDER]);
            s.attack(EATER, s.unit_at(P2, 1));
            assert!(s.card(EATER).exertion.attacked, "no second attack");
        });
    }

    mod n89_corpse_eater_r4423000 {
        use super::*;

        const MAGIC_JAMMED: &str = "core-036";
        const HIT_JOB: &str = "core-016";

        /// A Cloaked Toe Cracker (3/4) set face-down and destroyed by Magic Jammed before it reveals; the set
        /// card's id.
        fn jammed(radiant: bool) -> (Scenario, String) {
            let mut s = scenario(json!({
                "seed": SEED,
                "p1": {
                    "hand": [{ "def": EATER, "radiant": radiant }, crate::CLOAKED_UNIT, MAGIC_JAMMED, FILLER],
                    "mana": 10,
                },
                "p2": { "hand": [FILLER] },
            }));
            let set = crate::set_cloaked(&mut s, P1, crate::CLOAKED_UNIT, 2);
            s.play(MAGIC_JAMMED, json!({ "targets": pick::id(&set) }));
            (s, set)
        }

        /// p1's set Catnip (5/5 Animated Field Trap) animates; p2's Hit Job kills it in its unit zone.
        fn hit(radiant: bool) -> (Scenario, String) {
            let mut s = scenario(json!({
                "seed": SEED,
                "active": "p2",
                "p1": {
                    "hand": [{ "def": EATER, "radiant": radiant }, FILLER],
                    "backrow": [{ "def": crate::ANIMATED_TRAP, "faceUp": false, "lane": 2 }],
                },
                "p2": { "hand": [FILLER, HIT_JOB, FILLER], "mana": 10 },
            }));
            s.play(FILLER, json!({}));
            let catnip = s.card(crate::ANIMATED_TRAP).id.clone();
            assert!(s.unit(P1, 2).is_some_and(|unit| unit.id == catnip), "Catnip animated");
            s.play(HIT_JOB, json!({ "targets": pick::id(&catnip) }));
            (s, catnip)
        }

        #[test]
        fn r4423000_a_set_cloaked_unit_destroyed_before_it_reveals_is_no_unit_death_for_it() {
            for (radiant, printed) in [(false, 2), (true, 4)] {
                let (mut s, set) = jammed(radiant);
                assert_eq!(crate::died_as_of(&s, &set), Some(CardType::FieldTrap));
                s.expect_stats(EATER, json!({ "attack": printed, "maxHealth": printed }));
                assert_eq!(count_of(&s, GameEventType::Buffed), 0);
            }
        }

        #[test]
        fn r4423000_an_animated_field_trap_killed_in_a_unit_zone_is_a_unit_death_for_it() {
            for (radiant, printed, factor) in [(false, 2, 1), (true, 4, 2)] {
                let (mut s, catnip) = hit(radiant);
                assert_eq!(crate::died_as_of(&s, &catnip), Some(CardType::Unit));
                let fed = printed + 5 * factor;
                s.expect_stats(EATER, json!({ "attack": fed, "maxHealth": fed }));
            }
        }

        /// R767000: v0.6.9l and before fed it on the set card's death, by the definition's type.
        #[test]
        fn r767000_the_script_kept_for_v0_6_9i_counts_a_set_cloaked_unit_s_death() {
            crate::under_kept(ID, script_v0_6_9i(), || {
                let (mut s, set) = jammed(false);
                let (attack, max_health) = s
                    .events()
                    .iter()
                    .find_map(|event| match event {
                        GameEvent::Destroyed {
                            instance_id,
                            attack,
                            max_health,
                            ..
                        } if *instance_id == set => Some((*attack, *max_health)),
                        _ => None,
                    })
                    .expect("the set card's destroyed");
                assert!(attack > 0 && max_health > 0, "{attack}/{max_health}");
                s.expect_stats(EATER, json!({ "attack": 2 + attack, "maxHealth": 2 + max_health }));
            });
        }
    }

    mod n89_corpse_eater_r4423001 {
        use super::*;

        const HIT_JOB: &str = "core-016";
        const BIG: &str = "stand-in (1) 600/600";

        /// p2's two Hit Jobs kill p1's two 600/600 Units, p1's Eater in hand; the Buffs of each death.
        fn two_deaths(radiant: bool) -> (Scenario, [usize; 2]) {
            let mut s = scenario(json!({
                "seed": SEED,
                "active": "p2",
                "p1": {
                    "hand": [{ "def": EATER, "radiant": radiant }, FILLER],
                    "field": [{ "def": BIG, "lane": 1 }, { "def": BIG, "lane": 2 }],
                },
                "p2": { "hand": [HIT_JOB, HIT_JOB, FILLER], "mana": 10 },
            }));
            let mut buffs = [0; 2];
            for (lane, buffed) in [1, 2].into_iter().zip(&mut buffs) {
                let big = s.unit_at(P1, lane).id.clone();
                s.play(HIT_JOB, json!({ "targets": pick::id(&big) }));
                *buffed = s.last_events_of(GameEventType::Buffed).len();
            }
            (s, buffs)
        }

        #[test]
        fn r4423001_corpse_eater_s_gain_stops_at_the_multiplied_stat_cap() {
            // The base face's 2/2 takes 600/600 and then the 397/397 left below the cap; the Radiant
            // face's 4/4 takes the 995/995 left of its doubled 1200/1200 and then gains nothing.
            for (radiant, buffs) in [(false, [1, 1]), (true, [1, 0])] {
                let (mut s, buffed) = two_deaths(radiant);
                assert_eq!(buffed, buffs, "radiant {radiant}");
                s.expect_stats(
                    EATER,
                    json!({ "attack": MULTIPLIED_STAT_CAP, "maxHealth": MULTIPLIED_STAT_CAP }),
                );
            }
        }

        #[test]
        fn r767000_the_script_kept_for_v0_6_9i_gains_past_the_cap() {
            crate::under_kept(ID, script_v0_6_9i(), || {
                let (mut s, _) = two_deaths(true);
                s.expect_stats(EATER, json!({ "attack": 2404, "maxHealth": 2404 }));
            });
        }
    }

    mod n89_corpse_eater_r219 {
        use super::*;

        #[test]
        fn r219_corpse_eater_gains_nothing_from_a_unit_suppressive_aura_starved_below_0_max_health_r38_s10_4() {
            before_10232(|| {
            let mut g = scenario(json!({
                "p1": { "hand": [EATER, SUPPRESSIVE_AURA, FILLER] },
                "p2": { "hand": [FILLER], "field": [{ "def": GARY, "lane": 1 }] }, // 1/1
            }));
            let eater = g
                .hand(Some(P1))
                .into_iter()
                .find(|card| card.def_id == EATER)
                .expect("Corpse Eater in hand");

            g.play(SUPPRESSIVE_AURA, json!({ "embiggen": true })); // paid 3, −3/−3: Gary is −2/−2 and dies at the state check (§4.5)
            g.expect_in_zone(GARY, "graveyard");
            let died = g
                .events()
                .iter()
                .find(|event| matches!(event, GameEvent::Destroyed { .. }))
                .cloned();
            assert!(matches_object(&js(&died), &json!({ "attack": 0, "maxHealth": -2 })));

            // The unit had no attack or max health to give, so the −2 max health does not shrink the Eater.
            assert_eq!(js(&g.card(&eater).buffs), json!({ "attack": 0, "health": 0 }));
            });
        }
    }
}
