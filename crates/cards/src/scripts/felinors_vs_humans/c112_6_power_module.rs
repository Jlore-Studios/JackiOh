//! FvH #112.6 Power Module (SPEC §8.14 row 112.6; R62, R4079000, §10.4).
//! A `start_of_turn` hook (its controller's, R62): a permanent `buff` of its own Attack by its Attack now,
//! read through the layers (§10.4), as IA #202's base shape, capped so it never passes
//! `MULTIPLIED_STAT_CAP` (R4079000). Fused, "this" is the fused card.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-112-6";

pub fn script() -> CardScripts {
    let base = Script {
        start_of_turn: Some(hook(|ctx| {
            let Some(me) = ctx.live_self() else {
                return vec![];
            };
            let attack = unit_view(ctx.state, me).attack.max(0);
            let gain = attack.min(MULTIPLIED_STAT_CAP - attack).max(0);
            if gain == 0 {
                return vec![];
            }
            vec![buff(json_as(json!({ "target": { "of": "self" }, "attack": gain })))]
        })),
        ..Script::default()
    };
    // Same script: the Radiant face's 2/6 is catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;
    use crate::scripts::felinors_vs_humans::c112_jilliax_deluxe::tests::fused_with;

    /// FvH #112.4 Starpiece Module, the other module fused in.
    const STARPIECE: &str = "felinorsvshumans-112-4";

    fn doubled(radiant: bool) -> (i32, i32) {
        let mut s = scenario(json!({
            "p1": { "field": [{ "def": ID, "lane": 1, "radiant": radiant }], "hand": ["core-005"], "library": filler(4) },
            "p2": { "hand": ["core-005"], "library": filler(4) },
        }));
        s.end_turn();
        s.end_turn();
        let view = unit_view(s.state(), &s.unit_at(P1, 1));
        (view.attack, view.health)
    }

    /// Fused into FvH #112 Jilliax Deluxe for X 2 beside Starpiece Module, "this" is the fused card: its
    /// Attack doubles at the start of your next turn.
    fn fused_it_doubles_the_fused_card_s_attack(radiant: bool, attack: i32) {
        let mut s = fused_with(&format!("power-fused-{radiant}"), radiant, 2, ID, STARPIECE);
        let fused = s.unit_at(P1, 1);
        assert_eq!(
            unit_view(s.state(), &fused).attack,
            attack,
            "Jilliax, Power and Starpiece summed"
        );
        s.end_turn();
        assert_eq!(
            unit_view(s.state(), s.card(&fused)).attack,
            attack,
            "not at the opponent's start of turn"
        );
        s.end_turn();
        assert_eq!(
            unit_view(s.state(), s.card(&fused)).attack,
            2 * attack,
            "doubled at yours"
        );
    }

    #[test]
    fn r62_fused_into_jilliax_the_base_face_doubles_the_fused_card_s_attack() {
        // 0/1 + Power 1/3 + Starpiece 2/2.
        fused_it_doubles_the_fused_card_s_attack(false, 3);
    }

    #[test]
    fn r62_fused_into_jilliax_the_radiant_face_doubles_the_fused_card_s_attack() {
        // 0/1 + Radiant Power 2/6 + Radiant Starpiece 6/6.
        fused_it_doubles_the_fused_card_s_attack(true, 8);
    }

    #[test]
    fn its_card_declares_no_numbers() {
        crate::register_all();
        assert!(card_def(ID).params.is_none());
    }

    #[test]
    fn r62_the_base_face_doubles_its_attack_at_the_start_of_your_turn() {
        assert_eq!(doubled(false), (2, 3));
    }

    #[test]
    fn r62_the_radiant_face_doubles_its_attack_at_the_start_of_your_turn() {
        assert_eq!(doubled(true), (4, 6));
    }
}
