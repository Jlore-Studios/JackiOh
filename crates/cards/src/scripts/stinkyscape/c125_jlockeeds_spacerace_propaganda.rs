//! Stinkyscape #125 Jlockeed's Spacerace Propaganda (SPEC §8.10 row 125; §2.4, §6.2, ST8, R384, R482, R1857001,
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
    use crate::testing::*;

    const PROPAGANDA: &str = "stinkyscape-125";
    const ABILITY: &str = "propaganda";

    fn standing(radiant: bool, fillers: usize) -> Scenario {
        scenario(json!({
            "seed": "propaganda",
            "p1": {
                "hand": (0..fillers).map(|_| json!(FILLER)).collect::<Vec<_>>(),
                "backrow": [{ "def": PROPAGANDA, "lane": 1, "radiant": radiant }],
                "library": filler(6),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }))
    }

    fn added(s: &Scenario) -> Vec<(String, bool)> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::AddedToHand { player: P1, instance_id, .. } => {
                    let card = s.card(instance_id);
                    Some((card.def_id.clone(), card.radiant))
                }
                _ => None,
            })
            .collect()
    }

    fn prints_piece(def_id: &str) -> bool {
        has_keyword(&crate::card_def(def_id).base.keywords, KeywordKind::StarshipPiece)
    }

    #[test]
    fn r384_its_activate_adds_one_random_starship_piece_once_a_turn() {
        let mut s = standing(false, 1);
        s.activate(PROPAGANDA, json!({ "ability": ABILITY }));
        let first = added(&s);
        assert_eq!(first.len(), 1, "{first:?}");
        assert!(prints_piece(&first[0].0), "{first:?}");
        assert!(!first[0].1);
        s.expect_refused(|s| s.activate(PROPAGANDA, json!({ "ability": ABILITY })));
        s.end_turn().end_turn();
        s.activate(PROPAGANDA, json!({ "ability": ABILITY }));
        assert_eq!(added(&s).len(), 1);
    }

    #[test]
    fn r1878000_the_piece_is_drawn_from_the_starship_piece_pool() {
        let mut seen: IndexSet<String> = IndexSet::new();
        for i in 0..10 {
            let mut s = scenario(json!({
                "seed": format!("propaganda-{i}"),
                "p1": { "hand": [FILLER], "backrow": [{ "def": PROPAGANDA, "lane": 1 }], "library": filler(4) },
                "p2": idle(),
            }));
            s.activate(PROPAGANDA, json!({ "ability": ABILITY }));
            for (def_id, _) in added(&s) {
                assert!(prints_piece(&def_id), "{def_id}");
                assert_ne!(def_id, DORMANT_STARSHIP_DEF_ID);
                seen.insert(def_id);
            }
        }
        assert!(seen.len() > 1, "{seen:?}");
    }

    #[test]
    fn s2_4_a_full_hand_burns_the_piece() {
        let mut s = standing(false, 10);
        s.activate(PROPAGANDA, json!({ "ability": ABILITY }));
        assert!(added(&s).is_empty());
        let burned: Vec<&GameEvent> = s
            .last_events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Burned { def_id, .. } if prints_piece(def_id)))
            .collect();
        assert_eq!(burned.len(), 1, "{burned:?}");
    }

    #[test]
    fn radiant_adds_a_radiant_piece() {
        let mut s = standing(true, 1);
        s.activate(PROPAGANDA, json!({ "ability": ABILITY }));
        let added = added(&s);
        assert_eq!(added.len(), 1, "{added:?}");
        assert!(added[0].1, "Radiant");
    }
}
