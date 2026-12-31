//! The Factions' one script: S #95 and #159 to #162, by the cards each names (SPEC §8.10; R10343011, R1420, R4).
//! Its Cry Discovers `cards` of its pool one after another, each added to hand as it is picked and offered no
//! more; a pool run out offers nothing (R129). Radiant: each is Radiant (§5.2). `script_before_10343` adds every
//! one in the order printed (R767000).
//! No mod tests: proven by c095_vanguard_coalition.rs, c159_ethics.rs, c160_golden_accord.rs, c161_pegasus.rs and
//! c162_star_jumper_core.rs.

use jackioh_engine::effects::{add_to_hand, discover_from_catalog, discovered_card};
use jackioh_engine::prelude::*;

const PICKED: &str = "picked";
/// The cards picked so far, by definition.
const PICKS: &str = "picks";
/// How many it Discovers in all, read as its Cry begins.
const WANTED: &str = "wanted";

fn add(def_id: &str, radiant: bool) -> Effect {
    add_to_hand(json_as(json!({ "defId": def_id, "radiant": radiant })))
}

/// The next Discover of what `pool` has left, or none once `wanted` are picked.
fn next_pick(pool: &[&str], radiant: bool, picks: &[String], wanted: i64) -> Option<Effect> {
    let left: Vec<&str> = pool
        .iter()
        .copied()
        .filter(|id| !picks.iter().any(|picked| picked == id))
        .collect();
    if left.is_empty() || picks.len() as i64 >= wanted {
        return None;
    }
    Some(discover_from_catalog(json_as(json!({
        "step": PICKED,
        "query": { "defId": left },
        "prompt": "Discover a card of this faction",
        "radiant": radiant,
        "data": { PICKS: picks, WANTED: wanted },
    }))))
}

fn face(pool: &'static [&'static str], radiant: bool) -> Script {
    let picked = hook(move |ctx| {
        let Some(card) = discovered_card(ctx) else {
            return vec![];
        };
        let mut picks: Vec<String> = ctx.data.get(PICKS).map(|picks| json_as(picks.clone())).unwrap_or_default();
        let wanted = ctx.data.get(WANTED).and_then(Value::as_i64).unwrap_or(0);
        let mut effects = vec![add(&card, radiant)];
        picks.push(card);
        effects.extend(next_pick(pool, radiant, &picks, wanted));
        effects
    });
    Script {
        cry: Some(hook(move |ctx| {
            let wanted = i64::from(param(&*ctx, "cards"));
            next_pick(pool, radiant, &[], wanted).into_iter().collect()
        })),
        resume: IndexMap::from([(PICKED, picked)]),
        ..Script::default()
    }
}

pub fn script(pool: &'static [&'static str]) -> CardScripts {
    CardScripts {
        base: face(pool, false),
        radiant: face(pool, true),
    }
}

/// R767000: before #10343, one `add_to_hand` per card in the order printed, a full hand burning the rest.
pub fn script_before_10343(pool: &'static [&'static str]) -> CardScripts {
    let [base, radiant] = [false, true].map(|radiant| Script {
        cry: Some(hook(move |_ctx| pool.iter().map(|def_id| add(def_id, radiant)).collect())),
        ..Script::default()
    });
    CardScripts { base, radiant }
}

/// What every Faction's tests check, by its id, its pool and its kept script.
#[cfg(test)]
pub(crate) mod proof {
    use crate::testing::*;
    use jackioh_engine::CardScripts;

    const DISCOVERS: usize = 2;
    const OFFERED: usize = 3;

    fn board(id: &str, radiant: bool, hand: Value) -> Scenario {
        crate::register_all();
        let mut held = vec![json!(card_spec(id, radiant))];
        held.extend(hand.as_array().cloned().unwrap_or_default());
        scenario(json!({ "seed": format!("faction-{id}"), "p1": { "hand": held }, "p2": { "hand": [FILLER] } }))
    }

    fn added(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| card.def_id != FILLER).collect()
    }

    /// Plays it and picks the first of each offer: the picks in order.
    fn discover_all(s: &mut Scenario, id: &str, pool: &[&str]) -> Vec<String> {
        s.play(id, json!({}));
        let mut picks: Vec<String> = Vec::new();
        for _ in 0..DISCOVERS {
            let pending = must(s.state().pending.clone(), "the Discover");
            assert_eq!((pending.kind, pending.player_id), (PromptKind::Discover, P1));
            let offer = s.prompt_modes();
            assert_eq!(offer.len(), OFFERED.min(pool.len() - picks.len()), "{offer:?}");
            assert!(offer.iter().all(|card| pool.contains(&card.as_str())), "{offer:?}");
            assert!(offer.iter().all(|card| !picks.contains(card)), "{offer:?} offers {picks:?} again");
            s.answer(pick::mode(&offer[0]));
            picks.push(offer[0].clone());
        }
        assert!(s.state().pending.is_none());
        picks
    }

    pub(crate) fn discovers_two_different(id: &str, pool: &[&str], radiant: bool) {
        let mut s = board(id, radiant, json!([FILLER]));
        let picks = discover_all(&mut s, id, pool);
        let made = added(&s);
        assert_eq!(def_ids(&made), picks);
        assert!(made.iter().all(|card| card.radiant == radiant && card.owner == P1));
        assert!(made.iter().all(|card| card.cost_override.is_none() && card.cost_mod == 0));
    }

    pub(crate) fn a_full_hand_burns_the_second(id: &str, pool: &[&str]) {
        let mut s = board(id, false, filler(HAND_CAP as usize - 1));
        let picks = discover_all(&mut s, id, pool);
        assert_eq!(def_ids(&added(&s)), picks[..1]);
        s.expect_in_zone(picks[1].as_str(), "graveyard");
    }

    pub(crate) fn the_kept_script_adds_them_all(id: &str, pool: &[&str], kept: fn() -> CardScripts) {
        for radiant in [false, true] {
            crate::under_kept(id, kept(), || {
                let mut s = board(id, radiant, json!([]));
                s.play(id, json!({}));
                let made = added(&s);
                assert_eq!(def_ids(&made), pool);
                assert!(made.iter().all(|card| card.radiant == radiant));
            });
        }
    }
}
