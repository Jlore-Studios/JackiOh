//! SPEC §8.19 VG+ #8 Brim Stoner (R9663034, R9663036, R62, R3540000).
//! Cry: `smokes` Smokes placed as #7 Clove's are, never Radiant on either face. Aura (§10.4 layer 5): Frenzy to
//! its controller's Units while a Smoke lies on their side, anywhere in a pile (R9663036). End of its controller's
//! turn (R62): each Smoke on the enemy side Burns the enemy Unit in its lane, a GIGA in each lane it covers, or
//! with none there the enemy hero.

use jackioh_engine::effects::burn;
use jackioh_engine::prelude::*;

use super::t_smoke::{PLACE_STEP, place_smokes, place_step, smoke_lanes};

pub const ID: &str = "vaingloriousplus-008";

fn unit_in_lane(state: &GameState, side: PlayerId, lane: i32) -> Option<String> {
    let slot = ZoneSlot {
        player: side,
        row: Row::Units,
        lane,
    };
    let there = occupant_at(state, slot)?;
    active_units_of(state, side)
        .into_iter()
        .find(|unit| unit.id == there.id)
        .map(|unit| unit.id.clone())
}

fn burns(ctx: &EffectContext<'_>) -> Vec<Effect> {
    let enemy = opponent_of(ctx.controller);
    let amount = param(ctx, "burn");
    smoke_lanes(ctx.state, enemy)
        .into_iter()
        .map(|lane| {
            let to = match unit_in_lane(ctx.state, enemy, lane) {
                Some(id) => json!({ "of": "instance", "instanceId": id }),
                None => json!({ "of": "enemyHero" }),
            };
            burn(json_as(json!({ "to": to, "amount": amount })))
        })
        .collect()
}

fn brim_stoner() -> Script {
    Script {
        cry: Some(hook(|ctx| place_smokes(param(&*ctx, "smokes")))),
        resume: IndexMap::from([(PLACE_STEP, place_step(false))]),
        aura: Some(aura_hook(|a| {
            if smoke_lanes(a.state, a.self_.controller).is_empty() {
                return vec![];
            }
            vec![AuraEntry {
                applies: your_units(&a),
                mod_: StatMod {
                    keywords: Some(vec![Keyword::Frenzy]),
                    ..StatMod::default()
                },
            }]
        })),
        end_of_turn: Some(hook(|ctx| burns(&*ctx))),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // The faces differ in the declared `smokes` alone.
    CardScripts {
        base: brim_stoner(),
        radiant: brim_stoner(),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::scripts::vainglorious_plus::t_smoke;
    use crate::testing::*;
    use jackioh_engine::afflictions::{burn_on, hero_burn_of};

    const WALL: &str = "stand-in (1) 0/20";
    const BURN: i32 = 3;
    const BASE_SMOKES: i32 = 3;
    const RADIANT_SMOKES: i32 = 6;

    fn board(p1: Value, p2: Value) -> Scenario {
        let hand = json!({ "hand": [FILLER] });
        weapon_board("vgp-008", merged(hand.clone(), p1), merged(hand, p2))
    }

    fn smoke(lane: i32) -> Value {
        json!({ "def": t_smoke::ID, "lane": lane })
    }

    /// A Smoke over the card given before it in `lane`.
    fn smoke_over(lane: i32) -> Value {
        merged(smoke(lane), json!({ "stack": true }))
    }

    fn place_all(radiant: bool) -> i32 {
        let hand = json!([card_spec(ID, radiant), FILLER]);
        let mut s = board(json!({ "hand": hand, "mana": 10 }), json!({}));
        s.play(ID, json!({ "zone": 1 }));
        let mut placed = 0;
        while s.state().pending.is_some() {
            s.answer(json!([{ "pick": "zone", "player": "p2", "row": "backrow", "lane": placed % BACKROW_ZONES + 1 }]));
            placed += 1;
        }
        let lanes = t_smoke::smoke_lanes(s.state(), P2);
        assert_eq!(lanes.len() as i32, placed);
        assert!((1..=BACKROW_ZONES).filter_map(|lane| s.backrow(P2, lane)).all(|card| !card.radiant));
        placed
    }

    fn has_frenzy(s: &Scenario, player: PlayerId, lane: i32) -> bool {
        let unit = s.unit_at(player, lane);
        has_keyword(&s.stats(&unit).keywords, KeywordKind::Frenzy)
    }

    #[test]
    fn r9663034_it_places_three_smokes_and_radiant_six_plain_ones() {
        assert_eq!(place_all(false), BASE_SMOKES);
        assert_eq!(place_all(true), RADIANT_SMOKES);
    }

    #[test]
    fn r9663036_a_smoke_anywhere_in_a_pile_of_its_side_lends_frenzy() {
        for radiant in [false, true] {
            let mut s = board(
                json!({
                    "field": [{ "def": ID, "lane": 1, "radiant": radiant }, { "def": VANILLA, "lane": 2 }],
                    "backrow": [{ "def": MANA_WELL, "lane": 1 }, smoke_over(1)],
                }),
                json!({ "field": [{ "def": VANILLA, "lane": 1 }] }),
            );
            assert!(has_frenzy(&s, P1, 1) && has_frenzy(&s, P1, 2));
            assert!(!has_frenzy(&s, P2, 1), "its controller's Units alone");
            s.activate(t_smoke::ID, json!({}));
            assert_eq!(s.backrow(P1, 1).map(|card| card.def_id), Some(MANA_WELL.to_string()));
            assert!(has_frenzy(&s, P1, 2), "from the bottom too");
        }
    }

    #[test]
    fn a_smoke_on_the_enemy_side_alone_lends_none() {
        let s = board(
            json!({ "field": [{ "def": ID, "lane": 1 }] }),
            json!({ "backrow": [smoke(1)] }),
        );
        assert!(!has_frenzy(&s, P1, 1));
    }

    #[test]
    fn r9663036_each_enemy_smoke_burns_its_lanes_unit_or_the_hero_at_end_of_turn() {
        for radiant in [false, true] {
            let mut s = board(
                json!({ "field": [{ "def": ID, "lane": 1, "radiant": radiant }], "backrow": [smoke(5)] }),
                json!({
                    "field": [{ "def": WALL, "lane": 1 }, { "def": WALL, "lane": 3 }],
                    "backrow": [{ "def": MANA_WELL, "lane": 1 }, smoke_over(1), smoke_over(1), smoke(2)],
                }),
            );
            let burned = s.unit_at(P2, 1).id;
            let spared = s.unit_at(P2, 3).id;
            s.end_turn();
            assert_eq!(burn_on(s.card(burned.as_str())), 2 * BURN, "two Smokes in lane 1");
            assert_eq!(burn_on(s.card(spared.as_str())), 0, "no Smoke in lane 3");
            assert_eq!(hero_burn_of(s.state(), P2), BURN, "lane 2 has no Unit");
            assert_eq!(hero_burn_of(s.state(), P1), 0, "its own side's Smoke burns nothing");
        }
    }

    #[test]
    fn its_opponents_end_of_turn_burns_nothing() {
        let mut s = board(
            json!({ "field": [{ "def": ID, "lane": 1 }] }),
            json!({ "field": [{ "def": WALL, "lane": 1 }] }),
        );
        s.end_turn();
        let wall = s.unit_at(P2, 1).id;
        s.end_turn();
        assert_eq!(burn_on(s.card(wall.as_str())), 0);
    }
}
