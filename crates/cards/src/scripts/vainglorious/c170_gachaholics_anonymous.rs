//! SPEC §8.16 VG #170 Gachaholics Anonymous (R8853000, R5865100, R7758000, R7783004, R7768001, R384, R1438, R1440).
//! Activate, once a turn (R384): a luck-based card (R7768001) with Disenchant; on a luck-based coin's heads
//! (R1440) it also gets Lucky (R1438), Radiant 1 to 4 (R7783004).

use jackioh_engine::effects::{AddRandomFromCatalogArgs, add_random_from_catalog};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-170";

/// The base face's "Lucky +1".
const LUCKY: i32 = 1;
/// The Radiant face's "Lucky +1 to +4": its most.
const RADIANT_LUCKY_MOST: i32 = 4;
pub(crate) const RADIANT_LUCKY_MOST_BEFORE_8853: i32 = 5;

fn pull(radiant_most: Option<i32>, pool: fn() -> CatalogQueryArgs) -> Hook {
    hook(move |ctx| {
        let lucky = ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me)) + luck_of(&*ctx.state, ctx.controller);
        let coin = flip_coin(ctx, lucky);
        let given = coin.heads().then(|| match radiant_most {
            Some(most) => {
                let most = param_or(&*ctx, "mostLucky", most);
                LUCKY + ctx.rng.int(most)
            }
            None => param_or(&*ctx, "lucky", LUCKY),
        });
        let ranged = given.zip(radiant_most).map(|(given, most)| {
            let most = param_or(&*ctx, "mostLucky", most);
            report_chance(ChanceRoll::range(given, 0, LUCKY, LUCKY + most - 1, |lucky| format!("Lucky +{lucky}")))
        });
        let mut effects: Vec<Effect> = ranged.into_iter().collect();
        effects.extend([
            report_rolls(RollKind::Coin, ROLL_COIN_SIDES, vec![coin]),
            add_random_from_catalog(AddRandomFromCatalogArgs {
                query: Some(pool()),
                keywords: Some(vec![Keyword::Disenchant]),
                lucky: given,
                ..AddRandomFromCatalogArgs::default()
            }),
        ]);
        effects
    })
}

pub(crate) fn face(radiant_most: Option<i32>, pool: fn() -> CatalogQueryArgs) -> Script {
    Script {
        activations: vec![ActivationDecl {
            id: "pull".to_string(),
            label: "Add a random luck-based card to your hand".to_string(),
            uses: ActivationUses::Count(1),
            cost: None,
            targets: Vec::new(),
            modes: Vec::new(),
            can_activate: None,
            has: None,
            run: pull(radiant_most, pool),
        }],
        ..Script::default()
    }
}

/// R7768001: a call, not a bare function path: `spec index` lists a pool's drawers by their calls.
fn luck_pool() -> CatalogQueryArgs {
    crate::query::benefit_from_luck()
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(None, luck_pool),
        radiant: face(Some(RADIANT_LUCKY_MOST), luck_pool),
    }
}

/// R767000 (#8853).
pub fn script_before_8853() -> CardScripts {
    CardScripts {
        base: face(None, luck_pool),
        radiant: face(Some(RADIANT_LUCKY_MOST_BEFORE_8853), luck_pool),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, LUCKY, RADIANT_LUCKY_MOST};
    use crate::testing::*;

    fn pulled(seed: &str, radiant: bool) -> (Scenario, CardInstance) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "backrow": [card_spec(ID, radiant)], "hand": [FILLER], "library": filler(4) },
            "p2": idle(),
        }));
        s.activate(ID, json!({}));
        let added = s.hand(P1).into_iter().nth(1).expect("a card added");
        (s, added)
    }

    fn heads(s: &Scenario) -> bool {
        s.last_events().iter().any(|event| {
            matches!(event, GameEvent::Rolled { kind: RollKind::Coin, rolls, .. } if rolls.iter().any(RollResult::heads))
        })
    }

    fn check(radiant: bool, most: i32) {
        let (mut saw_heads, mut saw_tails) = (false, false);
        for n in 0..24 {
            let (s, added) = pulled(&format!("vg-170-{radiant}-{n}"), radiant);
            let def = card_def(&added.def_id);
            assert!(crate::query::benefits_from_luck(&def), "{}", def.id);
            assert!(has_keyword(&s.stats(&added).keywords, KeywordKind::Disenchant), "{}", def.id);
            // R6554000: a printed Unlucky cancels what was given; count both halves.
            let cancelled = added
                .given_luck_cancelled
                .as_ref()
                .and_then(|record| record.values().copied().max())
                .unwrap_or(0);
            let given = given_lucky_on(&added) + cancelled;
            if heads(&s) {
                saw_heads = true;
                assert!(
                    (LUCKY..=most).contains(&given),
                    "heads gives Lucky {LUCKY} to {most}, not {given}: {} {:?} {:?}",
                    def.id,
                    added.granted_keywords,
                    added.given_luck_cancelled
                );
            } else {
                saw_tails = true;
                assert_eq!(given, 0, "tails gives no Lucky");
            }
        }
        assert!(saw_heads && saw_tails, "sometimes, not always");
    }

    #[test]
    fn r384_it_activates_once_a_turn() {
        let mut s = scenario(json!({
            "seed": "vg-170-once",
            "p1": { "backrow": [ID], "hand": [FILLER], "library": filler(4) },
            "p2": idle(),
        }));
        s.activate(ID, json!({}));
        assert!(s.activations_of(ID).is_empty(), "spent this turn");
    }

    mod base {
        use super::*;

        #[test]
        fn r7783004_adds_a_luck_based_card_with_disenchant_and_on_heads_lucky_1() {
            check(false, LUCKY);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7783004_on_heads_lucky_1_to_5() {
            check(true, RADIANT_LUCKY_MOST);
        }
    }
}
