//! Stinkyscape #86 Prototype-X2 (SPEC §8.10 row 86, §6.3, R101, R366, R2657002, R1841003, R1862002, R1841002, R1420, R1857000, R1751000, R77, R1852001, R1852000).
//! Tribute 6 is the play validator's, read off `staticFlags.tribute` (R366), lowered 1 by each of its
//! owner's Floats while it waits in hand (in hand or deck through v0.5.9f, R2657002), never below 0
//! (`float_lowers_tribute`, R1841003); Tribute 5 until issue #5691 (R5691002), whose replays fold under
//! `history::prototype_x2_before_5691` (R767000). `equip_picks`: 5 Discovers of three in turn from the
//! Weapon-tagged cards of the rarity, the pool naming its set so it reaches them whether or not the set
//! ships. Each pick is a fresh copy, not made Radiant, fused into this with its Activate: no Cry, no
//! hand, never a Weapon it holds. The fusion wears its kept host's face (R77), so a Radiant Prototype
//! wields Radiant Weapons. No Starship Piece, and its Weapons, each a piece, leave it none, so its
//! death fuses nothing.

use jackioh_engine::effects::equip_picks;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-086";

/// Tribute 6 (R101, R5691002).
const TRIBUTE: i32 = 6;
/// Tribute 5, before issue #5691 (R5691002).
pub(crate) const TRIBUTE_BEFORE_5691: i32 = 5;

/// "Discover 3": the declared `weapons` (R2657006); `param_or` serves replays of older versions.
const PICKS: i32 = 3;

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
        base: arm(Rarity::Epic, false, TRIBUTE),
        radiant: arm(Rarity::Legendary, false, TRIBUTE),
    }
}

/// R767000: through v0.5.9f a Float lowered its Tribute in the deck too; `KEPT_SCRIPTS` folds those
/// replays under it.
pub fn script_v0_5_9f() -> CardScripts {
    CardScripts {
        base: arm(Rarity::Epic, true, TRIBUTE_BEFORE_5691),
        radiant: arm(Rarity::Legendary, true, TRIBUTE_BEFORE_5691),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{filler, next_turn_of, weapon_board};
    use jackioh_engine::effects::EQUIP_PICK_STEP;
    use jackioh_engine::play_choices::tribute_cost_of;
    use jackioh_engine::subsystems::activate::activate_actions_for;
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;

    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const FILLER: &str = "core-005"; // Stockpile
    const HIT_JOB: &str = "core-016"; // Hit Job
    /// R5691002: a full unit row worth the Tribute 6, a Sheep Token counting 2 (§3.2) and four Vanillas.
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

    fn arms(radiant: bool, pool: &[&str]) -> (Scenario, String) {
        let mut s = weapon_board(
            "s086",
            json!({ "hand": [{ "def": ID, "radiant": radiant }], "field": SIX }),
            json!({ "field": [VANILLA] }),
        );
        let tributes = [1, 2, 3, 4, 5].map(|lane| s.unit_at(P1, lane).id);
        s.play(ID, json!({ "zone": 1, "tributes": tributes }));
        let host = s.unit_at(P1, 1).id;
        let mut held: Vec<String> = Vec::new();
        // R5691002: Discover 5, the declared `weapons`; a pool its picks empty first offers no more (R129).
        let weapons = crate::card_def(ID).params.iter().flatten().find(|p| p.key == "weapons").expect("weapons").base;
        assert_eq!(weapons, 5);
        for _ in 0..(weapons as usize).min(pool.len()) {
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
        assert!(s.state().pending.is_none());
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
        fn r1862002_the_cry_discovers_n_weapons_of_its_rarity_in_turn_and_equips_each() {
            let (s, host) = arms(false, &EPIC);
            armed(&s, &host);
        }

        #[test]
        fn its_death_fuses_nothing_it_is_no_starship_piece() {
            let mut s = crate::scenario(json!({
                "p1": { "hand": [HIT_JOB, FILLER], "field": [ID], "library": crate::filler(4) },
                "p2": { "hand": [FILLER], "library": crate::filler(4) },
            }));
            let me = s.card(ID).clone();
            assert!(!unit_has(s.state(), &me, KeywordKind::StarshipPiece));
            s.play(HIT_JOB, json!({ "targets": pick::instance(&me) }));
            s.expect_in_zone(&me, "graveyard");
            assert!(dormant_starship_of(s.state(), P1).is_none(), "no Dormant Starship");
            assert!(!s.events().iter().any(|event| matches!(event, GameEvent::StarshipFused { .. })));
        }

        #[test]
        fn r101_r5691002_it_needs_tribute_6() {
            let mut s = weapon_board("s086-tribute", json!({ "hand": [ID], "field": SIX }), json!({}));
            assert_eq!(tribute_cost_of(s.state(), s.card(ID)), 6);
            // The Sheep's 2 and three Vanillas: worth 5.
            let five = [1, 2, 3, 4].map(|lane| s.unit_at(P1, lane).id);
            s.expect_refused(|s| s.play(ID, json!({ "zone": 1, "tributes": five })));
            let six = [1, 2, 3, 4, 5].map(|lane| s.unit_at(P1, lane).id);
            s.play(ID, json!({ "zone": 1, "tributes": six }));
            s.expect_in_zone(&s.card(ID).clone(), "field");
        }

        /// R767000, R5691002: the script kept before issue #5691 asks Tribute 5.
        #[test]
        fn r5691002_the_script_kept_before_issue_5691_needs_tribute_5() {
            crate::under_kept(ID, crate::history::prototype_x2_before_5691(), || {
                let s = weapon_board("s086-tribute-kept", json!({ "hand": [ID], "field": SIX }), json!({}));
                assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE_BEFORE_5691);
            });
        }

        #[test]
        fn r1841003_r2657002_each_float_lowers_its_tribute_in_hand_never_in_the_deck_never_below_0() {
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
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1862002_the_cry_discovers_n_legendary_weapons_in_turn_and_equips_each() {
            let (s, host) = arms(true, &LEGENDARY);
            armed(&s, &host);
        }
    }
}
