//! SPEC §8.19 VG+ #7 Clove (R9663034, R1, R64).
//! Ranged, Flashback and the Radiant face's Lifesteal are catalog keywords. Cry: `smokes` Smokes (`t_smoke`), of
//! this face, placed one at a time by its controller's pick among the backrow zones of either side that take a
//! Stack card. A Smoke on the enemy side is the enemy's.

use jackioh_engine::prelude::*;

use super::t_smoke::{PLACE_STEP, place_smokes, place_step};

pub const ID: &str = "vaingloriousplus-007";

fn clove(radiant: bool) -> Script {
    Script {
        cry: Some(hook(|ctx| place_smokes(param(&*ctx, "smokes")))),
        resume: IndexMap::from([(PLACE_STEP, place_step(radiant))]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: clove(false),
        radiant: clove(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::scripts::vainglorious_plus::t_smoke;
    use crate::testing::*;
    use jackioh_engine::zones::lock_zone;

    const SMOKES: usize = 2;

    fn board(radiant: bool, own: Value, enemy: Value) -> Scenario {
        let own = merged(json!({ "hand": [card_spec(ID, radiant), FILLER], "mana": 10 }), own);
        weapon_board("vgp-007", own, enemy)
    }

    fn zone(player: &str, lane: i32) -> Value {
        json!([{ "pick": "zone", "player": player, "row": "backrow", "lane": lane }])
    }

    fn offered(s: &Scenario) -> usize {
        s.state().pending.as_ref().map_or(0, |pending| pending.options.len())
    }

    #[test]
    fn r9663034_it_places_two_smokes_one_prompt_each_on_either_side() {
        let mut s = board(false, json!({}), json!({}));
        s.play(ID, json!({ "zone": 1 }));
        assert_eq!(offered(&s), 2 * BACKROW_ZONES as usize);
        s.answer(zone("p2", 3));
        s.answer(zone("p1", 2));
        assert_no_prompt(&s);
        let theirs = s.backrow(P2, 3).expect("the enemy side's Smoke");
        assert_eq!(theirs.def_id, t_smoke::ID);
        assert_eq!((theirs.controller, theirs.owner, theirs.radiant), (P2, P2, false));
        let ours = s.backrow(P1, 2).expect("our Smoke");
        assert_eq!((ours.controller, ours.owner), (P1, P1));
        assert_eq!(s.card(ID).zone.z(), ZoneName::Field);
    }

    #[test]
    fn r9663034_radiant_places_radiant_smokes() {
        let mut s = board(true, json!({}), json!({}));
        s.play(ID, json!({ "zone": 1 }));
        for lane in [1, 2] {
            s.answer(zone("p2", lane));
        }
        let radiant = (1..=2).filter(|lane| s.backrow(P2, *lane).is_some_and(|card| card.radiant));
        assert_eq!(radiant.count(), SMOKES);
    }

    #[test]
    fn r9663034_an_occupied_zone_takes_one_and_is_covered() {
        let mut s = board(false, json!({}), json!({ "backrow": [{ "def": MANA_WELL, "lane": 1 }] }));
        s.play(ID, json!({ "zone": 1 }));
        s.answer(zone("p2", 1));
        s.answer(zone("p2", 1));
        assert_eq!(s.backrow(P2, 1).map(|card| card.def_id), Some(t_smoke::ID.to_string()));
        assert_eq!(t_smoke::smoke_lanes(s.state(), P2), vec![1, 1]);
        s.expect_in_zone(MANA_WELL, "field");
    }

    #[test]
    fn r9663034_a_locked_zone_is_not_offered() {
        let mut s = board(false, json!({}), json!({}));
        let locked = ZoneSlot {
            player: P2,
            row: Row::Backrow,
            lane: 4,
        };
        lock_zone(s.state_mut(), locked);
        s.play(ID, json!({ "zone": 1 }));
        assert_eq!(offered(&s), 2 * BACKROW_ZONES as usize - 1);
        s.expect_refused(|s| s.answer(zone("p2", 4)));
    }

    #[test]
    fn r9663034_with_every_zone_locked_it_places_none() {
        let mut s = board(false, json!({}), json!({}));
        for player in [P1, P2] {
            for lane in 1..=BACKROW_ZONES {
                let slot = ZoneSlot {
                    player,
                    row: Row::Backrow,
                    lane,
                };
                lock_zone(s.state_mut(), slot);
            }
        }
        s.play(ID, json!({ "zone": 1 }));
        assert_no_prompt(&s);
        assert_eq!(s.unit_at(P1, 1).def_id, ID);
    }
}
