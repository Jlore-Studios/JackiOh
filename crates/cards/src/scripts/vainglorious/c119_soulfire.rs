//! SPEC §8.16 VG #119 Soulfire (R5865100, R7758000, R7783001, R783012, R783013, R7760020, R81, R90, R386).
//! Flashback and Disenchant are its catalog keywords (R783012, R7760020): Disenchanting it puts it in the
//! graveyard, from which its Flashback plays it. One `damage` of `damage` (R386) to the declared target, a
//! Unit or hero on either side (R81, R90); played by its Flashback (`flashback_spent`, R783013) it deals
//! `GRAVEYARD_MULTIPLE` times that, before Spell Damage adds (R7783001).

use jackioh_engine::effects::damage;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-119";

/// "Deals double damage when cast from the Graveyard."
const GRAVEYARD_MULTIPLE: i32 = 2;

fn face() -> Script {
    Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit", "hero"] }))],
        cry: Some(hook(|ctx| {
            let from_graveyard = ctx
                .self_
                .as_ref()
                .is_some_and(|me| me.flashback_spent == Some(true));
            let printed = param(&*ctx, "damage");
            let amount = if from_graveyard {
                printed * param_or(&*ctx, "multiple", GRAVEYARD_MULTIPLE)
            } else {
                printed
            };
            vec![damage(json_as(json!({ "to": { "of": "chosen" }, "amount": amount })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(),
        radiant: face(),
    }
}

#[cfg(test)]
mod tests {
    use super::{GRAVEYARD_MULTIPLE, ID};
    use crate::testing::*;

    const DAMAGE: i32 = 2;
    const RADIANT_DAMAGE: i32 = 4;

    fn holding(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": "vg-119",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4), "mana": 6 },
            "p2": { "hand": [FILLER], "library": filler(4), "health": 30 },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn in_graveyard(s: &Scenario) -> String {
        s.pile(P1, "graveyard")
            .into_iter()
            .find(|card| card.def_id == ID)
            .map(|card| card.id)
            .expect("Soulfire in the graveyard")
    }

    fn flashback(s: &mut Scenario) {
        let id = in_graveyard(s);
        let body = json_as::<ActionBody>(json!({
            "type": "play",
            "instanceId": id,
            "targets": pick::hero(P2),
        }));
        s.act(body, P1, "play Soulfire by its Flashback");
    }

    fn twice(radiant: bool, damage: i32) {
        let mut s = holding(radiant);
        s.play(ID, pick::targets(pick::hero(P2)));
        s.expect_health(P2, 30 - damage);
        flashback(&mut s);
        s.expect_health(P2, 30 - damage - damage * GRAVEYARD_MULTIPLE);
    }

    fn disenchanted_then_flashed_back(radiant: bool, damage: i32) {
        let mut s = holding(radiant);
        let id = s.hand(P1)[0].id.clone();
        s.disenchant(id.as_str());
        s.expect_health(P2, 30);
        flashback(&mut s);
        s.expect_health(P2, 30 - damage * GRAVEYARD_MULTIPLE);
    }

    #[test]
    fn r7760020_both_faces_print_flashback_and_disenchant() {
        let def = card_def(ID);
        for face in [&def.base, &def.radiant] {
            let kinds: Vec<KeywordKind> = face.keywords.iter().map(Keyword::kind).collect();
            assert_eq!(kinds, vec![KeywordKind::Disenchant, KeywordKind::Flashback]);
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r7783001_deals_2_from_hand_and_4_by_its_flashback() {
            twice(false, DAMAGE);
        }

        #[test]
        fn r7783001_a_disenchanted_soulfire_flashes_back_for_double() {
            disenchanted_then_flashed_back(false, DAMAGE);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7783001_deals_4_from_hand_and_8_by_its_flashback() {
            twice(true, RADIANT_DAMAGE);
        }

        #[test]
        fn r7783001_a_disenchanted_radiant_soulfire_flashes_back_for_8() {
            disenchanted_then_flashed_back(true, RADIANT_DAMAGE);
        }
    }
}
