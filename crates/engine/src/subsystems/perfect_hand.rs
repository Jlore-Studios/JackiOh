//! B5 E34, the perfect-hand scorer (SPEC §8.7 C+ #27, §10.7, R29, R387, R416, R1446): the Zephyrs dry run
//! (R29) on a state copy with its own seed, not the match rng; this adds the face, the order (score, then id:
//! indices repeat across sets), playable cards first (R7407000) and the hand.

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::prelude::json_as;
use crate::script::Effect;
use crate::state::{CardInstance, GameState};
use crate::subsystems::judge::ask_cards;
use crate::subsystems::scorer::{Scored, ScorerOptions, dry_run_base, perfect_pool, score_pool};
use crate::wire::{PlayerId, Zone};

/// `rank_perfect_hand`'s options.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RankPerfectHandOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub self_def_id: Option<String>,
}

/// R9991001: the best (or with `worst` the last) card of `rank_perfect_hand`, by id, as the action's log keeps
/// it: a helpful cast's, a harmful one's (R7784009), a wish's.
pub fn perfect_pick(
    state: &mut GameState,
    viewer: PlayerId,
    options: RankPerfectHandOptions,
    worst: bool,
) -> Option<String> {
    ask_cards(state, |state| {
        let mut ranked = rank_perfect_hand(state, viewer, options).into_iter();
        let pick = if worst { ranked.next_back() } else { ranked.next() };
        pick.map(|scored| scored.def.id).into_iter().collect()
    })
    .into_iter()
    .next()
}

/// `replace_hand_with_perfect`'s argument.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ReplaceHandWithPerfectArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    /// R7407000: deal from `deal_perfect_hand`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playable_first: Option<bool>,
}

/// R416, R1446: the perfect pool less `selfDefId`'s (R387), best first.
pub fn rank_perfect_hand(
    state: &GameState,
    viewer: PlayerId,
    options: RankPerfectHandOptions,
) -> Vec<Scored> {
    let pool = perfect_pool(Some(state), options.self_def_id.as_deref());
    let radiant = options.radiant == Some(true);
    let scorer_options = ScorerOptions {
        radiant: Some(radiant),
    };
    let mut ranked = score_pool(state, viewer, &scorer_options, &pool);
    // Ties go by id.
    ranked.sort_by(|a, b| a.against(b).then_with(|| a.def.id.cmp(&b.def.id)));
    ranked
}

/// R7407000: `rank_perfect_hand`, the cards playable after a Refresh (R364) first; off main, as ranked.
/// Its top `count` cards: once as many are playable, no other is tried.
pub fn deal_perfect_hand(
    state: &GameState,
    viewer: PlayerId,
    options: RankPerfectHandOptions,
    count: usize,
) -> Vec<Scored> {
    let radiant = options.radiant == Some(true);
    // R9991000: judged at the mana the Refresh leaves, which is what the hand will be played with.
    let mut full = state.clone();
    crate::mana::refresh_some_mana(&mut full.players[viewer], i32::MAX);
    let mut ranked = rank_perfect_hand(&full, viewer, options);
    let Some(mut refreshed) = dry_run_base(&full, viewer) else {
        ranked.truncate(count);
        return ranked;
    };
    let mut playable: Vec<Scored> = Vec::new();
    let mut dead: Vec<Scored> = Vec::new();
    for scored in ranked {
        if playable.len() == count {
            break;
        }
        if playable_now(&mut refreshed, viewer, &scored.def.id, radiant) {
            playable.push(scored);
        } else {
            dead.push(scored);
        }
    }
    playable.extend(dead);
    playable.truncate(count);
    playable
}

/// Whether the card lists a play from `base`'s hand.
fn playable_now(base: &mut GameState, viewer: PlayerId, def_id: &str, radiant: bool) -> bool {
    let mut card = crate::state::new_instance(&mut *base, def_id, viewer, Zone::Hand { player: viewer });
    card.radiant = radiant;
    base.players[viewer].hand.push(card.clone());
    let playable = !crate::play_choices::play_actions_for(base, viewer, &card).is_empty();
    base.players[viewer].hand.pop();
    playable
}

/// R416: other hand cards to the graveyard (a replace; tokens cease, R11), then the top N (hand size),
/// ranked first (R7407000's deal with `playableFirst`), at printed cost.
pub fn replace_hand_with_perfect(args: ReplaceHandWithPerfectArgs) -> Effect {
    Effect::new("replaceHandWithPerfect", move |ctx| {
        let hand: Vec<CardInstance> = ctx.sink.state.players[ctx.controller].hand.clone();
        if hand.is_empty() {
            return;
        }
        let radiant = args.radiant == Some(true);
        let self_def_id = ctx
            .live_self()
            .map(|card| card.def_id.clone())
            .or_else(|| ctx.def_id.clone());
        let options = RankPerfectHandOptions {
            radiant: Some(radiant),
            self_def_id,
        };
        let (controller, count) = (ctx.controller, hand.len());
        let picks = ask_cards(ctx.sink.state, |state| {
            let ranked = if args.playable_first == Some(true) {
                deal_perfect_hand(state, controller, options, count)
            } else {
                rank_perfect_hand(state, controller, options)
            };
            ranked
                .into_iter()
                .take(count)
                .map(|scored| scored.def.id)
                .collect()
        });
        for card in &hand {
            let mut card = card.clone();
            let result = crate::zones::move_to_zone(
                ctx.sink.state,
                &mut card,
                crate::zones::OffFieldZone::Graveyard,
                Default::default(),
            );
            let landed = crate::zones::live_or(ctx.sink.state, &card);
            crate::zones::report_graveyard_landing(&mut ctx.sink, &landed, result);
        }
        for def_id in &picks {
            let effect = crate::effects::add_to_hand::add_to_hand(json_as(
                json!({ "defId": def_id, "radiant": radiant }),
            ));
            (effect.apply)(ctx);
        }
    })
}
