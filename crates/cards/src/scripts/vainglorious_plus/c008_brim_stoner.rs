//! SPEC §8.19 VG+ #8 Brim Stoner (R9663034, R10742011, R10343024, R3540000).
//! Cry: `smokes` Smokes placed as #7 Clove's are, never Radiant on either face. Aura: a Unit in a Two-Man pair
//! with a Smoke has Frenzy if it is its controller's (§10.4 layer 5), and holds `burn` Burn if it is an enemy
//! (`burns_duos_of`, R10343024), given again after each trigger.
//! `script_before_10343` keeps the Aura and the End of turn that read every Smoke on a side (R9663036, R62) for
//! replays (R767000), and `script_before_10742` the Smokes placed with no pick of how they enter (R10742011).

use jackioh_engine::effects::burn;
use jackioh_engine::prelude::*;
use jackioh_engine::zones::paired_with;

use super::t_smoke::{self, ASKS_WAY_IN, EARLIER_WAY_IN, PLACE_STEP, place_smokes, place_step, smoke_lanes};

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

fn brim_stoner(asks_way_in: bool) -> Script {
    Script {
        cry: Some(hook(|ctx| place_smokes(param(&*ctx, "smokes")))),
        resume: IndexMap::from([(PLACE_STEP, place_step(false, asks_way_in))]),
        static_flags: Some(StaticFlags {
            burns_duos_of: Some(t_smoke::ID.to_string()),
            ..StaticFlags::default()
        }),
        aura: Some(aura_hook(|a| {
            let (state, yours) = (a.state, your_units(&a));
            vec![AuraEntry {
                applies: Box::new(move |card: &CardInstance| yours(card) && paired_with(state, card, t_smoke::ID)),
                mod_: StatMod {
                    keywords: Some(vec![Keyword::Frenzy]),
                    ..StatMod::default()
                },
            }]
        })),
        ..Script::default()
    }
}

fn earlier_brim_stoner() -> Script {
    Script {
        static_flags: None,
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
        ..brim_stoner(EARLIER_WAY_IN)
    }
}

/// The faces differ in the declared `smokes` alone.
fn both(face: Script) -> CardScripts {
    CardScripts {
        base: face.clone(),
        radiant: face,
    }
}

pub fn script() -> CardScripts {
    both(brim_stoner(ASKS_WAY_IN))
}

/// R767000: before #10742.
pub fn script_before_10742() -> CardScripts {
    both(brim_stoner(EARLIER_WAY_IN))
}

/// R767000: before #10343.
pub fn script_before_10343() -> CardScripts {
    both(earlier_brim_stoner())
}

#[cfg(test)]
mod tests {
    use super::{ID, script_before_10343};
    use crate::scripts::vainglorious_plus::t_smoke;
    use crate::testing::*;
    use crate::under_kept;
    use jackioh_engine::afflictions::{burn_on, hero_burn_of};
    use jackioh_engine::zones::rears_at;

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

    /// p1's Brim Stoner played into lane 1, a Smoke on p1's lane 2 and p2's lane 1, any others on backrow zones.
    fn smoked(radiant: bool) -> Scenario {
        let mut s = board(
            json!({
                "hand": [card_spec(ID, radiant), FILLER],
                "mana": 10,
                "field": [{ "def": VANILLA, "lane": 2 }, { "def": VANILLA, "lane": 3 }],
            }),
            json!({ "field": [{ "def": WALL, "lane": 1 }, { "def": WALL, "lane": 2 }] }),
        );
        s.play(ID, json!({ "zone": 1 }));
        for (player, lane) in [(P1, 2), (P2, 1)] {
            s.answer(json!([{ "pick": "zone", "player": player, "row": "units", "lane": lane }]));
            // R10742011: beside the Unit there, not on it.
            s.answer(json!([{ "pick": "mode", "option": "left" }]));
        }
        let mut lane = 1;
        while s.state().pending.is_some() {
            s.answer(json!([{ "pick": "zone", "player": "p2", "row": "backrow", "lane": lane }]));
            lane += 1;
        }
        s
    }

    /// The Unit behind the Smoke in `lane`.
    fn behind(s: &Scenario, player: PlayerId, lane: i32) -> CardInstance {
        let slot = ZoneSlot { player, row: Row::Units, lane };
        assert_eq!(s.unit(player, lane).map(|front| front.def_id), Some(t_smoke::ID.to_string()));
        rears_at(s.state(), slot).first().expect("a Unit behind the Smoke").clone()
    }

    #[test]
    fn r10343024_a_smoke_gives_its_partner_frenzy_if_yours_and_burn_if_the_enemys() {
        for radiant in [false, true] {
            let s = smoked(radiant);
            let (ours, theirs) = (behind(&s, P1, 2), behind(&s, P2, 1));
            let frenzy = |card: &CardInstance| has_keyword(&s.stats(card).keywords, KeywordKind::Frenzy);
            assert!(frenzy(&ours) && !frenzy(&theirs), "radiant {radiant}");
            assert!(!has_frenzy(&s, P1, 3), "radiant {radiant}: no Smoke, no Frenzy");
            assert_eq!((burn_on(&ours), burn_on(&theirs)), (0, BURN), "radiant {radiant}");
            assert_eq!(burn_on(&s.unit_at(P2, 2)), 0, "radiant {radiant}: no Smoke, no Burn");
        }
    }

    #[test]
    fn r10343024_the_burn_comes_back_after_it_triggers() {
        let mut s = smoked(false);
        s.end_turn();
        s.end_turn();
        let wall = behind(&s, P2, 1);
        assert_eq!((wall.damage, burn_on(&wall)), (BURN, BURN));
    }

    #[test]
    fn r9663036_the_kept_script_lends_its_side_frenzy_and_burns_each_smokes_lane() {
        under_kept(ID, script_before_10343(), || {
            let mut s = board(
                json!({ "field": [{ "def": ID, "lane": 1 }, { "def": VANILLA, "lane": 2 }], "backrow": [{ "def": MANA_WELL, "lane": 1 }, smoke_over(1)] }),
                json!({
                    "field": [{ "def": WALL, "lane": 1 }, { "def": WALL, "lane": 3 }],
                    "backrow": [{ "def": MANA_WELL, "lane": 1 }, smoke_over(1), smoke_over(1), smoke(2)],
                }),
            );
            assert!(has_frenzy(&s, P1, 1) && has_frenzy(&s, P1, 2));
            assert!(!has_frenzy(&s, P2, 1), "its controller's Units alone");
            let burned = s.unit_at(P2, 1).id;
            let spared = s.unit_at(P2, 3).id;
            s.end_turn();
            assert_eq!(burn_on(s.card(burned.as_str())), 2 * BURN, "two Smokes in lane 1");
            assert_eq!(burn_on(s.card(spared.as_str())), 0, "no Smoke in lane 3");
            assert_eq!(hero_burn_of(s.state(), P2), BURN, "lane 2 has no Unit");
            assert_eq!(hero_burn_of(s.state(), P1), 0, "its own side's Smoke burns nothing");
        });
    }
}
