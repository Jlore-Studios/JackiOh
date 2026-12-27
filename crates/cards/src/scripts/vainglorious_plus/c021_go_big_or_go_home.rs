//! SPEC §8.19 VG+ #21 Go Big or Go Home (R9663094, R9663095, R1440, R987, R2652001, R3869000, R153, R155). The
//! Jogg's Box at 4 is cast marked, so it ends no turn (`c047_joggs_box::KEEPS_TURN`).

use jackioh_engine::effects::{
    CastHow, CastNewArgs, ChooseModeArgs, add_random_from_catalog, cast_new, choose_mode, chosen_options,
};
use jackioh_engine::prelude::*;

use crate::scripts::classic_plus::c047_joggs_box::{ID as JOGGS_BOX, KEEPS_TURN};

pub const ID: &str = "vaingloriousplus-021";

const COIN: &str = "core-t-coin";
const NARCOR: &str = "stinkyscape-t-narcor";

const FLIPPED: &str = "flipped";
const HEADS_KEY: &str = "heads";
const CASH_OUT: &str = "cashOut";
const FLIP_AGAIN: &str = "flipAgain";

/// The heads that pay at once, and the first that Exile the card.
const TOP: i32 = 8;
const EXILE_AT: i32 = 6;

#[derive(Clone, Copy, Debug)]
enum Prize {
    Coin,
    Narcors { count: i32, radiant: bool },
    Draw(i32),
    JoggsBox,
    Terminus { free: bool, radiant: bool },
}

/// The prize for 1 to `TOP` heads in a row, with the words of its button.
const PRIZES: [(Prize, &str); TOP as usize] = [
    (Prize::Coin, "Cash out: a Coin"),
    (Prize::Narcors { count: 1, radiant: false }, "Cash out: a Narcor"),
    (Prize::Draw(3), "Cash out: draw 3"),
    (Prize::JoggsBox, "Cash out: cast a Jogg's Box"),
    (Prize::Narcors { count: 3, radiant: true }, "Cash out: 3 Radiant Narcors"),
    (Prize::Terminus { free: false, radiant: false }, "Cash out: a Terminus card"),
    (Prize::Terminus { free: true, radiant: false }, "Cash out: a Terminus card that costs (0)"),
    (Prize::Terminus { free: true, radiant: true }, "Jackpot: a Radiant Terminus card that costs (0)"),
];

fn prize_of(heads: i32) -> Option<(Prize, &'static str)> {
    PRIZES.get(usize::try_from(heads - 1).ok()?).copied()
}

fn pay(prize: Prize) -> Vec<Effect> {
    match prize {
        Prize::Coin => vec![add_to_hand(json_as(json!({ "defId": COIN })))],
        Prize::Narcors { count, radiant } => (0..count)
            .map(|_| add_to_hand(json_as(json!({ "defId": NARCOR, "radiant": radiant }))))
            .collect(),
        Prize::Draw(count) => vec![draw(json_as(json!({ "count": count })))],
        Prize::JoggsBox => vec![cast_new(CastNewArgs {
            def: JOGGS_BOX.into(),
            radiant: None,
            how: CastHow {
                memory: Some(IndexMap::from([(KEEPS_TURN.to_string(), json!(true))])),
                ..CastHow::default()
            },
        })],
        Prize::Terminus { free, radiant } => {
            let mut args = json!({ "query": crate::query::terminus_cards(), "radiant": radiant });
            if free {
                args["costOverride"] = json!(0);
            }
            vec![add_random_from_catalog(json_as(args))]
        }
    }
}

/// The prize for `heads`, and the Exile it brings; the Exile first, so a prize that asks leaves the card settled.
fn cash_out(heads: i32) -> Vec<Effect> {
    let Some((prize, _)) = prize_of(heads) else {
        return vec![];
    };
    let mut effects = Vec::new();
    if heads >= EXILE_AT {
        effects.push(exile(json_as(json!({ "target": { "of": "self" } }))));
    }
    effects.extend(pay(prize));
    effects
}

fn flip(ctx: &mut EffectContext<'_>, heads: i32) -> Vec<Effect> {
    // R1440, R987: the card's own Lucky and its player's Luck.
    let own = ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me));
    let lucky = own + luck_of(&*ctx.state, ctx.controller);
    let coin = flip_coin(ctx, lucky);
    let landed = coin.heads();
    let mut effects = vec![report_rolls(RollKind::Coin, ROLL_COIN_SIDES, vec![coin])];
    if !landed {
        return effects;
    }
    let heads = heads + 1;
    let Some((_, label)) = prize_of(heads) else {
        return effects;
    };
    if heads == TOP {
        effects.push(option_taken_cue(label, false));
        effects.extend(cash_out(heads));
        return effects;
    }
    effects.push(choose_mode(ChooseModeArgs {
        options: vec![CASH_OUT.to_string(), FLIP_AGAIN.to_string()],
        step: FLIPPED.to_string(),
        prompt: Some("Cash out, or flip again?".to_string()),
        data: Some(IndexMap::from([(HEADS_KEY.to_string(), json!(heads))])),
        by: None,
        labels: Some(IndexMap::from([
            (CASH_OUT.to_string(), label.to_string()),
            (FLIP_AGAIN.to_string(), "Flip again".to_string()),
        ])),
    }));
    effects
}

fn answered(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let heads = ctx.data.get(HEADS_KEY).and_then(Value::as_i64).unwrap_or(0) as i32;
    match chosen_options(ctx).first().map(String::as_str) {
        Some(CASH_OUT) => cash_out(heads),
        Some(FLIP_AGAIN) => flip(ctx, heads),
        _ => vec![],
    }
}

/// Core #23's return: from the graveyard alone, on the turn it was played (R153, R155).
fn return_to_hand(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let returns = ctx.live_self().is_some_and(|me| {
        me.zone.z() == ZoneName::Graveyard && was_played_this_turn(ctx.state, me.owner, me)
    });
    if returns { vec![bounce(json_as(json!({ "target": { "of": "self" } })))] } else { vec![] }
}

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| flip(ctx, 0))),
        resume: IndexMap::from([(FLIPPED, hook(answered))]),
        end_of_turn: Some(hook(return_to_hand)),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::*;

    fn board(seed: &str, radiant: bool, infinite_luck: bool, hand: usize) -> Scenario {
        let mut cards = vec![card_spec(ID, radiant)];
        cards.extend(vec![json!(FILLER); hand]);
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": cards, "mana": 10, "library": filler(40) },
            "p2": { "hand": filler(1), "library": filler(40) },
        }));
        s.state_mut().players.p1.auto_end_turn = Some(false);
        if infinite_luck {
            s.state_mut().players.p1.mods.push(PlayerModifier {
                id: "go-big-luck".to_string(),
                expiry: ModifierExpiry::Never,
                kind: ModifierKind::InfiniteLuck,
            });        }
        s
    }

    /// `heads` heads in a row, then the prize taken; `TOP` pays itself.
    fn cashed(heads: i32, radiant: bool) -> Scenario {
        let mut s = board("go-big", radiant, true, 1);
        s.play(ID, json!({}));
        for at in 1..=heads.min(TOP - 1) {
            assert_eq!(s.prompt_modes(), [CASH_OUT, FLIP_AGAIN], "after {at} heads");
            s.answer(pick::mode(if at == heads { CASH_OUT } else { FLIP_AGAIN }));
        }
        s
    }

    fn new_cards(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1).into_iter().skip(1).collect()
    }

    fn lost_first(seed: &str, radiant: bool) -> bool {
        let mut s = board(seed, radiant, false, 1);
        s.play(ID, json!({}));
        s.state().pending.is_none()
    }

    #[test]
    fn r9663094_one_two_and_five_heads_pay_a_coin_and_narcors() {
        for radiant in [false, true] {
            let prize = |heads: i32| -> Vec<(String, bool)> {
                new_cards(&cashed(heads, radiant)).into_iter().map(|card| (card.def_id, card.radiant)).collect()
            };
            assert_eq!(prize(1), [(COIN.to_string(), false)]);
            assert_eq!(prize(2), [(NARCOR.to_string(), false)]);
            assert_eq!(prize(5), vec![(NARCOR.to_string(), true); 3]);
        }
    }

    #[test]
    fn r9663094_three_heads_draw_three() {
        let s = cashed(3, false);
        assert_eq!(new_cards(&s).len(), 3);
        assert_eq!(s.count(GameEventType::Drawn), 3);
    }

    #[test]
    fn r9663095_four_heads_cast_a_joggs_box_that_ends_no_turn() {
        for radiant in [false, true] {
            let s = cashed(4, radiant);
            let boxes = s.events().iter().filter(|event| {
                matches!(event, GameEvent::CardResolved { def_id, player: P1, .. } if def_id == JOGGS_BOX)
            });
            assert_eq!(boxes.count(), 1);
            if s.state().result.is_none() {
                assert_eq!(s.count(GameEventType::TurnEnded), 0, "the turn goes on");
            }
        }
    }

    #[test]
    fn r9663094_six_to_eight_heads_pay_a_terminus_card_and_exile_it() {
        let pool = {
            crate::register_all();
            crate::query::pool_ids(&crate::query::terminus_cards())
        };
        for radiant in [false, true] {
            for (heads, cost, prize_radiant) in [(6, None, false), (7, Some(0), false), (TOP, Some(0), true)] {
                let mut s = cashed(heads, radiant);
                let cards = new_cards(&s);
                assert_eq!(cards.len(), 1, "{heads}");
                assert!(pool.contains(&cards[0].def_id));
                assert_eq!(cards[0].cost_override, cost);
                assert_eq!(cards[0].radiant, prize_radiant);
                s.expect_in_zone(ID, "exile");
                s.end_turn();
                s.expect_in_zone(ID, "exile");
            }
        }
    }

    #[test]
    fn r9663094_the_jackpot_pays_unasked_behind_a_cue() {
        let s = cashed(TOP, false);
        assert!(s.state().pending.is_none());
        let cues = s.events().iter().filter(|event| {
            matches!(event, GameEvent::OptionTaken { option, .. } if option.starts_with("Jackpot"))
        });
        assert_eq!(cues.count(), 1);
        assert_eq!(cashed(TOP - 1, false).count(GameEventType::OptionTaken), 0);
    }

    #[test]
    fn it_returns_at_the_end_of_the_turn_below_six_heads() {
        let mut s = cashed(5, false);
        s.expect_in_zone(ID, "graveyard");
        s.end_turn();
        s.expect_in_zone(ID, "hand");
    }

    #[test]
    fn tails_pays_nothing_and_it_still_returns() {
        let seed = seed_where("go-big-tails", |seed| lost_first(seed, false));
        let mut s = board(&seed, false, false, 1);
        s.play(ID, json!({}));
        assert!(new_cards(&s).is_empty());
        s.expect_in_zone(ID, "graveyard");
        s.end_turn();
        s.expect_in_zone(ID, "hand");
    }

    #[test]
    fn tails_after_heads_lose_the_prize() {
        let play = |seed: &str| {
            let mut s = board(seed, false, false, 1);
            s.play(ID, json!({}));
            if s.state().pending.is_some() {
                s.answer(pick::mode(FLIP_AGAIN));
                return s.state().pending.is_none().then_some(s);
            }
            None
        };
        let seed = seed_where("go-big-lost", |seed| play(seed).is_some());
        assert!(new_cards(&play(&seed).expect("the seed found")).is_empty());
    }

    /// The Radiant face's Lucky 1 flips twice and keeps a heads.
    #[test]
    fn r1440_radiant_flips_with_lucky_1() {
        const SEEDS: usize = 200;
        let lost = |radiant: bool| (0..SEEDS).filter(|at| lost_first(&format!("go-big-{at}"), radiant)).count();
        let (base, radiant) = (lost(false), lost(true));
        assert!((SEEDS * 2 / 5..=SEEDS * 3 / 5).contains(&base), "{base} of {SEEDS}");
        assert!((SEEDS * 3 / 20..=SEEDS * 7 / 20).contains(&radiant), "{radiant} of {SEEDS}");
    }

    #[test]
    fn a_full_hand_burns_the_prize() {
        let mut s = board("go-big-full", false, true, HAND_CAP as usize);
        s.play(ID, json!({}));
        s.answer(pick::mode(CASH_OUT));
        assert_eq!(s.hand(P1).len(), HAND_CAP as usize);
        assert!(s.hand(P1).iter().all(|card| card.def_id != COIN));
    }
}
