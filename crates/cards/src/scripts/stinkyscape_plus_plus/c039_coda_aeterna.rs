//! SPEC §8.15 S++ #39 Coda Aeterna (R1, R5687002, R384).
//! Cry exiles your backrow, piles whole; Death wins on an empty side, the win naming it on `gameOver`
//! (R7053001), the Radiant face's Activate-made Death included.

use jackioh_engine::effects::exile_all_piles;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-039";

const USES: i32 = 1;

fn field_is_empty(state: &GameState, player: PlayerId) -> bool {
    [Row::Units, Row::Backrow]
        .into_iter()
        .flat_map(|row| slots_of(player, row))
        .all(|slot| zone_contents(state, slot).is_empty())
}

fn emptied(state: &GameState, player: PlayerId) -> bool {
    zone_count(state, player, OffFieldZone::Hand) == 0
        && zone_count(state, player, OffFieldZone::Library) == 0
        && field_is_empty(state, player)
}

fn tribute_this() -> ActivationDecl {
    ActivationDecl {
        id: "tribute".to_string(),
        label: "Tribute this".to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(|_ctx| vec![sacrifice(json_as(json!({ "target": { "of": "self" } })))]),
    }
}

fn coda(radiant: bool) -> Script {
    Script {
        cry: Some(hook(|_ctx| {
            vec![exile_all_piles(json_as(
                json!({ "side": "self", "rows": ["backrow"] }),
            ))]
        })),
        death: Some(hook(|ctx| {
            if !emptied(&*ctx.state, ctx.controller) {
                return vec![];
            }
            vec![win_game(json_as(json!({})))]
        })),
        activations: if radiant { vec![tribute_this()] } else { Vec::new() },
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: coda(false),
        radiant: coda(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const HIT_JOB: &str = "core-016";
    const FLOOD: &str = "core-017"; // Flood: Bounce all Units.
    const COLLATERAL: &str = "core-034"; // Collateral Damage: Exile a permanent.
    const NETHER: &str = "core-088"; // Twisting Nether: Destroy all permanents.
    const BODY: &str = "stand-in (1) 1/1";
    const FIELD_SPELL: &str = "stand-in (1) Field Spell";
    const TRAP: &str = "stand-in (1) Trap";

    fn winner(s: &Scenario) -> Option<Winner> {
        s.state().result.map(|result| result.winner)
    }

    fn backrow_of(s: &Scenario, player: PlayerId) -> Vec<CardInstance> {
        (1..=BACKROW_ZONES)
            .filter_map(|lane| s.backrow(player, lane))
            .collect()
    }

    /// p2's turn, with `p2_hand` and mana to spare, against p1's side `p1`.
    fn against(p1: Value, p2_hand: Value) -> Scenario {
        scenario(json!({
            "seed": "coda-aeterna",
            "active": "p2",
            "turn": 10,
            "p1": p1,
            "p2": { "hand": p2_hand, "library": filler(4), "mana": 10 },
        }))
    }

    /// p2 destroys p1's Coda Aeterna with Hit Job; p1's side is `p1`.
    fn struck(p1: Value) -> Scenario {
        let mut s = against(p1, json!([HIT_JOB, FILLER]));
        let coda = s.card(ID).id.clone();
        s.play(HIT_JOB, pick::targets(pick::id(&coda)));
        s.expect_in_zone(coda.as_str(), "graveyard");
        s
    }

    /// p1's turn: Coda Aeterna (`radiant`) in hand beside a face-up Field Spell and a face-down Trap.
    fn casting(radiant: bool, p1: Value) -> Scenario {
        let base = json!({
            "hand": [{ "def": ID, "radiant": radiant }, FILLER],
            "backrow": [{ "def": FIELD_SPELL, "faceUp": true }, { "def": TRAP, "faceUp": false }],
            "library": filler(4),
            "mana": 10,
        });
        scenario(json!({
            "seed": "coda-aeterna-cry",
            "p1": merged(base, p1),
            "p2": {
                "backrow": [{ "def": FIELD_SPELL, "faceUp": true }],
                "hand": [FILLER],
                "library": filler(4),
            },
        }))
    }

    fn sorted(mut ids: Vec<String>) -> Vec<String> {
        ids.sort();
        ids
    }

    /// R7053001: the last `gameOver`'s `wonBy`.
    fn won_by(events: &[GameEvent]) -> Option<String> {
        events.iter().rev().find_map(|event| match event {
            GameEvent::GameOver { won_by, .. } => Some(won_by.clone()),
            _ => None,
        })?
    }

    #[test]
    fn its_faces_are_10_10_and_20_20() {
        for (radiant, size) in [(false, 10), (true, 20)] {
            let mut s = against(
                json!({ "field": [{ "def": ID, "radiant": radiant }] }),
                json!([FILLER]),
            );
            let coda = s.unit_at(P1, 1).id;
            s.expect_stats(coda.as_str(), json!({ "attack": size, "health": size }));
        }
    }

    mod cry {
        use super::*;

        #[test]
        fn r5687002_its_cry_exiles_every_card_in_its_controllers_backrow() {
            for radiant in [false, true] {
                let mut s = casting(radiant, json!({}));
                assert_eq!(backrow_of(&s, P1).len(), 2);
                s.play(ID, json!({ "zone": 1 }));
                assert!(backrow_of(&s, P1).is_empty(), "radiant {radiant}");
                assert_eq!(
                    sorted(def_ids(&s.pile(P1, "exile"))),
                    sorted(vec![FIELD_SPELL.to_string(), TRAP.to_string()]),
                    "radiant {radiant}"
                );
            }
        }

        #[test]
        fn r5687002_the_opponents_backrow_is_untouched() {
            let mut s = casting(false, json!({}));
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(def_ids(&backrow_of(&s, P2)), [FIELD_SPELL]);
            assert!(s.pile(P2, "exile").is_empty());
        }

        #[test]
        fn r5687002_its_cry_exiles_no_unit_and_not_itself() {
            let mut s = casting(false, json!({ "field": [BODY] }));
            s.play(ID, json!({ "zone": 2 }));
            assert_eq!(s.unit_at(P1, 1).def_id, BODY);
            assert_eq!(s.unit_at(P1, 2).def_id, ID);
        }

        #[test]
        fn r1_summoned_it_runs_no_cry_and_exiles_nothing() {
            let mut s = casting(false, json!({}));
            run_as(
                &mut s,
                jackioh_engine::effects::summon(json_as(json!({ "defId": ID }))),
                P1,
            );
            assert_eq!(s.unit_at(P1, 1).def_id, ID, "the summon landed");
            assert_eq!(backrow_of(&s, P1).len(), 2);
            assert!(s.pile(P1, "exile").is_empty());
        }
    }

    mod death {
        use super::*;

        #[test]
        fn r5687002_destroyed_with_its_hand_deck_and_field_empty_its_controller_wins() {
            let s = struck(json!({ "field": [ID] }));
            assert_eq!(winner(&s), Some(Winner::P1));
        }

        #[test]
        fn r7053001_its_win_names_it() {
            let s = struck(json!({ "field": [ID] }));
            let result = s.state().result.expect("the game is over");
            assert_eq!((result.winner, result.reason), (Winner::P1, GameOverReason::WonByEffect));
            assert_eq!(won_by(s.events()).as_deref(), Some(ID));
        }

        #[test]
        fn r5687002_a_card_in_its_controllers_hand_wins_nothing() {
            let s = struck(json!({ "field": [ID], "hand": [FILLER] }));
            assert_eq!(winner(&s), None);
        }

        #[test]
        fn r5687002_a_card_in_its_controllers_deck_wins_nothing() {
            let s = struck(json!({ "field": [ID], "library": [FILLER] }));
            assert_eq!(winner(&s), None);
        }

        #[test]
        fn r5687002_another_unit_on_its_controllers_field_wins_nothing() {
            let s = struck(json!({ "field": [ID, BODY] }));
            assert_eq!(winner(&s), None);
        }

        #[test]
        fn r5687002_a_card_in_its_controllers_backrow_wins_nothing() {
            let s = struck(json!({ "field": [ID], "backrow": [{ "def": FIELD_SPELL, "faceUp": true }] }));
            assert_eq!(winner(&s), None);
            let s = struck(json!({ "field": [ID], "backrow": [{ "def": TRAP, "faceUp": false }] }));
            assert_eq!(winner(&s), None);
        }

        #[test]
        fn r5687002_a_dormant_card_is_on_the_field_so_it_wins_nothing() {
            let s = struck(json!({ "field": [ID, { "def": BODY, "slumber": { "turns": 2 } }] }));
            assert_eq!(winner(&s), None);
        }

        #[test]
        fn its_last_other_unit_dying_with_it_leaves_the_field_empty_as_the_death_resolves() {
            let mut s = against(json!({ "field": [ID, BODY] }), json!([NETHER, FILLER]));
            s.play(NETHER, json!({}));
            s.expect_in_zone(ID, "graveyard");
            assert_eq!(winner(&s), Some(Winner::P1));
        }

        #[test]
        fn bounced_it_has_no_death_and_wins_nothing() {
            let mut s = against(json!({ "field": [ID] }), json!([FLOOD, FILLER]));
            s.play(FLOOD, json!({}));
            s.expect_in_zone(ID, "hand");
            assert_eq!(winner(&s), None);
        }

        #[test]
        fn exiled_it_has_no_death_and_wins_nothing() {
            let mut s = against(json!({ "field": [ID] }), json!([COLLATERAL, FILLER]));
            let coda = s.card(ID).id.clone();
            s.play(COLLATERAL, pick::targets(pick::id(&coda)));
            s.expect_in_zone(coda.as_str(), "exile");
            assert_eq!(winner(&s), None);
        }
    }

    mod activate {
        use super::*;

        fn own_turn(p1: Value) -> Scenario {
            let mut s = scenario(json!({
                "seed": "coda-aeterna-activate",
                "p1": p1,
                "p2": { "hand": [FILLER], "library": filler(4) },
            }));
            for player in [P1, P2] {
                s.state_mut().players[player].auto_end_turn = Some(false);
            }
            s
        }

        #[test]
        fn r5687002_radiant_its_activate_destroys_it_and_its_death_wins_on_an_empty_side() {
            let mut s = own_turn(json!({ "field": [{ "def": ID, "radiant": true }] }));
            let coda = s.unit_at(P1, 1).id;
            s.activate(coda.as_str(), json!({}));
            s.expect_in_zone(coda.as_str(), "graveyard");
            assert_eq!(winner(&s), Some(Winner::P1));
        }

        #[test]
        fn r7053001_radiant_its_activate_made_win_names_it() {
            let mut s = own_turn(json!({ "field": [{ "def": ID, "radiant": true }] }));
            let coda = s.unit_at(P1, 1).id;
            s.activate(coda.as_str(), json!({}));
            let result = s.state().result.expect("the game is over");
            assert_eq!((result.winner, result.reason), (Winner::P1, GameOverReason::WonByEffect));
            assert_eq!(won_by(s.events()).as_deref(), Some(ID));
        }

        #[test]
        fn r5687002_radiant_its_activate_with_a_card_in_hand_destroys_it_and_wins_nothing() {
            let mut s = own_turn(json!({ "field": [{ "def": ID, "radiant": true }], "hand": [FILLER] }));
            let coda = s.unit_at(P1, 1).id;
            s.activate(coda.as_str(), json!({}));
            s.expect_in_zone(coda.as_str(), "graveyard");
            assert_eq!(winner(&s), None);
        }

        #[test]
        fn r384_the_base_face_has_no_activate() {
            let mut s = own_turn(json!({ "field": [ID], "hand": [FILLER] }));
            let coda = s.unit_at(P1, 1).id;
            assert!(s.activations_of(coda.as_str()).is_empty());
            s.expect_refused(|s| s.activate(coda.as_str(), json!({})));
            s.expect_in_zone(coda.as_str(), "field");
        }

        #[test]
        fn r5687002_played_last_its_cry_clears_the_backrow_and_its_activate_wins() {
            let mut s = own_turn(json!({
                "hand": [{ "def": ID, "radiant": true }],
                "backrow": [{ "def": FIELD_SPELL, "faceUp": true }],
                "mana": 10,
            }));
            s.play(ID, json!({ "zone": 1 }));
            assert!(backrow_of(&s, P1).is_empty());
            assert_eq!(winner(&s), None, "the game goes on while it stands");
            s.activate(ID, json!({}));
            assert_eq!(winner(&s), Some(Winner::P1));
        }
    }

    #[test]
    fn r5687002_its_cry_takes_a_backrow_pile_whole_and_leaves_a_unit_standing_there() {
        let pile = json!([
            { "def": FIELD_SPELL, "faceUp": true, "lane": 2 },
            { "def": TRAP, "faceUp": false, "lane": 2, "stack": true },
        ]);
        let mut s = casting(false, json!({ "backrow": pile, "field": [BODY] }));
        let flyer = s.unit_at(P1, 1).id;
        crate::stand_in_backrow(&mut s, &flyer, 4);
        s.play(ID, json!({ "zone": 1 }));
        assert_eq!(
            sorted(def_ids(&s.pile(P1, "exile"))),
            sorted(vec![FIELD_SPELL.to_string(), TRAP.to_string()])
        );
        assert_eq!(
            must(s.backrow(P1, 4), "the Unit standing in the backrow").id,
            flyer
        );
    }
}
