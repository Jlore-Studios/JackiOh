//! Meditative #52 Economic Anxiety (SPEC §8.8 row 52, MD-D4, R1120, R195, R5113000, R1121, R940, R767000,
//! R10226000).
//! A combat-only attack modifier, not an aura layer. Tags are printed (`def_of(..).tags`), so granted tags never
//! count; an Untagged Unit shares nothing, so it qualifies on both sides (M10).

use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-052";

fn economic_anxiety(yours_only: bool, poisonous: bool) -> Script {
    Script {
        attack_mods: Some(attack_mod_hook(move |args| {
            if yours_only && args.attacker.controller != args.self_.controller {
                return AttackMod::default();
            }
            // MD-B1, R940: M #25 is immune to it, an untagged attacker included; the view's `conditionTargets`
            // reads this same hook.
            if immune_to_tribal_hate(args.state, args.defender) {
                return AttackMod::default();
            }
            let attacker_tags = &def_of(Some(args.state), &args.attacker.def_id).tags;
            let defender_tags = &def_of(Some(args.state), &args.defender.def_id).tags;
            if attacker_tags.iter().any(|tag| defender_tags.contains(tag)) {
                return AttackMod::default();
            }
            AttackMod {
                attack: param(&args, "bonus"),
                poisonous,
            }
        })),
        ..Script::default()
    }
}

pub fn base() -> Script {
    economic_anxiety(true, false)
}

pub fn radiant() -> Script {
    economic_anxiety(true, true)
}

pub fn script() -> CardScripts {
    CardScripts {
        base: base(),
        radiant: radiant(),
    }
}

/// R767000: before #10232 the base face reached both players' Units.
pub fn script_before_10232() -> CardScripts {
    CardScripts {
        base: economic_anxiety(false, false),
        radiant: radiant(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    /// Felinor 3/4, Human 4/4, big Felinor 3/10, an untagged 1/1.
    const FELINOR: &str = "core-012";
    const VANILLA: &str = "core-008";
    const BIG: &str = "core-043";
    const PLAIN: &str = "stand-in (1) 1/1";
    /// #7 Jewelosco Scarab 1/1 and #32 Prem Panther, both Beasts.
    const SCARAB: &str = "core-007";
    const PANTHER: &str = "core-032";
    /// M #25 Blue-Eyes White Felinor, 12/9: immune to tribal tag hate.
    const WHITE_FELINOR: &str = "meditative-025";
    /// C #61 Plague Bringer Goliath 7/7 Plague, Trample; an untagged 3/4 with Cleave.
    const GOLIATH: &str = "classic-061";
    const CLEAVER: &str = "stand-in (2) 3/4 Rush, Cleave, Lifesteal R6/8 Charge, Cleave, Lifesteal";

    /// `SideSetup.backrow` takes no `radiant` flag: flip the instance directly.
    fn make_radiant(s: &mut Scenario, card: &str) {
        let id = s.card(card).id.clone();
        match find_instance_mut(s.state_mut(), &id) {
            Some(instance) => instance.radiant = true,
            None => panic!("no instance {id}"),
        }
    }

    fn anxiety_game() -> Scenario {
        scenario(json!({
            "p1": { "field": [FELINOR, PLAIN], "backrow": [ID] },
            "p2": { "field": [VANILLA, BIG] },
        }))
    }

    /// R940's game: a Human and an untagged 1/1 facing M #25 (lane 1) and a big Felinor (lane 2); neither attacker
    /// shares a tag with either.
    fn white_felinor_game(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "field": [VANILLA, PLAIN], "backrow": [ID] },
            "p2": { "field": [WHITE_FELINOR, BIG] },
        }));
        if radiant {
            make_radiant(&mut s, ID);
        }
        s
    }

    /// The yellow on `attacker` in its controller's view (`conditionTargets`, R1121).
    fn yellow(s: &Scenario, attacker: &str) -> Vec<String> {
        let view = s.view(P1);
        let unit = view
            .you
            .units
            .iter()
            .flatten()
            .find(|unit| unit.instance_id == attacker);
        unit.and_then(|unit| unit.condition_targets.clone())
            .unwrap_or_default()
    }

    fn shown(s: &Scenario, card: &str) -> i32 {
        s.stats(card).attack
    }

    /// What `source`'s last hit on `target` dealt, from its `damage` event.
    fn dealt(s: &Scenario, source: &str, target: &str) -> Option<i32> {
        s.last_events().iter().find_map(|event| match event {
            GameEvent::Damage {
                source_id,
                target_id,
                amount,
                ..
            } if source_id.as_deref() == Some(source) && target_id == target => Some(*amount),
            _ => None,
        })
    }

    #[test]
    fn unshared_tags_bonus() {
        let mut s = anxiety_game();
        let attacker = s.unit(P1, 1).unwrap().id;
        let victim = s.unit(P2, 1).unwrap().id;
        assert_eq!(shown(&s, &attacker), 3);
        s.attack(&attacker, &victim);
        assert_eq!(dealt(&s, &attacker, &victim), Some(6));
        s.expect_in_zone(&victim, "graveyard");
        assert_eq!(dealt(&s, &victim, &attacker), Some(4));
    }

    /// R5113000: an Immutable attacker takes no other card's combat bonus, as no aura, though it shares no tag
    /// with its target.
    #[test]
    fn r5113000_an_immutable_attacker_gets_no_bonus() {
        const IMMUTABLE: &str = "stand-in (1) 3/5 Immutable";
        let mut s = scenario(json!({
            "p1": { "field": [IMMUTABLE, PLAIN], "backrow": [ID] },
            "p2": { "field": [VANILLA, BIG] },
        }));
        let wall = s.unit(P1, 1).unwrap().id;
        let victim = s.unit(P2, 1).unwrap().id;
        s.attack(&wall, &victim);
        assert_eq!(dealt(&s, &wall, &victim), Some(3));
    }

    #[test]
    fn r1120_trample_excess_carries_the_bonus() {
        let mut s = scenario(json!({
            "p1": { "field": [GOLIATH], "backrow": [ID] },
            "p2": { "field": [VANILLA] },
        }));
        let goliath = s.unit(P1, 1).unwrap().id;
        let victim = s.unit(P2, 1).unwrap().id;
        s.attack(&goliath, &victim);
        // 7 + 3 into a 4/4 Human: 6 tramples over to the hero, not 3.
        s.expect_in_zone(&victim, "graveyard");
        assert_eq!(dealt(&s, &goliath, "hero-p2"), Some(6));
    }

    #[test]
    fn r1120_a_cleave_splash_carries_the_bonus() {
        let mut s = scenario(json!({
            "p1": { "field": [{ "def": CLEAVER, "lane": 2 }], "backrow": [ID] },
            "p2": { "field": [{ "def": BIG, "lane": 1 }, { "def": VANILLA, "lane": 2 }] },
        }));
        let cleaver = s.unit(P1, 2).unwrap().id;
        let victim = s.unit(P2, 2).unwrap().id;
        let beside = s.unit(P2, 1).unwrap().id;
        s.attack(&cleaver, &victim);
        assert_eq!(dealt(&s, &cleaver, &victim), Some(6));
        assert_eq!(dealt(&s, &cleaver, &beside), Some(6));
    }

    #[test]
    fn r1120_neither_face_bonuses_the_opponents_units() {
        let hit = |radiant: bool| {
            let mut s = anxiety_game();
            if radiant {
                make_radiant(&mut s, ID);
            }
            s.end_turn();
            let vanilla = s.unit(P2, 1).unwrap().id;
            let ours = s.unit(P1, 1).unwrap().id;
            s.attack(&vanilla, &ours);
            dealt(&s, &vanilla, &ours)
        };
        assert_eq!([false, true].map(hit), [Some(4); 2]);
        crate::register_all();
        crate::under_kept(ID, script_before_10232(), || {
            assert_eq!(hit(false), Some(7), "R767000: the base face's reached them");
        });
    }

    #[test]
    fn r1120_an_attack_on_a_hero_gets_nothing() {
        let mut s = anxiety_game();
        let felinor = s.unit(P1, 1).unwrap().id;
        s.attack(&felinor, "hero");
        s.expect_health(P2, 30 - 3);
    }

    #[test]
    fn r1120_the_displayed_attack_never_changes() {
        crate::register_all();
        // A big Felinor (3/10) into a Human 4/4: it survives the strike back.
        let mut s = scenario(json!({
            "p1": { "field": [BIG], "backrow": [ID] },
            "p2": { "field": [VANILLA] },
        }));
        let felinor = s.unit(P1, 1).unwrap().id;
        let unit_attack = |s: &Scenario, id: &str| {
            s.view(P1)
                .you
                .units
                .iter()
                .flatten()
                .find(|unit| unit.instance_id == id)
                .map(|unit| unit.attack)
        };
        assert_eq!(shown(&s, &felinor), 3);
        assert_eq!(unit_attack(&s, &felinor), Some(3));
        let foe = s.unit(P2, 1).unwrap().id;
        s.attack(&felinor, &foe);
        assert_eq!(dealt(&s, &felinor, &foe), Some(6));
        assert_eq!(shown(&s, &felinor), 3);
        assert_eq!(unit_attack(&s, &felinor), Some(3));
    }

    #[test]
    fn r1121_condition_targets_are_on_the_viewers_own_attackers_in_their_main_phase() {
        let mut s = anxiety_game();
        let felinor = s.unit(P1, 1).unwrap().id;
        let plain = s.unit(P1, 2).unwrap().id;
        let vanilla = s.unit(P2, 1).unwrap().id;
        let big = s.unit(P2, 2).unwrap().id;
        // The Felinor shares Felinor with the big one: only the Human qualifies; the untagged 1/1 qualifies
        // against both.
        assert_eq!(yellow(&s, &felinor), vec![vanilla.clone()]);
        assert_eq!(yellow(&s, &plain), vec![vanilla.clone(), big.clone()]);
        // Never on enemy Units, in either seat's view, on p1's turn.
        let theirs = s.view(P1);
        assert!(
            theirs
                .opponent
                .units
                .iter()
                .flatten()
                .all(|unit| unit.condition_targets.is_none())
        );
        let foe = s.view(P2);
        assert!(
            foe.you
                .units
                .iter()
                .flatten()
                .all(|unit| unit.condition_targets.is_none())
        );
        s.end_turn();
        assert!(yellow(&s, &felinor).is_empty());
    }

    #[test]
    fn shared_tag_no_bonus() {
        let mut s = anxiety_game();
        let foe = s.unit(P2, 2).unwrap().id;
        s.attack(&s.unit(P1, 1).unwrap().id, &foe);
        assert_eq!(s.card(&foe).damage, 3);
        s.expect_in_zone(&foe, "field");
    }

    /// R10226000: Beast is a tag like any other here: two Beasts share it, a Beast and a Human do not.
    #[test]
    fn r10226000_two_beasts_share_a_tag() {
        let mut s = scenario(json!({
            "p1": { "field": [SCARAB], "backrow": [ID] },
            "p2": { "field": [PANTHER, VANILLA] },
        }));
        let scarab = s.unit(P1, 1).unwrap().id;
        let panther = s.unit(P2, 1).unwrap().id;
        let vanilla = s.unit(P2, 2).unwrap().id;
        assert_eq!(yellow(&s, &scarab), vec![vanilla]);
        s.attack(&scarab, &panther);
        assert_eq!(dealt(&s, &scarab, &panther), Some(1));
    }

    #[test]
    fn untagged_qualifies() {
        let mut s = anxiety_game();
        let plain = s.unit(P1, 2).unwrap().id;
        let foe = s.unit(P2, 1).unwrap().id;
        s.attack(&plain, &foe);
        assert_eq!(dealt(&s, &plain, &foe), Some(4));
        s.expect_in_zone(&foe, "graveyard");
    }

    #[test]
    fn radiant_yours_only_poisonous() {
        let mut s = anxiety_game();
        make_radiant(&mut s, ID);
        // The opponent's attacker gets nothing from the Radiant face: it deals its printed 4.
        s.end_turn();
        let vanilla = s.unit(P2, 1).unwrap().id;
        let ours = s.unit(P1, 1).unwrap().id;
        s.attack(&vanilla, &ours);
        assert_eq!(dealt(&s, &vanilla, &ours), Some(4));
        // Ours gets the bonus and the Poisonous mark with it: the 1/1's 1 + 3 destroys a 3/10.
        s.end_turn();
        let plain = s.unit(P1, 2).unwrap().id;
        let big_foe = s.unit(P2, 2).unwrap().id;
        s.attack(&plain, &big_foe);
        assert_eq!(dealt(&s, &plain, &big_foe), Some(4));
        s.expect_in_zone(&big_foe, "graveyard");
    }

    #[test]
    fn r940_no_bonus_against_white_felinor() {
        let mut s = white_felinor_game(false);
        let vanilla = s.unit(P1, 1).unwrap().id;
        let plain = s.unit(P1, 2).unwrap().id;
        let white = s.unit(P2, 1).unwrap().id;
        let big = s.unit(P2, 2).unwrap().id;
        assert_eq!(yellow(&s, &vanilla), vec![big.clone()]);
        assert_eq!(yellow(&s, &plain), vec![big.clone()]);
        s.attack(&vanilla, &white);
        assert_eq!(dealt(&s, &vanilla, &white), Some(4));
        s.attack(&plain, &white);
        assert_eq!(dealt(&s, &plain, &white), Some(1));
        assert_eq!(s.card(&white).damage, 5);
        let mut s = white_felinor_game(false);
        let (vanilla, big) = (s.unit(P1, 1).unwrap().id, s.unit(P2, 2).unwrap().id);
        s.attack(&vanilla, &big);
        assert_eq!(dealt(&s, &vanilla, &big), Some(7));
    }

    #[test]
    fn r940_radiant_no_bonus_nor_poisonous_against_white_felinor() {
        let mut s = white_felinor_game(true);
        let vanilla = s.unit(P1, 1).unwrap().id;
        let white = s.unit(P2, 1).unwrap().id;
        let big = s.unit(P2, 2).unwrap().id;
        assert_eq!(yellow(&s, &vanilla), vec![big.clone()]);
        // Into M #25: the printed 4 and no Poisonous, so the 12/9 stands.
        s.attack(&vanilla, &white);
        assert_eq!(dealt(&s, &vanilla, &white), Some(4));
        s.expect_in_zone(&white, "field");
        assert_eq!(s.card(&white).damage, 4);
        // The same Human into the big Felinor: 4 + 3 and Poisonous, which destroys the 3/10.
        let mut s = white_felinor_game(true);
        let (vanilla, big) = (s.unit(P1, 1).unwrap().id, s.unit(P2, 2).unwrap().id);
        s.attack(&vanilla, &big);
        assert_eq!(dealt(&s, &vanilla, &big), Some(7));
        s.expect_in_zone(&big, "graveyard");
    }

    #[test]
    fn bonus_tunes() {
        let mut s = anxiety_game();
        set_param(s.card_mut(ID), "bonus", 1);
        let plain = s.unit(P1, 2).unwrap().id;
        let foe = s.unit(P2, 2).unwrap().id;
        s.attack(&plain, &foe);
        assert_eq!(dealt(&s, &plain, &foe), Some(2));
        assert_eq!(s.card(&foe).damage, 2);
    }
}
