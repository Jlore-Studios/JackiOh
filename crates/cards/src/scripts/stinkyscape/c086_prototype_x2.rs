//! Stinkyscape #86 Prototype-X2 (SPEC §8.10 row 86, §6.3, R101, R366, R2657002, R1841003, R1862002, R1841002,
//! R1420, R1857000, R1751000, R77, R1852001, R1852000, R767000, R1878000, R1, R2657006, R129, R7203032).
//! R7203032: since issue #7203 its Tribute is X, picked on the play from 1 up to the Tribute its player can pay
//! (`staticFlags.tributeX`), and its Cry Discovers X-1 Weapons of the rarity (`equip_picks`, none at X = 1):
//! Discovers of three in turn from the Weapon-tagged cards of the rarity, the pool naming its set so it
//! reaches them whether or not the set ships. Each pick is a fresh copy, not made Radiant, fused into this
//! with its Activate: no Cry, no hand, never a Weapon it holds. The fusion wears its kept host's face (R77),
//! so a Radiant Prototype wields Radiant Weapons. No Starship Piece, and its Weapons, each a piece, leave it
//! none, so its death fuses nothing. `arm` keeps the scripts before: Tribute 6 (5 before #5691, R5691002,
//! R366) lowered 1 by each of its owner's Floats in hand (in hand or deck through v0.5.9f, R2657002), never
//! below 0 (`float_lowers_tribute`, R1841003), and the declared `weapons` Discovers (R2657006).

use jackioh_engine::effects::equip_picks;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-086";

/// Tribute 6 (R101, R5691002), before issue #7203 (R7203032).
const TRIBUTE: i32 = 6;
/// Tribute 5, before issue #5691 (R5691002).
pub(crate) const TRIBUTE_BEFORE_5691: i32 = 5;

/// "Discover 3": the declared `weapons` (R2657006); `param_or` serves replays of older versions.
const PICKS: i32 = 3;

/// R7203032: "Discover X-1": one Discover fewer than the Tribute X.
const PICKS_SHORT_OF_X: i32 = 1;

/// R7203032: Tribute X; the Cry Discovers X-1 `rarity` Weapons and equips them into this.
fn arm_x(rarity: Rarity) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute_x: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |ctx| {
            let picks = ctx.x - PICKS_SHORT_OF_X;
            if picks < 1 {
                return Vec::new();
            }
            vec![equip_picks(json_as(json!({
                "query": crate::query::weapons_of(rarity),
                "times": picks,
            })))]
        })),
        ..Script::default()
    }
}

/// R1862002: discover `PICKS` `rarity` Weapons and equip them into this, played for `tribute` Units;
/// `deck` adds the Float deck trigger it had through v0.5.9f (R2657002).
pub(crate) fn arm(rarity: Rarity, deck: bool, tribute: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute: Some(tribute),
            ..StaticFlags::default()
        }),
        // R1841003: Float lowers the Tribute, in hand alone since R2657002.
        hand_triggers: vec![float_lowers_tribute("stinkyscape-086-float-hand")],
        deck_triggers: if deck {
            vec![float_lowers_tribute("stinkyscape-086-float-deck")]
        } else {
            vec![]
        },
        cry: Some(hook(move |ctx| {
            vec![equip_picks(json_as(json!({
                "query": crate::query::weapons_of(rarity),
                "times": param_or(&*ctx, "weapons", PICKS),
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: arm_x(Rarity::Epic),
        radiant: arm_x(Rarity::Legendary),
    }
}

/// R767000, R7203032: before issue #7203 it needed Tribute 6, which Floats lowered, and Discovered
/// the declared `weapons`.
pub fn script_before_7203() -> CardScripts {
    CardScripts {
        base: arm(Rarity::Epic, false, TRIBUTE),
        radiant: arm(Rarity::Legendary, false, TRIBUTE),
    }
}

/// R767000: through v0.5.9f a Float lowered its Tribute in the deck too.
pub fn script_v0_5_9f() -> CardScripts {
    CardScripts {
        base: arm(Rarity::Epic, true, TRIBUTE_BEFORE_5691),
        radiant: arm(Rarity::Legendary, true, TRIBUTE_BEFORE_5691),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use jackioh_engine::effects::EQUIP_PICK_STEP;
    use jackioh_engine::play_choices::{tribute_cost_of, tribute_x_values};
    use jackioh_engine::subsystems::activate::activate_actions_for;

    /// Worth 6: a Sheep Token counts 2 (§3.2).
    const SHEEP: &str = "core-t-sheep";
    const SIX: [&str; 5] = [SHEEP, VANILLA, VANILLA, VANILLA, VANILLA];

    const EPIC: [&str; 6] = [
        "stinkyscape-054",
        "stinkyscape-055",
        "stinkyscape-056",
        "stinkyscape-057",
        "stinkyscape-142",
        "stinkyscape-143",
    ];
    const LEGENDARY: [&str; 4] = [
        "stinkyscape-058",
        "stinkyscape-059",
        "stinkyscape-060",
        "stinkyscape-061",
    ];

    fn board(seed: &str, radiant: bool) -> Scenario {
        weapon_board(
            seed,
            json!({ "hand": [card_spec(ID, radiant)], "field": SIX }),
            json!({ "field": [VANILLA] }),
        )
    }

    /// The Vanillas in lanes 2 on, `x` of them: worth `x`.
    fn vanillas(s: &Scenario, x: i32) -> Vec<String> {
        (2..2 + x).map(|lane| s.unit_at(P1, lane).id).collect()
    }

    /// Played at `x` for `x` Vanillas into lane 2; each Discover answered with its first option.
    fn arms(radiant: bool, pool: &[&str], x: i32) -> (Scenario, String) {
        let mut s = board(&format!("s086-x{x}"), radiant);
        let tributes = vanillas(&s, x);
        s.play(ID, json!({ "zone": 2, "x": x, "tributes": tributes }));
        let host = s.unit_at(P1, 2).id;
        let mut held: Vec<String> = Vec::new();
        // R129: a pool its picks empty offers no more.
        for _ in 0..((x - 1) as usize).min(pool.len()) {
            let pending = s.state().pending.clone().expect("a Discover is open");
            assert_eq!((pending.kind, pending.player_id), (PromptKind::Discover, P1));
            assert_eq!(pending.resume.step, EQUIP_PICK_STEP);
            let offered = s.prompt_modes();
            assert_eq!(
                offered.len(),
                (DISCOVER_OPTIONS as usize).min(pool.len() - held.len()),
                "{offered:?}"
            );
            assert!(
                offered
                    .iter()
                    .all(|id| pool.contains(&id.as_str()) && !held.contains(id)),
                "radiant {radiant}: {offered:?}"
            );
            let before = s.stats(host.as_str()).health;
            s.answer(json!(offered[0]));
            // R77: the fusion wears its kept host's face: a Radiant host takes its picks' Radiant health.
            let def = crate::card_def(&offered[0]);
            let gained = if radiant {
                def.radiant.health
            } else {
                def.base.health
            }
            .unwrap_or_default();
            assert_eq!(s.stats(host.as_str()).health, before + gained, "{}", offered[0]);
            held.push(offered[0].clone());
        }
        assert_no_prompt(&s);
        assert_eq!(held.len(), ((x - 1) as usize).min(pool.len()));
        (s, host)
    }

    /// The host takes its Weapons' Activates that turn and is no Starship Piece (R1852001).
    fn armed(s: &Scenario, host: &str) {
        let card = s.card(host).clone();
        assert!(!activate_actions_for(s.state(), P1, &card).is_empty());
        assert!(!unit_has(s.state(), &card, KeywordKind::StarshipPiece));
    }

    mod base {
        use super::*;

        #[test]
        fn r7203032_r1862002_at_x_3_the_cry_discovers_2_epic_weapons_in_turn_and_equips_each() {
            let (s, host) = arms(false, &EPIC, 3);
            armed(&s, &host);
        }

        #[test]
        fn r7203032_at_x_1_it_tributes_one_unit_and_discovers_nothing() {
            let (s, host) = arms(false, &EPIC, 1);
            assert!(activate_actions_for(s.state(), P1, s.card(host.as_str())).is_empty());
            assert_eq!(
                (1..=5).filter(|lane| s.unit(P1, *lane).is_some()).count(),
                5,
                "one Unit tributed, the Prototype in"
            );
        }

        #[test]
        fn r7203032_its_x_runs_from_1_to_the_tribute_its_player_can_pay() {
            let s = board("s086-values", false);
            let card = s.card(ID).clone();
            assert_eq!(
                tribute_x_values(s.state(), P1, &card),
                (1..=6).collect::<Vec<i32>>()
            );
            let mut offered: Vec<i64> = legal_actions(s.state(), P1)
                .iter()
                .map(js)
                .filter(|action| action["type"] == "play" && action["instanceId"] == card.id)
                .filter_map(|action| action["x"].as_i64())
                .collect();
            offered.sort_unstable();
            offered.dedup();
            assert_eq!(offered, (1..=6).collect::<Vec<i64>>());
            assert_eq!(
                tribute_cost_of(s.state(), &card),
                1,
                "its least X before one is chosen"
            );
        }

        #[test]
        fn r7203032_a_play_tributes_exactly_its_x() {
            let mut s = board("s086-refused", false);
            let two = vanillas(&s, 2);
            s.expect_refused(|s| s.play(ID, json!({ "zone": 2, "x": 3, "tributes": two })));
            let four = vanillas(&s, 4);
            s.expect_refused(|s| s.play(ID, json!({ "zone": 2, "x": 3, "tributes": four })));
            let one = vanillas(&s, 1);
            s.expect_refused(|s| s.play(ID, json!({ "zone": 2, "x": 7, "tributes": one })));
            s.expect_refused(|s| s.play(ID, json!({ "zone": 2, "tributes": one })));
            let three = vanillas(&s, 3);
            s.play(ID, json!({ "zone": 2, "x": 3, "tributes": three }));
            s.expect_in_zone(s.card(ID).clone(), "field");
        }

        #[test]
        fn r7203032_with_no_unit_to_tribute_it_cannot_be_played() {
            let s = weapon_board("s086-empty", json!({ "hand": [ID] }), json!({}));
            let card = s.card(ID).clone();
            assert!(tribute_x_values(s.state(), P1, &card).is_empty());
            assert!(
                !legal_actions(s.state(), P1)
                    .iter()
                    .map(js)
                    .any(|action| action["type"] == "play" && action["instanceId"] == card.id)
            );
        }

        /// R7203032, R979000: unplayable for want of a unit, it says so, as the fuzz gate's I13 asks.
        #[test]
        fn r7203032_with_no_unit_to_tribute_its_play_reason_names_the_tribute() {
            let s = weapon_board("s086-reason", json!({ "hand": [ID] }), json!({}));
            let id = s.card(ID).id.clone();
            let HandView::Cards(cards) = s.view(P1).you.hand else {
                panic!("the viewer's own hand is a list");
            };
            let reason = cards.into_iter().find(|card| card.instance_id == id).and_then(|card| card.play_reason);
            assert_eq!(reason.as_deref(), Some("Prototype-X2 needs Tribute 1"));
        }

        #[test]
        fn its_death_fuses_nothing_it_is_no_starship_piece() {
            let mut s = crate::scenario(json!({
                "p1": { "hand": [HIT_JOB, FILLER], "field": [ID], "library": crate::filler(4) },
                "p2": idle(),
            }));
            let me = s.card(ID).clone();
            assert!(!unit_has(s.state(), &me, KeywordKind::StarshipPiece));
            s.play(HIT_JOB, json!({ "targets": pick::instance(&me) }));
            s.expect_in_zone(&me, "graveyard");
            assert!(
                dormant_starship_of(s.state(), P1).is_none(),
                "no Dormant Starship"
            );
            assert!(
                !s.events()
                    .iter()
                    .any(|event| matches!(event, GameEvent::StarshipFused { .. }))
            );
        }

        #[test]
        fn r7203032_r101_the_script_kept_before_issue_7203_needs_tribute_6() {
            crate::under_kept(ID, script_before_7203(), || {
                let mut s = weapon_board(
                    "s086-tribute-kept-7203",
                    json!({ "hand": [ID], "field": SIX }),
                    json!({}),
                );
                assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE);
                // The Sheep's 2 and three Vanillas: worth 5.
                let five = [1, 2, 3, 4].map(|lane| s.unit_at(P1, lane).id);
                s.expect_refused(|s| s.play(ID, json!({ "zone": 1, "tributes": five })));
                let six = [1, 2, 3, 4, 5].map(|lane| s.unit_at(P1, lane).id);
                s.play(ID, json!({ "zone": 1, "tributes": six }));
                s.expect_in_zone(s.card(ID).clone(), "field");
            });
        }

        #[test]
        fn r5691002_the_script_kept_before_issue_5691_needs_tribute_5() {
            crate::under_kept(ID, crate::history::prototype_x2_before_5691(), || {
                let s = weapon_board(
                    "s086-tribute-kept",
                    json!({ "hand": [ID], "field": SIX }),
                    json!({}),
                );
                assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE_BEFORE_5691);
            });
        }

        #[test]
        fn r1841003_r2657002_in_the_kept_script_each_float_lowers_its_tribute_in_hand_never_in_the_deck_never_below_0()
         {
            crate::under_kept(ID, script_before_7203(), || {
                let mut library = filler(8);
                library.as_array_mut().expect("a pile").push(json!(ID));
                let mut s = weapon_board(
                    "s086-float",
                    json!({ "hand": [ID], "library": library }),
                    json!({}),
                );
                let in_hand = s.hand(P1)[0].id.clone();
                let in_deck = s.pile(P1, "library").last().expect("the deck copy").id.clone();
                let tribute = |s: &Scenario, id: &str| tribute_cost_of(s.state(), s.card(id));
                s.end_turn();
                assert_eq!(
                    (tribute(&s, &in_hand), tribute(&s, &in_deck)),
                    (TRIBUTE - 1, TRIBUTE)
                );
                s.end_turn();
                assert_eq!(tribute(&s, &in_hand), TRIBUTE - 1);
                for _ in 0..TRIBUTE {
                    next_turn_of(&mut s, P1);
                }
                assert_eq!(tribute(&s, &in_hand), 0);
            });
        }

        #[test]
        fn r7203032_no_float_lowers_its_tribute_x() {
            let mut s = weapon_board("s086-no-float", json!({ "hand": [ID], "field": SIX }), json!({}));
            let id = s.card(ID).id.clone();
            next_turn_of(&mut s, P1);
            next_turn_of(&mut s, P1);
            let card = s.card(id.as_str()).clone();
            assert_eq!(
                tribute_x_values(s.state(), P1, &card),
                (1..=6).collect::<Vec<i32>>()
            );
            assert_eq!(
                tribute_cost_of(s.state(), &CardInstance { x: Some(4), ..card }),
                4
            );
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7203032_r1862002_at_x_2_the_cry_discovers_1_legendary_weapon_and_equips_it() {
            let (s, host) = arms(true, &LEGENDARY, 2);
            armed(&s, &host);
        }

        #[test]
        fn r7203032_r129_at_x_6_a_pool_of_4_offers_4() {
            let mut s = board("s086-radiant-six", true);
            let six = [1, 2, 3, 4, 5].map(|lane| s.unit_at(P1, lane).id);
            s.play(ID, json!({ "zone": 1, "x": 6, "tributes": six }));
            for _ in 0..LEGENDARY.len() {
                let offered = s.prompt_modes();
                s.answer(json!(offered[0]));
            }
            assert_no_prompt(&s);
        }
    }
}
