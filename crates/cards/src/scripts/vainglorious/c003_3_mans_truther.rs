//! SPEC §8.16 VG #3 3-Mans Truther (R5865652, R5865010).
//! Cast on Discard (`StaticFlags.cast_on_discard`, R5865010): discarded, it is cast from its graveyard into
//! its controller's leftmost open unit zone, and with none open it stays there (R459). Its stats and the
//! Radiant face's Rush are catalog data, so the Rush lets it attack the turn it is cast (§6.1).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-003";

pub fn script() -> CardScripts {
    let base = Script {
        static_flags: Some(StaticFlags {
            cast_on_discard: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    // Same script: the Radiant face's stats and Rush are catalog data.
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    /// VG #1 Cataclysm Black: destroys Units, then discards its caster's hand.
    const CATACLYSM: &str = "vainglorious-001";
    const BODY: &str = "stand-in (1) 1/1";

    fn discarded(radiant: bool, field: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [{ "def": CATACLYSM, "radiant": true }, { "def": super::ID, "radiant": radiant }],
                "field": field,
                "library": filler(4),
            },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.play(CATACLYSM, json!({}));
        s
    }

    mod base {
        use super::*;

        #[test]
        fn r5865652_discarded_it_is_cast_into_the_leftmost_open_unit_zone() {
            let s = discarded(false, json!([BODY]));
            let truther = s.unit_at(P1, 2);
            assert_eq!(truther.def_id, super::super::ID);
            assert_eq!((s.stats(&truther.id).attack, s.stats(&truther.id).health), (9, 9));
            assert!(s.attacks_of(&truther.id).is_empty(), "no Rush on the base face");
        }

        #[test]
        fn r5865652_with_no_open_unit_zone_it_stays_in_the_graveyard() {
            let s = discarded(false, json!([BODY, BODY, BODY, BODY, BODY]));
            assert_eq!(s.card(super::super::ID).zone.z(), ZoneName::Graveyard);
        }

        #[test]
        fn r5865652_played_from_the_hand_it_is_a_plain_unit() {
            let mut s = scenario(json!({
                "p1": { "hand": [super::super::ID], "library": filler(4) },
                "p2": { "hand": [FILLER], "library": filler(4) },
            }));
            s.play(super::super::ID, json!({ "zone": 3 }));
            assert_eq!(s.unit_at(P1, 3).def_id, super::super::ID);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865652_cast_on_discard_its_rush_lets_it_attack_a_unit_that_turn() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [{ "def": CATACLYSM, "radiant": true }, { "def": super::super::ID, "radiant": true }],
                    "library": filler(4),
                },
                "p2": { "hand": [FILLER], "field": [], "library": filler(4) },
            }));
            s.play(CATACLYSM, json!({}));
            let truther = s.unit_at(P1, 1);
            assert_eq!((s.stats(&truther.id).attack, s.stats(&truther.id).health), (18, 18));
            assert!(s.stats(&truther.id).keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Rush));
        }
    }
}
