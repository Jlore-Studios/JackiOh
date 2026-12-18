//! S #147.2 Wardrum Blob (SPEC §7 row 147.2, §8.10 row 147.2; R1844001, R1844002, R1446, R387, R416,
//! R8190002).
//! `hintsPlays`, the Pareto hint (R1844001) on each of its controller's turns while it stands. Start of
//! turn (R62), its controller's: one roll of the match rng in the hook (R8190002), below 1 in
//! `WARDRUM_ESCAPE_ODDS_DENOMINATOR` (1000) a free cast of S #148.1 Edge of the Universe, whose Escape the
//! Universe wins for its caster (R1843002), otherwise the helpful cast (R1844002), the perfect pool's top
//! card for its caster cast free as a new card (R70), counted as a play. Radiant: the pool ranked by Radiant
//! faces, the pick cast Radiant, one cast; a Radiant Edge of the Universe asks its draw-or-loss (R1843003).

use jackioh_engine::effects::cast_new;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-147-2";

fn hints() -> Option<StaticFlags> {
    Some(StaticFlags {
        hints_plays: Some(true),
        ..StaticFlags::default()
    })
}

fn helped(radiant: bool) -> Effect {
    helpful_cast(HelpfulCastArgs {
        radiant: Some(radiant),
    })
}

fn escape(radiant: bool) -> Effect {
    cast_new(CastNewArgs {
        def: CastNewDef::Def(CastDef {
            def_id: EDGE_OF_THE_UNIVERSE_DEF_ID.to_string(),
            radiant: Some(radiant),
        }),
        radiant: Some(radiant),
        how: CastHow::default(),
    })
}

fn face(radiant: bool) -> Script {
    Script {
        static_flags: hints(),
        start_of_turn: Some(hook(move |ctx| {
            if ctx.rng.rare(WARDRUM_ESCAPE_ODDS_DENOMINATOR) {
                vec![escape(radiant)]
            } else {
                vec![helped(radiant)]
            }
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

/// R767000: the script #8190 replaced, the helpful cast with no rare roll.
pub fn script_kept_8190() -> CardScripts {
    let kept = |radiant: bool| Script {
        static_flags: hints(),
        start_of_turn: Some(hook(move |_ctx| vec![helped(radiant)])),
        ..Script::default()
    };
    CardScripts {
        base: kept(false),
        radiant: kept(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const BLOB: &str = "stinkyscape-147-2";

    fn fielded(seed: &str, radiant: bool, active: &str, hand: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "active": active,
            "p1": {
                "hand": hand,
                "backrow": [{ "def": BLOB, "radiant": radiant, "faceUp": true }],
                "library": filler(6),
            },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }))
    }

    fn marked(s: &Scenario) -> Vec<String> {
        let HandView::Cards(hand) = s.view(P1).you.hand else {
            panic!("p1's own hand is full cards");
        };
        hand.into_iter()
            .filter(|card| card.pareto_optimal == Some(true))
            .map(|card| card.instance_id)
            .collect()
    }

    fn plays(events: &[GameEvent]) -> Vec<(String, String, i32)> {
        events
            .iter()
            .filter_map(|event| match event {
                GameEvent::CardPlayed {
                    player: P1,
                    instance_id,
                    def_id,
                    cost_paid,
                    ..
                } => Some((instance_id.clone(), def_id.clone(), *cost_paid)),
                _ => None,
            })
            .collect()
    }

    fn helped(seed: &str, radiant: bool) -> (Scenario, Vec<(String, String, i32)>) {
        let mut s = fielded(seed, radiant, "p2", json!([VANILLA]));
        s.end_turn();
        assert_eq!(s.state().active, P1);
        let played = plays(s.last_events());
        (s, played)
    }

    #[test]
    fn r1844001_while_it_stands_your_view_marks_the_optimal_hand_cards_on_your_turns() {
        let mut s = fielded("blob-hint", false, "p1", json!([VANILLA, VANILLA]));
        let vanillas: Vec<String> = s.hand(P1).into_iter().map(|card| card.id).collect();
        assert_eq!(marked(&s), vanillas, "two equal plays share the mark");
        assert_eq!(s.state().players[P1].pareto_hint, None, "the aura stores nothing");
        let theirs = serde_json::to_string(&s.view(P2)).expect("a view serializes");
        assert!(!theirs.contains("paretoOptimal"), "never on the opponent's view");
        s.end_turn();
        assert!(
            subsystems::pareto::pareto_hint_ids(s.state(), P1).is_empty(),
            "on p1's own turns only"
        );
    }

    #[test]
    fn r1844002_as_your_turn_begins_it_casts_the_perfect_pools_top_card_free() {
        let (s, played) = helped("blob-help", false);
        let [(instance_id, def_id, cost_paid)] = played.as_slice() else {
            panic!("one helpful cast, got {played:?}");
        };
        assert_eq!(*cost_paid, 0, "free");
        let def = crate::card_def(def_id);
        assert!(SHIPPED_SETS.contains(&def.set), "from a set that ships: {def_id}");
        assert!(!def.token, "never a token: {def_id}");
        assert_ne!(def_id, BLOB);
        assert!(!s.card(instance_id.as_str()).radiant);
        assert!(cards_played_this_turn(s.state(), P1) >= 1, "counted as a play");
    }

    #[test]
    fn r1844002_not_at_the_opponents_start_of_turn() {
        let mut s = fielded("blob-theirs", false, "p1", json!([VANILLA]));
        s.end_turn();
        assert_eq!(s.state().active, P2);
        assert!(plays(s.last_events()).is_empty());
    }

    #[test]
    fn r1844002_the_same_state_casts_the_same_card() {
        let (_, first) = helped("blob-same", false);
        let (_, second) = helped("blob-same", false);
        assert_eq!(first, second);
    }

    #[test]
    fn radiant_the_pick_is_cast_radiant() {
        let (s, played) = helped("blob-radiant", true);
        let [(instance_id, _, cost_paid)] = played.as_slice() else {
            panic!("one helpful cast, got {played:?}");
        };
        assert_eq!(*cost_paid, 0);
        assert!(s.card(instance_id.as_str()).radiant, "REALLY helpful: the pick Radiant");
    }

    /// R8190002: the first cursor whose next draw is the rare roll's hit, set before p1's turn begins.
    fn escaping(seed: &str, radiant: bool) -> Scenario {
        let mut s = fielded(seed, radiant, "p2", json!([VANILLA]));
        let at = s.state().rng_cursor;
        let cursor = cursor_where(seed, |cursor| {
            cursor >= at && Rng::new(seed, cursor).rare(WARDRUM_ESCAPE_ODDS_DENOMINATOR)
        });
        s.state_mut().rng_cursor = cursor;
        s.end_turn();
        s
    }

    #[test]
    fn r8190002_a_rare_roll_casts_edge_of_the_universe_free_and_its_controller_escapes() {
        let s = escaping("r8190002-escape", false);
        let played = plays(s.last_events());
        assert_eq!(
            played.iter().map(|(_, def_id, cost)| (def_id.as_str(), *cost)).collect::<Vec<_>>(),
            vec![(EDGE_OF_THE_UNIVERSE_DEF_ID, 0)],
            "the one cast is Edge of the Universe, free"
        );
        let result = s.state().result.expect("the game is over");
        assert_eq!((result.winner, result.reason), (Winner::P1, GameOverReason::Fled));
    }

    #[test]
    fn r8190002_the_kept_script_never_rolls_the_escape() {
        crate::under_kept(BLOB, super::script_kept_8190(), || {
            let s = escaping("r8190002-kept", false);
            assert!(s.state().result.is_none(), "the helpful cast, never the escape");
            let played = plays(s.last_events());
            assert!(played.iter().all(|(_, def_id, _)| def_id != EDGE_OF_THE_UNIVERSE_DEF_ID));
        });
    }
}
