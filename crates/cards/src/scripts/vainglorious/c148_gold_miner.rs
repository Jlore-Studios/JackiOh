//! SPEC §8.16 VG #148 Gold Miner (R8853000, R5865100, R7775003, R1840005, R78, R2476000, R8686001).
//! At the end of its controller's turn it remembers `mine` more Credits (R7775003), kept on it while it
//! stays (R78); its Death gains `credits` and what it mined. From player-turn 11 (`GameState.turn` past
//! `PAST_TURN`) it transforms into VG #149 The Kraken, its face kept, as that turn starts or as it lands.
//! Issue #8566 moved the threshold to 15, from 10; `script_before_balance_vg_ii` keeps 10 for replays (R767000).

use jackioh_engine::effects::{GainMarketCreditsArgs, gain_market_credits, remember};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-148";
const KRAKEN: &str = "vainglorious-149";

/// "Past turn 15": the game's turn count it transforms after.
pub(crate) const PAST_TURN: i32 = 15;
/// Through issue #8566 it transformed past turn 10.
const PAST_TURN_BEFORE_BALANCE_VG_II: i32 = 10;
const MINED: &str = "minedCredits";

fn mined(ctx: &EffectContext<'_>) -> i32 {
    recalled(ctx, MINED)
        .and_then(|value| value.as_i64())
        .and_then(|value| i32::try_from(value).ok())
        .unwrap_or(0)
}

fn becomes_the_kraken(past_turn: i32) -> TriggerDef {
    TriggerDef::new(
        "gold-miner-kraken",
        &[GameEventType::TurnStarted, GameEventType::Summoned],
        |ctx, _event| {
            let Some(me) = ctx.live_self().filter(|me| matches!(me.zone, Zone::Field { .. })).cloned() else {
                return vec![];
            };
            vec![transform(json_as(json!({ "instanceId": me.id, "defId": KRAKEN, "radiant": me.radiant })))]
        },
    )
    .with_when(move |ctx, _event| ctx.state.turn > param_or(ctx, "turn", past_turn))
}

/// R8686001: the Credits its Death gives now.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let mined = ctx.self_.memory.get(MINED).and_then(Value::as_i64).unwrap_or(0) as i32;
        let credits = param(&ctx, "credits");
        vec![count_preview(&format!("Death: Gain {credits} Credits"), credits + mined)]
    })
}

pub fn script() -> CardScripts {
    gold_miner(PAST_TURN)
}

/// R767000: the threshold through #8566, past turn 10; `KEPT_SCRIPTS`.
pub fn script_before_balance_vg_ii() -> CardScripts {
    gold_miner(PAST_TURN_BEFORE_BALANCE_VG_II)
}

fn gold_miner(past_turn: i32) -> CardScripts {
    let base = Script {
        end_of_turn: Some(hook(|ctx| {
            let total = mined(ctx) + param(ctx, "mine");
            vec![remember(json_as(json!({ "key": MINED, "value": total })))]
        })),
        death: Some(hook(|ctx| {
            vec![gain_market_credits(GainMarketCreditsArgs {
                amount: param(ctx, "credits") + mined(ctx),
                player: None,
            })]
        })),
        triggers: vec![becomes_the_kraken(past_turn)],
        preview: Some(preview()),
        ..Script::default()
    };
    // The Radiant face's Kraken is Radiant: the transform keeps its face.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::{ID, KRAKEN, PAST_TURN};
    use crate::testing::*;

    fn miner_board(radiant: bool, turn: i32) -> Scenario {
        scenario(json!({
            "seed": "gold-miner",
            "turn": turn,
            "p1": { "hand": [card_spec(ID, radiant), HIT_JOB, FILLER], "library": crate::filler(6), "mana": 10 },
            "p2": { "hand": [FILLER, HIT_JOB], "library": crate::filler(6), "mana": 10 },
        }))
    }

    fn credits_on_death_after(turns_ended: usize) -> i32 {
        credits_on_death_of(false, turns_ended)
    }

    /// The Credits its Death gains, on the `radiant` face, after `turns_ended` of each player's turns.
    fn credits_on_death_of(radiant: bool, turns_ended: usize) -> i32 {
        let mut s = miner_board(radiant, 1);
        s.play(ID, json!({}));
        let miner = s.card(ID).id.clone();
        for _ in 0..turns_ended {
            // The opponent's turn may end itself, with nothing to play (§2.5).
            next_turn_of(&mut s, P1);
        }
        assert_eq!(s.state().active, P1);
        s.state_mut().players[P1].mana.current = 10;
        s.play(HIT_JOB, pick::targets(pick::id(&miner)));
        s.expect_in_zone(miner.as_str(), "graveyard");
        market_credits_of(s.state(), P1)
    }

    #[test]
    fn its_death_gains_20_credits() {
        assert_eq!(credits_on_death_after(0), 20);
    }

    #[test]
    fn r7775003_each_end_of_your_turn_mines_20_more() {
        assert_eq!(credits_on_death_after(1), 40);
        assert_eq!(credits_on_death_after(3), 80);
    }

    #[test]
    fn its_radiant_death_gains_40_credits() {
        assert_eq!(credits_on_death_of(true, 0), 40);
    }

    #[test]
    fn r7775003_radiant_each_end_of_your_turn_mines_40_more() {
        assert_eq!(credits_on_death_of(true, 1), 80);
        assert_eq!(credits_on_death_of(true, 3), 160);
    }

    fn becomes_the_kraken_past_turn_15(radiant: bool) {
        let mut s = miner_board(radiant, PAST_TURN - 1);
        s.play(ID, json!({}));
        let miner = s.card(ID).id.clone();
        s.end_turn();
        assert!(s.state().turn <= PAST_TURN && s.card(miner.as_str()).def_id == ID, "still a Gold Miner on turn 15");
        s.end_turn();
        assert!(s.state().turn > PAST_TURN);
        let kraken = s.card(KRAKEN);
        assert_eq!(kraken.radiant, radiant);
        assert!(matches!(kraken.zone, Zone::Field { .. }));
    }

    #[test]
    fn r7775003_base_becomes_the_kraken_as_turn_11_starts() {
        becomes_the_kraken_past_turn_15(false);
    }

    #[test]
    fn r7775003_radiant_becomes_a_radiant_kraken_as_turn_11_starts() {
        becomes_the_kraken_past_turn_15(true);
    }

    #[test]
    fn r7775003_played_past_turn_10_it_becomes_the_kraken_as_it_lands() {
        let mut s = miner_board(false, PAST_TURN + 1);
        s.play(ID, json!({}));
        assert!(matches!(s.card(KRAKEN).zone, Zone::Field { .. }));
        assert!(s.state().players[P1].graveyard.is_empty(), "no Death ran");
        assert_eq!(market_credits_of(s.state(), P1), 0);
    }

    mod r8686001_shows_what_it_remembers {
        use super::*;
        #[test]
        fn r8686001_it_shows_the_credits_its_death_gives_now() {
            let mut s = miner_board(false, 1);
            s.play(ID, json!({}));
            let id = s.card(ID).id.clone();
            let shown = |credits: i32| vec![("Death: Gain 20 Credits".to_string(), credits, None)];
            assert_eq!(crate::preview_seen(&s, P1, &id), shown(20));
            s.end_turn();
            assert_eq!(crate::preview_seen(&s, P2, &id), shown(40));
        }
    }
}
