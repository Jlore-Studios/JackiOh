//! SPEC §8.16 VG #3 3-Mans Truther (R5865652, R5865010).
//! Cast on Discard (R5865010): discarded, it is cast from the graveyard into its controller's leftmost open
//! unit zone, staying there with none open (R459). The Radiant face's Rush lets it attack that turn.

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

    /// An enemy Unit the Radiant Cataclysm's Destroy leaves standing, so an attack has a Unit to aim at (it
    /// stops every hit, so the attack is read off its declaration).
    const FOE: &str = "stand-in (1) 4/4 Indestructible";

    fn discarded(radiant: bool, field: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [{ "def": CATACLYSM, "radiant": true }, { "def": super::ID, "radiant": radiant }],
                "field": field,
                "library": filler(4),
            },
            "p2": { "hand": [FILLER], "field": [FOE], "library": filler(4) },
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
            let foe = s.unit_at(P2, 1);
            assert_eq!(foe.def_id, FOE, "an enemy Unit stands to be attacked");
            assert!(s.attacks_of(&truther.id).is_empty(), "no Rush on the base face");
            let mut s = s;
            s.expect_refused(|s| s.attack(&truther, &foe));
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
            let mut s = discarded(true, json!([]));
            let truther = s.unit_at(P1, 1);
            assert_eq!((s.stats(&truther.id).attack, s.stats(&truther.id).health), (18, 18));
            assert!(s.stats(&truther.id).keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Rush));
            let foe = s.unit_at(P2, 1);
            s.attack(&truther, &foe);
            let attacks = collect_events!(s.events(), GameEvent::AttackDeclared { attacker_id, target_id, .. }
                if *attacker_id == truther.id => target_id.clone());
            assert_eq!(attacks, vec![foe.id.clone()], "it attacked the Unit the turn it was cast");
        }
    }
}
