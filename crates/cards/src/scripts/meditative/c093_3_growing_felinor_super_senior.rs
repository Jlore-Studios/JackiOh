//! M #93.3 Growing Felinor Super Senior (SPEC §8.8 row 93.3, SPEC §7, §6.1, R11, R1180, R2657000).
//! Keywords and the flag only, the end of the chain (R1180). Can't Defend (R2657000), as #65.1 Spikey
//! Pillow: `reduce.rs` refuses the switch, `legal_actions` omits it, `combat.rs` checks a switch made
//! as an effect (§6.1). No Death: a unit token vanishes on leaving the field (R11).

use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-093-3";

pub fn script() -> CardScripts {
    let base = Script {
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000: replays through v0.5.9f, where Can't Defend was the static flag `never_defense`.
pub fn script_v0_5_9f() -> CardScripts {
    crate::never_defense_kept(script(), true, true)
}

#[cfg(test)]
mod tests {
    use super::{ID, script_v0_5_9f};
    use jackioh_engine::layers::keywords_of;
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;

    const HIT_JOB: &str = "core-016"; // Hit Job: Destroy a Unit.
    const VANILLA: &str = "stand-in (1) 4/4 R12/12";

    fn game(field: Value, hits: usize) -> Scenario {
        crate::scenario(json!({
            "p1": { "field": field, "hand": vec![HIT_JOB; hits], "mana": 30 },
        }))
    }

    fn row_defs(s: &Scenario) -> Vec<Option<String>> {
        (1..=5)
            .map(|lane| s.unit(P1, lane).map(|unit| unit.def_id))
            .collect()
    }

    fn hit(s: &mut Scenario, id: &str) {
        s.play(
            HIT_JOB,
            json!({ "targets": [{ "pick": "instance", "instanceId": id }] }),
        );
    }

    mod m93_3_growing_felinor_super_senior {
        use super::*;

        #[test]
        fn is_a_1_cost_token_4_4_felinor_and_radiant_8_8_with_divine_shield_and_rush() {
            let def = crate::card_def(ID);
            assert_eq!(def.cost, CardCost::Fixed(1));
            assert!(def.token);
            assert_eq!(def.rarity, Rarity::Token);
            assert_eq!(def.printed_rarity, Some(PrintedRarity::Common));
            assert_eq!([def.base.attack, def.base.health], [Some(4), Some(4)]);
            assert_eq!([def.radiant.attack, def.radiant.health], [Some(8), Some(8)]);
            assert_eq!(def.base.keywords, vec![Keyword::CantDefend]);
            assert_eq!(def.radiant.keywords, vec![Keyword::DivineShield, Keyword::Rush, Keyword::CantDefend]);
            // R767000: the kept script carries the flag the keyword took over from.
            let scripts = script_v0_5_9f();
            assert_eq!(
                scripts.base.static_flags.and_then(|flags| flags.never_defense),
                Some(true)
            );
            assert_eq!(
                scripts.radiant.static_flags.and_then(|flags| flags.never_defense),
                Some(true)
            );
            assert!(scripts.base.death.is_none());
            assert!(scripts.radiant.death.is_none());
        }

        mod base {
            use super::*;

            #[test]
            fn s4_1_it_can_never_switch_to_defense_position() {
                let mut s = game(json!([ID, VANILLA]), 0);
                let card = s.unit_at(P1, 1);
                s.expect_stats(&card, json!({ "attack": 4, "maxHealth": 4 }));
                assert_eq!(keywords_of(s.state(), &card), vec![Keyword::CantDefend]);
                s.expect_refused_with(|s| s.switch_position(&card), "Defense Position");
                assert_eq!(s.card(&card).position.unwrap_or(Position::Atk), Position::Atk);
                // The flag is the card's alone: the Vanilla beside it still switches.
                let vanilla = s.unit_at(P1, 2);
                s.switch_position(&vanilla);
                assert_eq!(s.card(&vanilla).position, Some(Position::Def));
            }

            #[test]
            fn r1180_r11_it_vanishes_and_summons_nothing_ending_the_chain() {
                let mut s = game(json!([{ "def": ID, "lane": 3 }]), 1);
                let dying = s.unit_at(P1, 3);
                hit(&mut s, &dying.id);
                s.expect_in_zone(&dying.id, "gone");
                assert_eq!(row_defs(&s), vec![None, None, None, None, None]);
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn s4_1_the_radiant_face_cannot_switch_to_defense_either() {
                let mut s = game(json!([{ "def": ID, "radiant": true }]), 0);
                let card = s.unit_at(P1, 1);
                s.expect_stats(&card, json!({ "attack": 8, "maxHealth": 8 }));
                assert_eq!(
                    keywords_of(s.state(), &card),
                    vec![Keyword::DivineShield, Keyword::Rush, Keyword::CantDefend]
                );
                s.expect_refused_with(|s| s.switch_position(&card), "Defense Position");
            }

            #[test]
            fn r1180_it_summons_nothing_either() {
                let mut s = game(json!([{ "def": ID, "radiant": true, "lane": 3 }]), 1);
                let dying = s.unit_at(P1, 3);
                hit(&mut s, &dying.id);
                s.expect_in_zone(&dying.id, "gone");
                assert_eq!(row_defs(&s), vec![None, None, None, None, None]);
            }
        }
    }
}
