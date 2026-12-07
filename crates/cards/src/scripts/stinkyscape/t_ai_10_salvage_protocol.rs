//! S T-AI-10 Salvage Protocol (SPEC §7, §8.10 row T-AI-10; §2.4, §6.2, R482, R1852000, R1878000, R1881001).
//! Starship Piece's death also fuses a copy into the Dormant Starship (R1852000). Death (§6.2): one random
//! card of `query::starship_pieces()` (R1878000, R1881001, T-AI-3's pool) added to the hand, a full hand
//! burning it (§2.4). Declares no numbers (R482).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-t-ai-10";

const SALVAGED: i32 = 1;

fn face(radiant: bool) -> Script {
    Script {
        death: Some(hook(move |_ctx| {
            vec![add_random_from_catalog(AddRandomFromCatalogArgs {
                query: Some(crate::query::starship_pieces()),
                count: Some(SALVAGED),
                radiant: radiant.then_some(true),
                ..AddRandomFromCatalogArgs::default()
            })]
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

#[cfg(test)]
mod tests {
    use jackioh_engine::config::HAND_CAP;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;

    const SALVAGE: &str = "stinkyscape-t-ai-10";
    const HIT_JOB: &str = "core-016"; // Hit Job: destroy a Unit
    const FILLER: &str = "core-005";

    fn killed(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "field": [{ "def": SALVAGE, "radiant": radiant }], "hand": [HIT_JOB, FILLER], "mana": 10 },
        }));
        let id = s.unit_at(P1, 1).id;
        s.play(HIT_JOB, json!({ "targets": pick::id(&id) }));
        s
    }

    fn salvaged(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| card.def_id != FILLER).collect()
    }

    fn prints_piece(def_id: &str) -> bool {
        has_keyword(&crate::card_def(def_id).base.keywords, KeywordKind::StarshipPiece)
    }

    #[test]
    fn r1881001_r1852000_its_death_fuses_it_and_adds_a_random_starship_piece() {
        let mut seen: IndexSet<String> = IndexSet::new();
        for i in 0..8 {
            let s = killed(false, &format!("salvage-{i}"));
            let ship = dormant_starship_of(s.state(), P1).expect("a Dormant Starship");
            let pieces = starship_pieces_of(ship);
            assert_eq!(pieces.len(), 1);
            assert_eq!(pieces[0].def_id, SALVAGE);
            let added = salvaged(&s);
            assert_eq!(added.len(), 1, "{added:?}");
            assert!(prints_piece(&added[0].def_id), "{}", added[0].def_id);
            assert!(!crate::card_def(&added[0].def_id).is_token());
            assert!(!added[0].radiant);
            seen.insert(added[0].def_id.clone());
        }
        assert!(seen.len() > 1, "{seen:?}");
    }

    #[test]
    fn r2250000_into_a_full_hand_the_piece_burns() {
        let mut hand = vec![json!(HIT_JOB)];
        hand.extend(vec![json!(FILLER); HAND_CAP as usize]);
        let mut s = scenario(json!({
            "seed": "salvage-full",
            "p1": { "field": [SALVAGE], "hand": hand, "mana": 10 },
        }));
        let id = s.unit_at(P1, 1).id;
        s.play(HIT_JOB, json!({ "targets": pick::id(&id) }));
        assert!(salvaged(&s).is_empty(), "no piece in the hand");
        let burned = s.last_events().iter().any(|event| {
            matches!(event, GameEvent::Burned { def_id, .. } if prints_piece(def_id))
        });
        assert!(burned, "the piece burns");
    }

    #[test]
    fn radiant_2_4_and_a_radiant_piece() {
        let mut s = scenario(json!({ "p1": { "field": [{ "def": SALVAGE, "radiant": true }] } }));
        s.expect_stats(SALVAGE, json!({ "attack": 2, "health": 4 }));
        let s = killed(true, "salvage-radiant");
        let added = salvaged(&s);
        assert_eq!(added.len(), 1);
        assert!(added[0].radiant);
    }
}
