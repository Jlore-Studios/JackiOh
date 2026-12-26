//! SPEC §8.14 FvH #24 Book of Starflight.
//! R5253000: one generic Dormant Starship hull (`DORMANT_STARSHIP_DEF_ID`), summoned as `summon_starships`
//! (R3539001), holding `pieces` (R386) drawn from the Starship Piece pool (R1878000) as it resolves, each
//! draw through the run's tally (R3563000); nothing pauses this list, so the hook draws them. No empty zone
//! (an empty Locked one counts, R5380001): nothing summoned, nothing drawn (R129). It launches by hand at
//! its usual price (R1852003). Radiant: hull and pieces Radiant (the hull's faces alike, R349). R5344000:
//! no piece in its pool is Immutable since S #177 lost it (#7372), so the hull takes both pieces.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-024";

fn starflight(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            // R129: a summon with no zone to land in draws nothing.
            if jackioh_engine::starship::open_starship_zone(&*ctx.state, ctx.controller).is_none() {
                return vec![];
            }
            let count = param(&*ctx, "pieces");
            // R6369000: every set's, each draw preferring the format.
            let pool = crate::query::query_whole(&crate::query::starship_pieces());
            let mut pieces: Vec<String> = Vec::new();
            for _ in 0..count.max(0) {
                let Some(piece) = pick_unique(&mut *ctx.sink.rng, &pool, &mut ctx.draw_tally) else {
                    break;
                };
                pieces.push(piece.id.clone());
            }
            vec![summon_starships(SummonStarshipsArgs {
                blueprints: vec![StarshipBlueprint {
                    def_id: DORMANT_STARSHIP_DEF_ID.to_string(),
                    pieces,
                    lighter: None,
                    weakened: None,
                }],
                count: 1,
                radiant: radiant.then_some(true),
                ..SummonStarshipsArgs::default()
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: starflight(false),
        radiant: starflight(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const TRAP: &str = "stand-in (1) Trap";
    const BODY: &str = "stand-in (1) 1/1";

    fn holding(radiant: bool, seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4), "mana": 10 },
            "p2": idle(),
        }))
    }

    fn the_ship(s: &Scenario) -> CardInstance {
        must(dormant_starship_of(s.state(), P1).cloned(), "p1's Dormant Starship")
    }

    fn prints_piece(def_id: &str) -> bool {
        has_keyword(&crate::card_def(def_id).base.keywords, KeywordKind::StarshipPiece)
    }

    /// R129: every unit and backrow zone of p1's taken: no hull, no piece drawn.
    fn fills_no_zone(radiant: bool) {
        let field = vec![json!(BODY); UNIT_ZONES as usize];
        let backrow = vec![json!({ "def": TRAP, "faceUp": false }); BACKROW_ZONES as usize];
        let mut s = scenario(json!({
            "seed": "starflight-full",
            "p1": {
                "hand": [card_spec(ID, radiant), FILLER],
                "field": field,
                "backrow": backrow,
                "library": filler(4),
                "mana": 10,
            },
            "p2": idle(),
        }));
        let before = s.state().rng_cursor;
        s.play(ID, json!({}));
        assert!(dormant_starship_of(s.state(), P1).is_none());
        assert_eq!(s.state().rng_cursor, before);
        s.expect_in_zone(ID, "graveyard");
    }

    mod base {
        use super::*;

        #[test]
        fn r5253000_summons_a_dormant_starship_holding_two_different_random_starship_pieces() {
            let mut seen: IndexSet<String> = IndexSet::new();
            for n in 0..8 {
                let mut s = holding(false, &format!("starflight-{n}"));
                s.play(ID, json!({}));
                let ship = the_ship(&s);
                assert_eq!(hull_def_of(s.state(), &ship.def_id), DORMANT_STARSHIP_DEF_ID);
                assert!(!ship.radiant);
                let pieces = starship_pieces_of(&ship);
                assert_eq!(pieces.len(), 2, "{pieces:?}");
                // R3563000: one run's draws differ.
                assert_ne!(pieces[0].def_id, pieces[1].def_id);
                for piece in nonempty(pieces, "the pieces fused") {
                    assert!(prints_piece(&piece.def_id), "{} is a Starship Piece", piece.def_id);
                    assert!(!crate::card_def(&piece.def_id).is_token(), "{}", piece.def_id);
                    assert_eq!(piece.radiant, None, "{}", piece.def_id);
                    seen.insert(piece.def_id);
                }
            }
            assert!(seen.len() > 2, "{seen:?}");
        }

        #[test]
        fn r5344000_no_piece_it_draws_is_immutable_so_the_hull_takes_both() {
            crate::register_all();
            let pool = crate::query::query_whole(&crate::query::starship_pieces());
            assert!(!pool.is_empty());
            let immutable: Vec<&str> = pool
                .iter()
                .filter(|def| {
                    has_keyword(&def.base.keywords, KeywordKind::Immutable)
                        || has_keyword(&def.radiant.keywords, KeywordKind::Immutable)
                })
                .map(|def| def.id.as_str())
                .collect();
            assert!(immutable.is_empty(), "S #177 lost Immutable in #7372: {immutable:?}");
            for n in 0..8 {
                let mut s = holding(false, &format!("starflight-both-{n}"));
                s.play(ID, json!({}));
                let pieces = starship_pieces_of(&the_ship(&s));
                assert_eq!(pieces.len(), 2, "{n}: {pieces:?}");
                assert!(pieces.iter().all(|piece| prints_piece(&piece.def_id)), "{pieces:?}");
            }
        }

        #[test]
        fn r1852003_it_launches_by_hand_at_its_usual_price() {
            let mut s = holding(false, "starflight-launch");
            s.play(ID, json!({}));
            let ship = the_ship(&s);
            assert_eq!(hand_launch_cost(s.state(), &ship), Some(STARSHIP_LAUNCH_COST));
            let decls = jackioh_engine::subsystems::activate::abilities_of(s.state(), &ship);
            let launch = must(decls.iter().find(|decl| decl.id == STARSHIP_LAUNCH_ABILITY), "the launch");
            assert_eq!(launch.label, format!("Launch ({STARSHIP_LAUNCH_COST})"));
            crate::launch_starship(&mut s, &ship.id);
            assert!(is_launched_starship(s.card(&ship.id)));
        }

        #[test]
        fn r129_with_no_open_zone_it_summons_nothing_and_draws_nothing() {
            fills_no_zone(false);
        }

        #[test]
        fn r386_pieces_reads_through_param() {
            let mut s = holding(false, "starflight-param");
            step_param(s.card_mut(ID), "pieces", 1);
            s.play(ID, json!({}));
            assert_eq!(starship_pieces_of(&the_ship(&s)).len(), 3);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r129_with_no_open_zone_it_summons_nothing_and_draws_nothing() {
            fills_no_zone(true);
        }

        #[test]
        fn r5253000_the_pieces_fused_are_radiant() {
            let mut s = holding(true, "starflight-radiant");
            s.play(ID, json!({}));
            let ship = the_ship(&s);
            assert_eq!(hull_def_of(s.state(), &ship.def_id), DORMANT_STARSHIP_DEF_ID);
            let pieces = starship_pieces_of(&ship);
            assert_eq!(pieces.len(), 2, "{pieces:?}");
            for piece in nonempty(pieces, "the pieces fused") {
                assert!(prints_piece(&piece.def_id), "{}", piece.def_id);
                assert_eq!(piece.radiant, Some(true), "{}", piece.def_id);
            }
        }
    }
}
