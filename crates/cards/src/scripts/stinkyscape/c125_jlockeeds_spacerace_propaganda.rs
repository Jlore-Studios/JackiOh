//! Stinkyscape #125 Jlockeed's Spacerace Propaganda (SPEC §8.10 row 125; §2.4, §6.2, ST8, R384, R386, R482, R1857001,
//! R1878000, R9131008, R767000).
//! Start of turn (R9131008): one random Starship Piece of its controller's hand that can cost less does, by
//! `discount`; with no Piece in hand, a card of S #124's pool (`query::starship_pieces()`) is added, a full
//! hand burning it. `script_before_9131` keeps the Activate that added one.

use jackioh_engine::mana::is_x_cost;
use jackioh_engine::prelude::*;
use jackioh_engine::query::zone_cards;
use jackioh_engine::zones::OffFieldZone;

pub const ID: &str = "stinkyscape-125";

fn add_piece(radiant: bool) -> Effect {
    add_random_from_catalog(AddRandomFromCatalogArgs {
        query: Some(crate::query::starship_pieces()),
        radiant: radiant.then_some(true),
        ..AddRandomFromCatalogArgs::default()
    })
}

/// R9131008: a Piece at (0), or priced X, can cost no less (R65), so it is never the one picked.
fn start_of_turn(ctx: &mut EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    let state = &*ctx.state;
    let hand = zone_cards(state, ctx.controller, OffFieldZone::Hand);
    let pieces: Vec<&CardInstance> = hand
        .iter()
        .filter(|card| is_starship_piece(state, card))
        .collect();
    if pieces.is_empty() {
        return vec![add_piece(radiant)];
    }
    let cheaper: Vec<String> = pieces
        .into_iter()
        .filter(|card| !is_x_cost(state, card) && effective_cost(state, card, CostOptions::default()) > 0)
        .map(|card| card.id.clone())
        .collect();
    let discount = param(&*ctx, "discount");
    ctx.rng
        .pick(&cheaper)
        .map(|id| {
            set_cost_mod(json_as(json!({
                "target": { "of": "instance", "instanceId": id },
                "amount": -discount,
            })))
        })
        .into_iter()
        .collect()
}

fn propaganda(radiant: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |ctx| start_of_turn(ctx, radiant))),
        ..Script::default()
    }
}

fn campaigning(radiant: bool) -> Script {
    let label = if radiant {
        "Add a random Radiant Starship Piece to your hand"
    } else {
        "Add a random Starship Piece to your hand"
    };
    let campaign = ActivationDecl {
        id: "propaganda".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |_ctx| vec![add_piece(radiant)]),
    };
    Script {
        activations: vec![campaign],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: propaganda(false),
        radiant: propaganda(true),
    }
}

/// R767000: before #9131, an Activate that added a Piece.
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: campaigning(false),
        radiant: campaigning(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const PROPAGANDA: &str = "stinkyscape-125";
    const ABILITY: &str = "propaganda";
    const DEAR: &str = "stinkyscapeplus-152"; // Venomous Rounds: a Starship Piece at (2)
    const CHEAP: &str = "stinkyscapeplus-149"; // Flaming Rounds: a Starship Piece at (1)
    const FULL_HAND: usize = 10;

    fn holding(seed: &str, radiant: bool, hand: Vec<&str>) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "hand": hand,
                "backrow": [{ "def": PROPAGANDA, "lane": 1, "radiant": radiant }],
                "library": filler(6),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }))
    }

    fn standing(radiant: bool, fillers: usize) -> Scenario {
        holding("propaganda", radiant, vec![FILLER; fillers])
    }

    /// Through the opponent's turn to the start of its controller's.
    fn next_start(s: &mut Scenario) {
        s.end_turn();
        assert!(added(s).is_empty(), "nothing at the opponent's start of turn");
        s.end_turn();
        assert_eq!(s.state().active, P1);
    }

    /// The cards added to p1's hand by the last step, but not the turn's draw from the deck.
    fn added(s: &Scenario) -> Vec<(String, bool)> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::AddedToHand { player: P1, instance_id, .. } => {
                    let card = s.card(instance_id);
                    (card.def_id != FILLER).then(|| (card.def_id.clone(), card.radiant))
                }
                _ => None,
            })
            .collect()
    }

    fn prints_piece(def_id: &str) -> bool {
        has_keyword(&crate::card_def(def_id).base.keywords, KeywordKind::StarshipPiece)
    }

    fn cost_in_hand(s: &Scenario, def_id: &str) -> i32 {
        let card = s.hand(P1).into_iter().find(|card| card.def_id == def_id).expect("the Piece in hand");
        effective_cost(s.state(), &card, CostOptions::default())
    }

    #[test]
    fn r9131008_with_no_piece_in_hand_its_start_of_turn_adds_one() {
        for radiant in [false, true] {
            let mut s = standing(radiant, 1);
            next_start(&mut s);
            let first = added(&s);
            assert_eq!(first.len(), 1, "{first:?}");
            assert!(prints_piece(&first[0].0), "{first:?}");
            assert_eq!(first[0].1, radiant, "Radiant on the Radiant face");
            assert!(s.activations_of(PROPAGANDA).is_empty(), "it has no Activate");
        }
    }

    #[test]
    fn r9131008_with_a_piece_in_hand_it_costs_less_each_start_and_none_is_added() {
        for (radiant, costs) in [(false, [1, 0]), (true, [0, 0])] {
            let mut s = holding("propaganda", radiant, vec![DEAR, FILLER]);
            assert_eq!(cost_in_hand(&s, DEAR), 2);
            for cost in costs {
                next_start(&mut s);
                assert_eq!(cost_in_hand(&s, DEAR), cost, "radiant {radiant}");
                assert!(added(&s).is_empty(), "radiant {radiant}");
            }
            next_start(&mut s);
            assert!(added(&s).is_empty(), "a Piece at (0) is still a Piece in hand");
            assert_eq!(cost_in_hand(&s, DEAR), 0);
        }
    }

    #[test]
    fn r9131008_the_piece_that_costs_less_is_picked_at_random_and_never_one_at_0() {
        let mut dear = 0;
        let mut cheap = 0;
        for seed in 0..20 {
            let mut s = holding(&format!("propaganda-pick-{seed}"), false, vec![DEAR, CHEAP, FILLER]);
            next_start(&mut s);
            let costs = (cost_in_hand(&s, DEAR), cost_in_hand(&s, CHEAP));
            match costs {
                (1, 1) => dear += 1,
                (2, 0) => {
                    cheap += 1;
                    next_start(&mut s);
                    assert_eq!((cost_in_hand(&s, DEAR), cost_in_hand(&s, CHEAP)), (1, 0), "the one that can fall");
                }
                other => panic!("one Piece, by one: {other:?}"),
            }
        }
        assert!(dear > 0 && cheap > 0, "{dear} and {cheap}");
    }

    #[test]
    fn r386_the_discount_reads_through_param() {
        let mut s = holding("propaganda", false, vec![DEAR, FILLER]);
        let id = s.card(PROPAGANDA).id.clone();
        set_param(s.card_mut(&id), "discount", 2);
        next_start(&mut s);
        assert_eq!(cost_in_hand(&s, DEAR), 0);
    }

    #[test]
    fn r1878000_the_piece_is_drawn_from_the_starship_piece_pool() {
        let mut seen: IndexSet<String> = IndexSet::new();
        for i in 0..10 {
            let mut s = holding(&format!("propaganda-{i}"), false, vec![FILLER]);
            next_start(&mut s);
            for (def_id, _) in added(&s) {
                assert!(prints_piece(&def_id), "{def_id}");
                assert_ne!(def_id, DORMANT_STARSHIP_DEF_ID);
                seen.insert(def_id);
            }
        }
        assert!(seen.len() > 1, "{seen:?}");
    }

    fn pieces_burned(s: &Scenario) -> usize {
        s.last_events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Burned { def_id, .. } if prints_piece(def_id)))
            .count()
    }

    #[test]
    fn s2_4_a_full_hand_burns_the_piece() {
        let mut s = standing(false, FULL_HAND);
        next_start(&mut s);
        assert!(added(&s).is_empty());
        assert_eq!(pieces_burned(&s), 1);
    }

    /// R767000: before #9131 an Activate, once a turn, added the Piece.
    #[test]
    fn r384_r767000_the_kept_script_adds_a_piece_with_its_activate_once_a_turn() {
        crate::under_kept(PROPAGANDA, script_before_9131(), || {
            for radiant in [false, true] {
                let mut s = standing(radiant, 1);
                s.activate(PROPAGANDA, json!({ "ability": ABILITY }));
                let first = added(&s);
                assert_eq!(first.len(), 1, "{first:?}");
                assert!(prints_piece(&first[0].0), "{first:?}");
                assert_eq!(first[0].1, radiant);
                s.expect_refused(|s| s.activate(PROPAGANDA, json!({ "ability": ABILITY })));
                next_start(&mut s);
                assert!(added(&s).is_empty(), "none at the start of the turn");
                s.activate(PROPAGANDA, json!({ "ability": ABILITY }));
                assert_eq!(added(&s).len(), 1);
            }
            let mut s = standing(false, FULL_HAND);
            s.activate(PROPAGANDA, json!({ "ability": ABILITY }));
            assert_eq!(pieces_burned(&s), 1);
        });
    }
}
