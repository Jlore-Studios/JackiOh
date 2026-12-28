//! SPEC §8.19 VG+ #2 Bo Knows Vainglorious (R9663090, R9663091, R29, R222, R33, R360).
//! Core #97's Discover (§10.7's scorer) held to the Vainglorious set (`subsystems::top_three_of`, R9663090); the
//! Radiant face ranks and adds Radiant ones. The card added is marked (`PERFECT_TARGET_KEY`), so its holder alone
//! sees the target the scorer's dry run finds best for it, judged anew in every view of their main phase
//! (`subsystems::perfect_target`, R9663091).

use jackioh_engine::effects::{add_to_hand, chosen_options, discover_from_catalog};
use jackioh_engine::prelude::*;
use jackioh_engine::subsystems::PERFECT_TARGET_KEY;

pub const ID: &str = "vaingloriousplus-002";

const PICKED: &str = "picked";
const OFFERED: i32 = 3;

fn bo(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            let mut discover: DiscoverFromCatalogArgs = json_as(json!({
                "step": PICKED,
                "count": OFFERED,
                "prompt": if radiant {
                    "Discover the perfect Radiant Vainglorious card"
                } else {
                    "Discover the perfect Vainglorious card"
                },
                "radiant": radiant,
            }));
            // A function, as Core #97's: ranked for the state the Discover meets.
            discover.query_fn = Some(Arc::new(move |at| {
                let options = subsystems::ScorerOptions { radiant: Some(radiant) };
                let top = subsystems::top_three_of(at.state, at.controller, &options, SetName::Vainglorious);
                let ids: Vec<&str> = top.iter().map(|scored| scored.def.id.as_str()).collect();
                json_as::<CatalogQueryArgs>(json!({ "defId": ids }))
            }));
            vec![discover_from_catalog(discover)]
        })),
        resume: IndexMap::from([(
            PICKED,
            hook(move |ctx| {
                let Some(picked) = chosen_options(ctx).into_iter().next() else {
                    return vec![];
                };
                vec![add_to_hand(json_as(json!({
                    "defId": picked,
                    "radiant": radiant,
                    "memory": { PERFECT_TARGET_KEY: true },
                })))]
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: bo(false),
        radiant: bo(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::*;

    const BIG: &str = "stand-in (1) 9/9";
    const SMALL: &str = "stand-in (1) 1/1";
    /// Hit Job destroys the Unit it names.
    const REMOVAL: &str = HIT_JOB;

    fn board(radiant: bool, hand: Vec<Value>, theirs: Value) -> Scenario {
        let mut cards = vec![card_spec(ID, radiant)];
        cards.extend(hand);
        let mut s = scenario(json!({
            "seed": "bo",
            "p1": { "hand": cards, "mana": 10, "library": filler(6) },
            "p2": { "hand": filler(1), "field": theirs, "library": filler(6) },
        }));
        s.state_mut().players.p1.auto_end_turn = Some(false);
        s
    }

    fn marked_view(s: &Scenario, viewer: PlayerId, id: &str) -> Option<String> {
        let view = s.view(viewer);
        let HandView::Cards(cards) = &view.you.hand else {
            panic!("the viewer's own hand is listed");
        };
        cards.iter().find(|card| card.instance_id == id).and_then(|card| card.perfect_target.clone())
    }

    fn mark(s: &mut Scenario, def: &str) -> String {
        let id = s.card(def).id.clone();
        s.card_mut(id.as_str()).memory.insert(PERFECT_TARGET_KEY.to_string(), json!(true));
        id
    }

    #[test]
    fn r9663090_it_offers_the_scorer_s_top_three_of_the_vainglorious_set() {
        for radiant in [false, true] {
            let mut s = board(radiant, vec![json!(FILLER)], json!([]));
            s.play(ID, json!({}));
            let offered = s.prompt_modes();
            assert_eq!(offered.len(), 3);
            for id in &offered {
                let def = crate::card_def(id);
                assert_eq!(def.set, SetName::Vainglorious, "{id}");
                assert!(!def.token, "{id}");
            }
            s.answer(pick::mode(&offered[0]));
            let added = s.hand(P1).into_iter().find(|card| card.def_id == offered[0]).expect("it is added");
            assert_eq!(added.radiant, radiant);
            assert!(added.memory.contains_key(PERFECT_TARGET_KEY));
        }
    }

    #[test]
    fn a_full_hand_burns_the_pick() {
        let mut s = board(false, vec![json!(FILLER); HAND_CAP as usize], json!([]));
        s.play(ID, json!({}));
        let offered = s.prompt_modes();
        s.answer(pick::mode(&offered[0]));
        assert_eq!(s.hand(P1).len(), HAND_CAP as usize);
        assert!(s.hand(P1).iter().all(|card| card.def_id != offered[0]));
    }

    #[test]
    fn r9663091_its_holder_sees_the_best_target_as_the_board_changes() {
        let theirs = json!([{ "def": SMALL, "lane": 1 }, { "def": BIG, "lane": 3 }]);
        let mut s = board(false, vec![json!(REMOVAL), json!(FILLER)], theirs);
        let big = s.unit_at(P2, 3).id;
        let small = s.unit_at(P2, 1).id;
        let removal = s.card(REMOVAL).id.clone();
        assert_eq!(marked_view(&s, P1, &removal), None, "unmarked");
        mark(&mut s, REMOVAL);
        assert_eq!(marked_view(&s, P1, &removal), Some(big.clone()));
        s.state_mut().players.p2.units[2] = None;
        assert_eq!(marked_view(&s, P1, &removal), Some(small));
    }

    #[test]
    fn r9663091_the_opponent_never_sees_it() {
        let mut s = board(false, vec![json!(REMOVAL), json!(FILLER)], json!([BIG]));
        let removal = mark(&mut s, REMOVAL);
        assert!(marked_view(&s, P1, &removal).is_some());
        let seen = serde_json::to_string(&s.view(P2)).expect("a view");
        assert!(!seen.contains("perfectTarget"), "neither the target nor the mark");
        // R434: not in a finished game's open hands either.
        s.state_mut().result = Some(json_as(json!({ "winner": "p1", "reason": "concede" })));
        assert!(!serde_json::to_string(&s.view(P2)).expect("a view").contains("perfectTarget"));
    }

    #[test]
    fn r9663091_none_on_the_opponent_s_turn_or_with_no_target() {
        let mut s = board(false, vec![json!(REMOVAL), json!(FILLER)], json!([]));
        let removal = mark(&mut s, REMOVAL);
        assert_eq!(marked_view(&s, P1, &removal), None, "no Unit to name");
        let mut s = board(false, vec![json!(REMOVAL), json!(FILLER)], json!([BIG]));
        let removal = mark(&mut s, REMOVAL);
        s.end_turn();
        assert_eq!(marked_view(&s, P1, &removal), None, "the opponent's turn");
    }
}
