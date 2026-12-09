//! SPEC §8.15 S++ #43 CN C35 Fighter (R383, R3543002, R783000, R783002).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-043";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, scenario};

    const UNIT: &str = "stand-in (1) 2/2";
    const PRINTED: [KeywordKind; 5] = [
        KeywordKind::Evasive,
        KeywordKind::AnimatedOnYourTurn,
        KeywordKind::Rush,
        KeywordKind::Flying,
        KeywordKind::Ranged,
    ];

    fn played(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "library": filler(4) },
            "p2": { "field": [UNIT], "library": filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    fn kinds(s: &Scenario) -> Vec<KeywordKind> {
        s.stats(ID)
            .keywords
            .iter()
            .map(|keyword| keyword.kind())
            .collect()
    }

    #[test]
    fn it_is_a_field_spell_with_stats_tagged_cn() {
        let def = crate::card_def(ID);
        assert_eq!(def.type_, CardType::FieldSpell);
        assert_eq!((def.base.attack, def.base.health), (Some(4), Some(1)));
        assert!(def.tags.contains(&Tag::Cn));
    }

    mod base {
        use super::*;

        #[test]
        fn r383_played_on_your_turn_it_is_a_4_1_unit_with_evasive_rush_flying_and_ranged() {
            let mut s = played(false);
            assert!(in_units_row_or_standing(s.state(), s.card(ID)));
            s.expect_stats(ID, json!({ "attack": 4, "health": 1 }));
            let held = kinds(&s);
            for kind in PRINTED {
                assert!(held.contains(&kind), "{kind:?} in {held:?}");
            }
        }

        #[test]
        fn r783000_rush_it_attacks_an_enemy_unit_the_turn_it_is_played_and_ranged_takes_no_strike_back() {
            let mut s = played(false);
            let enemy = s.unit_at(P2, 1);
            s.attack(ID, &enemy);
            s.expect_in_zone(&enemy, "graveyard");
            s.expect_stats(ID, json!({ "health": 1 }));
        }

        #[test]
        fn rush_it_cannot_attack_the_hero_the_turn_it_is_played() {
            let mut s = played(false);
            s.expect_refused(|s| s.attack(ID, "hero"));
            s.expect_health(P2, HERO_HEALTH);
        }

        #[test]
        fn r383_on_the_opponents_turn_it_is_back_in_the_backrow_and_no_unit() {
            let mut s = played(false);
            s.end_turn();
            for lane in 1..=UNIT_ZONES {
                assert!(s.unit(P1, lane).is_none(), "lane {lane}");
            }
            let home = must(s.backrow(P1, 1), "the Fighter in its backrow zone");
            assert_eq!(home.def_id, ID);
        }

        #[test]
        fn the_base_face_has_no_divine_shield() {
            let s = played(false);
            assert!(!kinds(&s).contains(&KeywordKind::DivineShield));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn played_it_is_an_8_2_unit_with_divine_shield_besides() {
            let mut s = played(true);
            s.expect_stats(ID, json!({ "attack": 8, "health": 2 }));
            let held = kinds(&s);
            assert!(held.contains(&KeywordKind::DivineShield));
            for kind in PRINTED {
                assert!(held.contains(&kind), "{kind:?} in {held:?}");
            }
        }
    }
}
