//! SPEC §8.14 FvH #16.1 Travertine Stack (R5235000, R7760001).
//! It prints no Temporary: its count is the one #16 gives it (R5238000), which a printed one would floor
//! (R2179001). At (9999) it is played only at a lowered price, as FvH #3's. Since R7760001 it has Cast on
//! Discard (R5865010): any discard, Temporary's included, casts it from its graveyard, so its payout is its
//! text as it resolves, played or cast: `next_turn_mana` (R5382010), the next refresh's rider (§6.3 Mana,
//! R169); `gain_market_credits` (R1840005, as R2250001); a `summon` of #16.2 per R64, none with no open zone
//! (R129). Kept for replays (R767000): `script_before_7760` paid out from its graveyard on its own
//! `Discarded`; `script_before_5382` did so too and kept the mana at once, where a Temporary discard's, gained
//! in cleanup after the turn's Float was counted, was gone at the next refresh (R62).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-016-1";

/// FvH #16.2 Living Travertine.
const GOLEM: &str = "felinorsvshumans-016-2";

/// `now`: the mana at once, as `script_before_5382`.
fn payout(ctx: &EffectContext<'_>, radiant: bool, now: bool) -> Vec<Effect> {
    let mana = json!({ "amount": param(ctx, "mana") });
    vec![
        if now { gain_mana(json_as(mana)) } else { next_turn_mana(json_as(mana)) },
        gain_market_credits(json_as(json!({ "amount": param(ctx, "credits") }))),
        summon(json_as(json!({ "defId": GOLEM, "radiant": radiant }))),
    ]
}

/// `radiant`: the face its Living Travertine arrives on; `casts`: Cast on Discard (R7760001), else its own
/// `Discarded` pays out from its graveyard.
fn stack(radiant: bool, now: bool, casts: bool) -> Script {
    if casts {
        return Script {
            cry: Some(hook(move |ctx| payout(ctx, radiant, now))),
            static_flags: Some(json_as(json!({ "castOnDiscard": true }))),
            ..Script::default()
        };
    }
    Script {
        cry: Some(hook(move |ctx| payout(ctx, radiant, now))),
        graveyard_triggers: vec![TriggerDef::new(
            "felinorsvshumans-016-1-discarded",
            &[GameEventType::Discarded],
            move |ctx, event| {
                let GameEvent::Discarded { instance_id, .. } = event else {
                    return Vec::new();
                };
                if ctx.self_.as_ref().is_some_and(|card| card.id == *instance_id) {
                    payout(ctx, radiant, now)
                } else {
                    Vec::new()
                }
            },
        )],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: stack(false, false, true),
        radiant: stack(true, false, true),
    }
}

/// R767000: paid out on its own `Discarded`, no cast, for the replays `KEPT_SCRIPTS` folds under it.
pub fn script_before_7760() -> CardScripts {
    CardScripts {
        base: stack(false, false, false),
        radiant: stack(true, false, false),
    }
}

/// R767000: the mana at once, for the replays `KEPT_SCRIPTS` folds under it.
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: stack(false, true, false),
        radiant: stack(true, true, false),
    }
}

#[cfg(test)]
mod tests {
    use super::{GOLEM, ID};
    use crate::testing::*;

    /// As FvH #3 sets it.
    const LOWERED: i32 = 2;

    fn credits(s: &Scenario) -> i32 {
        s.state().players[P1].market_credits.unwrap_or(0)
    }

    /// p1 holds the Stack, its price lowered, beside `with`.
    fn holding(seed: &str, radiant: bool, with: Value) -> Scenario {
        let mut hand = vec![json!({ "def": ID, "radiant": radiant, "costOverride": LOWERED })];
        hand.push(with);
        weapon_board(seed, json!({ "hand": hand }), json!({ "hand": [FILLER] }))
    }

    /// `mana` now, `next` at the next refresh, `gained` Credits and a Living Travertine on `radiant` in
    /// lane 1.
    fn expect_payout(s: &mut Scenario, mana: i32, next: i32, gained: i32, radiant: bool) {
        s.expect_mana(P1, mana);
        assert_eq!(s.state().players[P1].mana.next_turn_mod, next, "R5382010: the mana comes next turn");
        assert_eq!(credits(s), gained);
        let golem = s.unit_at(P1, 1);
        assert_eq!((golem.def_id.as_str(), golem.radiant), (GOLEM, radiant));
    }

    /// p1 holds the Stack with Temporary 1, so its controller's end of turn discards it (R2179001): the
    /// payout comes then, and its mana at p1's next refresh.
    fn discarded_by_temporary(seed: &str, radiant: bool, mana: i32, gained: i32) {
        let mut s = weapon_board(
            seed,
            json!({ "hand": [card_spec(ID, radiant), FILLER] }),
            json!({ "hand": [FILLER] }),
        );
        s.card_mut(ID).granted_keywords = vec![Keyword::TEMPORARY];
        let stack = s.card(ID).clone();
        s.end_turn();
        s.expect_in_zone(&stack, "graveyard");
        assert_eq!(s.count("discarded"), 1, "radiant {radiant}: Temporary's discard");
        assert_eq!(credits(&s), gained, "radiant {radiant}");
        let golem = s.unit_at(P1, 1);
        assert_eq!((golem.def_id.as_str(), golem.radiant), (GOLEM, radiant));
        assert_eq!(
            s.state().players[P1].mana.next_turn_mod,
            mana,
            "radiant {radiant}: kept for p1's refresh"
        );
        crate::next_turn_of(&mut s, P1);
        s.expect_mana(P1, MAX_MANA + mana);
    }

    #[test]
    fn at_its_printed_9999_it_cannot_be_played() {
        let s = weapon_board("fvh016-1-printed", json!({ "hand": [ID, FILLER], "mana": 10 }), json!({}));
        assert!(!s.can_play(ID));
    }

    mod base {
        use super::*;

        #[test]
        fn r5382010_played_it_gains_2_mana_next_turn_and_15_credits_and_summons_a_living_travertine() {
            let mut s = holding("fvh016-1-played", false, json!(FILLER));
            s.play(ID, json!({}));
            expect_payout(&mut s, MAX_MANA - LOWERED, 2, 15, false);
            crate::next_turn_of(&mut s, P1);
            s.expect_mana(P1, MAX_MANA + 2);
        }

        #[test]
        fn r767000_the_kept_script_gains_the_mana_at_once() {
            crate::under_kept(ID, super::super::script_before_5382(), || {
                let mut s = holding("fvh016-1-kept", false, json!(FILLER));
                s.play(ID, json!({}));
                expect_payout(&mut s, MAX_MANA - LOWERED + 2, 0, 15, false);
            });
        }

        #[test]
        fn r2250001_discarded_it_pays_the_same() {
            let mut s = holding("fvh016-1-discarded", false, json!(HINDER));
            let stack = s.card(ID).clone();
            let hinder = query_cost(&crate::card_def(HINDER));
            s.play(HINDER, json!({}));
            s.expect_in_zone(&stack, "graveyard");
            assert_eq!(s.last_count("discarded"), 1);
            expect_payout(&mut s, MAX_MANA - hinder, 2, 15, false);
        }

        #[test]
        fn r5382010_a_temporary_discard_pays_out_and_its_2_mana_comes_at_the_next_refresh() {
            discarded_by_temporary("fvh016-1-temporary", false, 2, 15);
        }

        #[test]
        fn r7760001_a_discard_casts_it_from_the_graveyard_as_no_play() {
            let mut s = holding("fvh016-1-cast", false, json!(HINDER));
            let stack = s.card(ID).clone();
            s.play(HINDER, json!({}));
            let cast = s.events().iter().any(|event| {
                matches!(event, GameEvent::CardPlayed { instance_id, on_draw: Some(true), .. }
                    if *instance_id == stack.id)
            });
            assert!(cast, "Cast on Discard cast it, as no play (R5865010)");
            s.expect_in_zone(&stack, "graveyard");
            assert_eq!(credits(&s), 15, "paid out once");
        }

        #[test]
        fn r7760001_r767000_the_kept_script_pays_out_from_the_graveyard_without_a_cast() {
            crate::under_kept(ID, super::super::script_before_7760(), || {
                let mut s = holding("fvh016-1-kept-7760", false, json!(HINDER));
                let hinder = query_cost(&crate::card_def(HINDER));
                s.play(HINDER, json!({}));
                assert_eq!(s.last_count("cardPlayed"), 1, "Hinder's play alone");
                expect_payout(&mut s, MAX_MANA - hinder, 2, 15, false);
            });
        }

        #[test]
        fn r129_with_no_open_zone_no_golem_comes() {
            let mut s = weapon_board(
                "fvh016-1-full",
                json!({
                    "hand": [{ "def": ID, "costOverride": LOWERED }, FILLER],
                    "field": ["stand-in (1) 1/1", "stand-in (1) 1/1", "stand-in (1) 1/1", "stand-in (1) 1/1", "stand-in (1) 1/1"],
                }),
                json!({ "hand": [FILLER] }),
            );
            s.play(ID, json!({}));
            s.expect_mana(P1, MAX_MANA - LOWERED);
            assert_eq!(credits(&s), 15);
            assert_eq!(s.last_count("summoned"), 0);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5382010_played_it_gains_4_mana_next_turn_and_30_credits_and_summons_a_radiant_living_travertine() {
            let mut s = holding("fvh016-1-radiant", true, json!(FILLER));
            s.play(ID, json!({}));
            expect_payout(&mut s, MAX_MANA - LOWERED, 4, 30, true);
        }

        #[test]
        fn r5382010_a_temporary_discard_pays_out_and_its_4_mana_comes_at_the_next_refresh() {
            discarded_by_temporary("fvh016-1-radiant-temporary", true, 4, 30);
        }

        #[test]
        fn r2250001_discarded_it_pays_the_same() {
            let mut s = holding("fvh016-1-radiant-discarded", true, json!(HINDER));
            let hinder = query_cost(&crate::card_def(HINDER));
            s.play(HINDER, json!({}));
            expect_payout(&mut s, MAX_MANA - hinder, 4, 30, true);
        }
    }
}
