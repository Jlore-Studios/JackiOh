//! M #54 Money Machine (SPEC §8.8 row 54, §2.4, §7; R80, R81, R311, R1440, R3551001, R1, R767000, R3548002,
//! R384, R1106, R1105).
//! - Cry: the printed card is the Choose one declared with the play (R81), so no prompt opens; a Machine that
//!   reaches the field without its Cry prints The Coin. `script_v0_5_13g` printed The Coin alone. A full hand burns
//!   a Coin put there (§2.4).
//! - End of turn (its controller's): one fresh shuffle of the printed card (§7) into the opponent's deck, Radiant on
//!   the Radiant face, then a coin flip for yours (R1440: the card's own Lucky and its controller's Luck flip more
//!   coins and keep heads): heads into your hand, tails shuffled into your deck. R80's cap turns a full library
//!   away; the shuffles are open, so each list names the card it was shown going in (R311).
//! - R8686001 (R2476000): the card its ends of turn print shows after "the printed card".

use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-054";

const THE_COIN: &str = "core-t-coin";

const WARHERO: &str = "stinkyscapeplus-t-warhero-token";

const COIN_MODE: &str = "coin";
const WARHERO_MODE: &str = "warhero";

/// What the Cry printed (`coin` or `warhero`), for the ends of turn.
const PRINTS_KEY: &str = "prints";

fn modes() -> Vec<ModeDecl> {
    vec![ModeDecl {
        kind: PromptKind::Mode,
        options: vec![COIN_MODE.to_string(), WARHERO_MODE.to_string()],
    }]
}

/// The declared mode, remembered for the ends of turn; with no Cry (a summon straight to the field) they print The
/// Coin (R3551001).
fn cry() -> Hook {
    hook(|ctx| {
        let Some(mode) = chosen_options(ctx).into_iter().next() else {
            return vec![];
        };
        vec![remember(json_as(json!({ "key": PRINTS_KEY, "value": mode })))]
    })
}

/// The opponent's copy first, then the coin flips (R1440, R3551001); `radiant` prints Radiant cards.
fn end_of_turn(radiant: bool) -> Hook {
    hook(move |ctx| {
        let prints_warhero =
            recalled(ctx, PRINTS_KEY).and_then(|mode| mode.as_str().map(str::to_string)).as_deref()
                == Some(WARHERO_MODE);
        let def = if prints_warhero { WARHERO } else { THE_COIN };
        // R1440: the controller's Luck flips extra times beside the card's own Lucky.
        let lucky = ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me))
            + luck_of(&*ctx.state, ctx.controller);
        let coin = flip_coin(ctx, lucky);
        let heads = coin.heads();
        let mut effects = vec![
            shuffle_into(json_as(json!({ "defId": def, "count": 1, "player": "enemy", "radiant": radiant }))),
            report_rolls(RollKind::Coin, ROLL_COIN_SIDES, vec![coin]),
        ];
        if heads {
            effects.push(add_to_hand(json_as(json!({ "defId": def, "radiant": radiant }))));
        } else {
            effects.push(shuffle_into(json_as(json!({ "defId": def, "count": 1, "radiant": radiant }))));
        }
        effects
    })
}

/// R8686001, R2476000: on the field, the card its ends of turn print, after "the printed card": the Warhero
/// Tokens if its Cry chose them, else The Coin (R3551001), Radiant on the Radiant face. The play's choice was
/// declared in public (R81) and each shuffle names it (R311).
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let warhero = ctx.self_.memory.get(PRINTS_KEY).and_then(Value::as_str) == Some(WARHERO_MODE);
        let def = if warhero { WARHERO } else { THE_COIN };
        vec![card_preview(ctx.state, "the printed card", Some((def, ctx.radiant)))]
    })
}

fn printer(radiant: bool) -> Script {
    Script {
        preview: Some(preview()),
        modes: modes(),
        cry: Some(cry()),
        end_of_turn: Some(end_of_turn(radiant)),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: printer(false),
        radiant: printer(true),
    }
}

/// The Coin-only Machine through v0.5.13g; `script_v0_5_11o` is the same with no Cry.
fn money_machine(radiant: bool, cry: bool) -> Script {
    Script {
        cry: cry.then(|| {
            hook(move |_ctx| vec![add_to_hand(json_as(json!({ "defId": THE_COIN, "radiant": radiant })))])
        }),
        end_of_turn: Some(hook(|_ctx| {
            vec![shuffle_into(json_as(json!({ "defId": THE_COIN, "count": 1, "player": "enemy" })))]
        })),
        activations: vec![ActivationDecl {
            id: "coin".to_string(),
            label: if radiant {
                "Shuffle a Radiant The Coin into your deck".to_string()
            } else {
                "Shuffle a The Coin into your deck".to_string()
            },
            uses: ActivationUses::Count(1),
            cost: None,
            targets: Vec::new(),
            modes: Vec::new(),
            can_activate: None,
            has: None,
            run: hook(move |_ctx| {
                vec![shuffle_into(json_as(json!({ "defId": THE_COIN, "count": 1, "radiant": radiant })))]
            }),
        }],
        ..Script::default()
    }
}

/// R767000: replays through v0.5.13g, the Machine printing The Coin alone.
pub fn script_v0_5_13g() -> CardScripts {
    CardScripts {
        base: money_machine(false, true),
        radiant: money_machine(true, true),
    }
}

/// R767000: replays through v0.5.11r, when it had no Cry.
pub fn script_v0_5_11o() -> CardScripts {
    CardScripts {
        base: money_machine(false, false),
        radiant: money_machine(true, false),
    }
}

/// v0.3.7b's card for its controller's deck: rolled over `MONEY_MACHINE_ODDS`, or The Coin when the full library
/// turns it away, rolled nothing (R1106).
fn yours(ctx: &mut EffectContext<'_>) -> String {
    if room_in(&*ctx.state, ctx.controller, OffFieldZone::Library) == 0 {
        return THE_COIN.to_string();
    }
    roll_weighted(&mut *ctx.rng, MONEY_MACHINE_ODDS, 0)
}

/// R767000: the Machine of v0.3.7b and before: two unseen shuffles at its controller's end of turn, The Coin into the
/// opponent's deck and the rolled card into its controller's (MD-D10, R1106), and an Activate either player pays
/// {price} for to Tribute it (MD-D9, R1105).
fn money_machine_v0_3_7b(radiant: bool) -> Script {
    Script {
        end_of_turn: Some(hook(move |ctx| {
            let rolled = yours(ctx);
            vec![
                shuffle_into(json_as(json!({
                    "defId": THE_COIN,
                    "count": 1,
                    "player": "enemy",
                    "unseen": true,
                }))),
                shuffle_into(json_as(json!({
                    "defId": rolled,
                    "count": 1,
                    "radiant": radiant,
                    "unseen": true,
                }))),
            ]
        })),
        activations: vec![ActivationDecl {
            id: "tribute".to_string(),
            label: "Tribute this".to_string(),
            uses: ActivationUses::Count(1),
            cost: Some(ActivationCost {
                mana_param: Some("price"),
                tribute_self: Some(true),
                either_player: Some(true),
                ..ActivationCost::default()
            }),
            targets: Vec::new(),
            modes: Vec::new(),
            can_activate: None,
            has: None,
            run: hook(|_ctx| vec![]),
        }],
        ..Script::default()
    }
}

/// R767000: the scripts of v0.3.7b and before.
pub fn script_v0_3_7b() -> CardScripts {
    CardScripts {
        base: money_machine_v0_3_7b(false),
        radiant: money_machine_v0_3_7b(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, THE_COIN, WARHERO, script, script_v0_5_11o, script_v0_5_13g};
    use jackioh_engine::subsystems::activate::{activation_views_for, why_cannot_activate_ability};
    use crate::testing::*;

    const FILLER: &str = "core-016";
    const JADE: &str = "meditative-039-2";
    const RED_JADE: &str = "meditative-039-4";

    /// p1 has the Machine in the backrow; both sides hold a card and a two-card library so no turn auto-ends.
    fn machine(seed: &str, radiant: bool) -> Scenario {
        crate::scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [FILLER],
                "backrow": [card_spec(ID, radiant)],
                "library": [FILLER, FILLER],
            },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
        }))
    }

    fn shuffled_in(s: &Scenario, player: PlayerId) -> Vec<CardInstance> {
        s.pile(player, "library")
            .into_iter()
            .filter(|card| card.def_id != FILLER)
            .collect()
    }

    fn coins_of(s: &Scenario, player: PlayerId) -> Vec<CardInstance> {
        s.pile(player, "library")
            .into_iter()
            .chain(s.hand(player))
            .filter(|card| card.def_id == THE_COIN)
            .collect()
    }

    fn listed_for(s: &Scenario, player: PlayerId) -> bool {
        let machine_id = s.card(ID).id.clone();
        legal_actions(s.state(), player)
            .into_iter()
            .any(|body| matches!(body, ActionBody::Activate { instance_id, .. } if instance_id == machine_id))
    }

    fn cards_of(s: &Scenario, player: PlayerId, def: &str) -> Vec<CardInstance> {
        s.pile(player, "library")
            .into_iter()
            .chain(s.hand(player))
            .filter(|card| card.def_id == def)
            .collect()
    }

    fn printed(seed: &str, radiant: bool, mode: &str) -> Scenario {
        let mut s = holding(seed, radiant, 2);
        s.play(ID, json!({ "modes": [mode] }));
        s.end_turn();
        s
    }

    fn holding(seed: &str, radiant: bool, others: usize) -> Scenario {
        let mut hand = vec![json!(card_spec(ID, radiant))];
        hand.extend((0..others).map(|_| json!(FILLER)));
        crate::scenario(json!({
            "seed": seed,
            "p1": { "hand": hand, "library": [FILLER, FILLER] },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
        }))
    }

    fn hand_coins(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| card.def_id == THE_COIN).collect()
    }

    #[test]
    fn r1106_the_odds_are_89_10_1_worst_to_best_and_add_to_100() {
        let table: Vec<(&str, i32)> = MONEY_MACHINE_ODDS
            .iter()
            .map(|entry| (entry.def_id, entry.percent))
            .collect();
        assert_eq!(table, vec![(THE_COIN, 89), (JADE, 10), (RED_JADE, 1)]);
    }

    #[test]
    fn declares_no_tuned_numbers() {
        crate::register_all();
        assert!(crate::card_def(ID).params.is_none());
    }

    #[test]
    fn r767000_a_game_on_v0_5_11o_adds_no_coin_when_it_is_played() {
        for radiant in [false, true] {
            crate::under_kept(ID, script_v0_5_11o(), || {
                let mut s = holding("money-machine-kept", radiant, 2);
                s.play(ID, json!({}));
                assert!(hand_coins(&s).is_empty(), "radiant {radiant}");
                s.expect_in_zone(ID, "field");
                s.end_turn();
                assert_eq!(coins_of(&s, P2).len(), 1);
            });
        }
    }

    mod current {
        use super::*;

        #[test]
        fn r3551001_each_mode_prints_its_card() {
            for (mode, def) in [("coin", THE_COIN), ("warhero", WARHERO)] {
                for radiant in [false, true] {
                    let s = printed(&format!("money-machine-{mode}-{radiant}"), radiant, mode);
                    let theirs = cards_of(&s, P2, def);
                    assert_eq!(theirs.len(), 1, "{mode} radiant {radiant}");
                    assert_eq!(theirs[0].radiant, radiant);
                    let mine = cards_of(&s, P1, def);
                    assert_eq!(mine.len(), 1, "{mode} radiant {radiant}");
                    assert_eq!(mine[0].radiant, radiant);
                    assert_eq!(s.view(P2).you.own_library.map(|list| list.unknown), Some(0));
                    assert_eq!(s.view(P1).you.own_library.map(|list| list.unknown), Some(0));
                }
            }
        }

        #[test]
        fn r3551001_heads_to_hand_tails_to_deck() {
            // Seeds found by outcome (R1440).
            let heads = seed_where("money-machine-heads", |seed| {
                printed(seed, false, "coin")
                    .hand(P1)
                    .iter()
                    .any(|card| card.def_id == THE_COIN)
            });
            let tails = seed_where("money-machine-tails", |seed| {
                let s = printed(seed, false, "coin");
                s.hand(P1).iter().all(|card| card.def_id != THE_COIN)
                    && s.pile(P1, "library").iter().any(|card| card.def_id == THE_COIN)
            });
            let heads = printed(&heads, false, "coin");
            assert_eq!(cards_of(&heads, P1, THE_COIN).len(), 1);
            assert!(heads.hand(P1).iter().any(|card| card.def_id == THE_COIN));
            assert!(heads.pile(P1, "library").iter().all(|card| card.def_id != THE_COIN));
            let tails = printed(&tails, false, "coin");
            assert!(tails.hand(P1).iter().all(|card| card.def_id != THE_COIN));
            assert_eq!(
                tails.pile(P1, "library").iter().filter(|card| card.def_id == THE_COIN).count(),
                1
            );
            assert!(heads.events().iter().any(|event| matches!(
                event,
                GameEvent::Rolled { kind: RollKind::Coin, .. }
            )));
        }

        #[test]
        fn r3551001_the_opponent_gets_one_in_deck() {
            let s = printed("money-machine-opponent", false, "coin");
            // p2's start of turn drew one of its three cards: look at what is left plus the hand.
            let theirs = coins_of(&s, P2);
            assert_eq!(theirs.len(), 1);
            assert!(!theirs[0].radiant);
            let list = s.view(P2).you.own_library.expect("p2 reads its own list");
            assert_eq!(list.unknown, 0);
            let in_hand = s.hand(P2).iter().any(|card| card.def_id == THE_COIN);
            assert!(in_hand || list.cards.iter().any(|entry| entry.def_id == THE_COIN));
        }

        #[test]
        fn not_at_the_opponent_s_end_of_turn() {
            let mut s = machine("money-machine-theirs", false);
            s.end_turn();
            let (mine, theirs) = (s.pile(P1, "library").len(), s.pile(P2, "library").len());
            s.end_turn();
            // p2's end of turn adds nothing; p1's start of turn drew one.
            assert_eq!(s.pile(P1, "library").len(), mine - 1);
            assert_eq!(s.pile(P2, "library").len(), theirs);
        }

        #[test]
        fn r80_a_full_opponent_library_turns_the_print_away() {
            crate::register_all();
            let full: Vec<Value> = (0..LIBRARY_CAP).map(|_| json!(FILLER)).collect();
            let mut s = crate::scenario(json!({
                "seed": "money-machine-full",
                "p1": { "hand": [FILLER], "backrow": [ID], "library": [FILLER, FILLER] },
                "p2": { "hand": [FILLER], "library": full },
            }));
            s.end_turn();
            assert!(s.events().iter().any(|event| matches!(
                event,
                GameEvent::LibraryOverflow { def_id, player, .. } if def_id == THE_COIN && *player == P2
            )));
            assert!(coins_of(&s, P2).is_empty());
        }

        #[test]
        fn r3551001_without_its_cry_it_prints_the_coin() {
            // Set straight into the backrow (no play), no Cry to remember: it prints The Coin.
            let mut s = machine("money-machine-no-cry", false);
            assert!(hand_coins(&s).is_empty());
            s.end_turn();
            assert_eq!(coins_of(&s, P2).len(), 1);
            assert_eq!(cards_of(&s, P1, THE_COIN).len(), 1);
            assert!(cards_of(&s, P1, WARHERO).is_empty());
        }

        #[test]
        fn r3551001_radiant_prints_radiant_into_both_decks_with_lucky_1() {
            crate::register_all();
            let def = crate::card_def(ID);
            let kinds: Vec<Value> = def.radiant.keywords.iter().map(crate::js).collect();
            assert!(kinds.iter().any(|keyword| keyword["kind"] == "Lucky" && keyword["n"] == 1));
            assert!(def.base.keywords.is_empty());
            let s = printed("money-machine-radiant", true, "warhero");
            let theirs = cards_of(&s, P2, WARHERO);
            assert_eq!(theirs.len(), 1);
            assert!(theirs[0].radiant);
            let mine = cards_of(&s, P1, WARHERO);
            assert_eq!(mine.len(), 1);
            assert!(mine[0].radiant);
        }

        #[test]
        fn r3551001_a_printed_warhero_starts_the_worth() {
            assert!(printed("money-machine-worth-warhero", false, "warhero").state().warhero_worth.is_some());
            assert_eq!(printed("money-machine-worth-coin", false, "coin").state().warhero_worth, None);
        }

        #[test]
        fn r3551001_has_no_activate() {
            crate::register_all();
            assert!(script().base.activations.is_empty());
            assert!(script().radiant.activations.is_empty());
            let s = machine("money-machine-no-activate", false);
            let machine_id = s.card(ID).id.clone();
            assert!(!legal_actions(s.state(), P1).iter().any(|body| matches!(
                body,
                ActionBody::Activate { instance_id, .. } if *instance_id == machine_id
            )));
        }

        #[test]
        fn r1_a_machine_that_is_not_played_adds_no_coin() {
            // Set straight into the backrow (no play), no Cry to run: nothing reaches the hand.
            let s = machine("money-machine-no-cry-hand", false);
            assert!(hand_coins(&s).is_empty());
        }
    }

    mod kept {
        use super::*;

        /// `body` on the kept script's Machine in the backrow; the whole body runs under it (steps run under the
        /// catalog in force as they run).
        fn kept_machine(seed: &str, radiant: bool, body: impl FnOnce(Scenario)) {
            crate::under_kept(ID, script_v0_5_13g(), || body(machine(seed, radiant)))
        }

        /// As above with the Machine in hand, played bare: the old script declares no modes.
        fn kept_holding(seed: &str, radiant: bool, others: usize, body: impl FnOnce(Scenario)) {
            crate::under_kept(ID, script_v0_5_13g(), || body(holding(seed, radiant, others)))
        }

        #[test]
        fn the_kept_v0_5_13g_script_plays_the_old_text() {
            crate::under_kept(ID, script_v0_5_13g(), || {
                let scripts = script_v0_5_13g();
                assert_eq!(scripts.base.activations.len(), 1);
                assert!(scripts.base.modes.is_empty());
                assert!(scripts.radiant.modes.is_empty());
                let mut s = holding("money-machine-kept-text", false, 2);
                s.play(ID, json!({}));
                assert_eq!(hand_coins(&s).len(), 1);
                assert!(coins_of(&s, P2).is_empty());
                s.end_turn();
                assert_eq!(coins_of(&s, P2).len(), 1);
            });
        }

        #[test]
        fn r767000_a_game_on_v0_5_11o_adds_no_coin_when_it_is_played() {
            for radiant in [false, true] {
                crate::under_kept(ID, script_v0_5_11o(), || {
                    let mut s = holding("money-machine-kept", radiant, 2);
                    s.play(ID, json!({}));
                    assert!(hand_coins(&s).is_empty(), "radiant {radiant}");
                    s.expect_in_zone(ID, "field");
                    s.end_turn();
                    assert_eq!(coins_of(&s, P2).len(), 1);
                });
            }
        }

        #[test]
        fn at_your_end_of_turn_one_coin_into_the_opponent_s_deck_and_none_into_yours() {
            kept_machine("money-machine", false, |mut s| {
                s.end_turn();
                let theirs = coins_of(&s, P2);
                assert_eq!(theirs.len(), 1);
                assert!(!theirs[0].radiant);
                assert!(shuffled_in(&s, P1).is_empty());
                let list = s.view(P2).you.own_library.expect("p2 reads its own list");
                assert_eq!(list.unknown, 0);
                let in_hand = s.hand(P2).iter().any(|card| card.def_id == THE_COIN);
                assert!(in_hand || list.cards.iter().any(|entry| entry.def_id == THE_COIN));
            });
        }

        #[test]
        fn r384_activate_shuffles_a_coin_into_your_deck_once_a_turn_and_the_machine_stays() {
            kept_machine("money-machine-activate", false, |mut s| {
                let mana = s.view(P1).you.mana.current;
                let machine_id = s.card(ID).id.clone();
                assert!(listed_for(&s, P1));
                s.activate(ID, json!({}));
                let mine = shuffled_in(&s, P1);
                assert_eq!(mine.len(), 1);
                assert_eq!(mine[0].def_id, THE_COIN);
                assert!(!mine[0].radiant);
                assert_eq!(s.view(P1).you.own_library.map(|list| list.unknown), Some(0));
                assert_eq!(s.view(P1).you.mana.current, mana);
                s.expect_in_zone(&machine_id, "field");
                // R384: "Activate" is once a turn.
                assert!(!listed_for(&s, P1));
                let refused =
                    why_cannot_activate_ability(s.state(), P1, &machine_id, None).err().map(|error| error.message);
                assert_eq!(refused.as_deref(), Some("that ability has already been used this turn"));
            });
        }

        #[test]
        fn r1105_r384_only_its_controller_activates_it_the_opponent_is_told_it_is_not_theirs() {
            kept_machine("money-machine-theirs-to-use", false, |mut s| {
                s.end_turn();
                assert_eq!(s.state().active, P2);
                let machine_id = s.card(ID).id.clone();
                let refused =
                    why_cannot_activate_ability(s.state(), P2, &machine_id, Some("coin")).err().map(|error| error.message);
                assert_eq!(refused.as_deref(), Some("that card is not yours"));
                assert!(!listed_for(&s, P2));
                assert!(activation_views_for(s.state(), P2, s.card(ID)).unwrap_or_default().is_empty());
            });
        }

        #[test]
        fn r1_cry_adds_a_the_coin_to_your_hand_as_it_is_played() {
            kept_holding("money-machine-cry", false, 2, |mut s| {
                s.play(ID, json!({}));
                let coins = hand_coins(&s);
                assert_eq!(coins.len(), 1);
                assert!(!coins[0].radiant);
                s.expect_in_zone(ID, "field");
                assert_eq!(s.hand(P1).len(), 3);
                assert!(coins_of(&s, P1).len() == 1 && shuffled_in(&s, P1).is_empty());
                assert!(coins_of(&s, P2).is_empty());
            });
        }

        #[test]
        fn r1_a_full_hand_burns_the_cry_s_coin() {
            // Ten cards beside the Machine: the hand is full once it is played, so the Coin burns (§2.4).
            kept_holding("money-machine-cry-full", false, HAND_CAP as usize, |mut s| {
                s.play(ID, json!({}));
                assert!(hand_coins(&s).is_empty());
                assert_eq!(s.hand(P1).len() as i32, HAND_CAP);
                assert!(s
                    .events()
                    .iter()
                    .any(|event| matches!(event, GameEvent::Burned { def_id, .. } if def_id == THE_COIN)));
                s.expect_in_zone(ID, "field");
            });
        }

        #[test]
        fn r1_cry_adds_a_radiant_the_coin_to_your_hand() {
            kept_holding("money-machine-cry-radiant", true, 2, |mut s| {
                s.play(ID, json!({}));
                let coins = hand_coins(&s);
                assert_eq!(coins.len(), 1);
                assert!(coins[0].radiant);
            });
        }

        #[test]
        fn the_opponent_still_gets_a_base_coin_and_its_activate_shuffles_a_radiant_one_into_yours() {
            kept_machine("money-machine-radiant", true, |mut s| {
                s.activate(ID, json!({}));
                let mine = shuffled_in(&s, P1);
                assert_eq!(mine.len(), 1);
                assert_eq!(mine[0].def_id, THE_COIN);
                assert!(mine[0].radiant);
                assert_eq!(s.view(P1).you.own_library.map(|list| list.unknown), Some(0));
                s.end_turn();
                let theirs = coins_of(&s, P2);
                assert_eq!(theirs.len(), 1);
                assert!(!theirs[0].radiant);
                assert_eq!(shuffled_in(&s, P1).len(), 1);
            });
        }
    }

    /// R8686001 (R2476000): what the card remembers, shown in its text.
    mod r8686001_shows_what_it_remembers {
        use super::*;
        fn board(def: Value) -> Scenario {
            scenario(json!({
                "seed": "remembered",
                "p1": { "backrow": [def], "hand": [FILLER, FILLER], "library": crate::filler(4), "mana": 10 },
                "p2": idle(),
            }))
        }

        fn named(s: &Scenario, def_id: &str, radiant: bool) -> Option<String> {
            let name = jackioh_engine::catalog::def_of(Some(s.state()), def_id).name.clone();
            Some(if radiant { format!("Radiant {name}") } else { name })
        }

        #[test]
        fn r8686001_it_shows_the_card_its_ends_print_the_coin_with_no_cry() {
            for radiant in [false, true] {
                let mut s = board(json!({ "def": super::super::ID, "faceUp": true, "radiant": radiant }));
                let id = s.card(super::super::ID).id.clone();
                let coin = named(&s, super::super::THE_COIN, radiant);
                assert_eq!(crate::preview_seen(&s, P1, &id), vec![("the printed card".to_string(), 1, coin)]);
                crate::remembering(&mut s, &id, super::super::PRINTS_KEY, json!(super::super::WARHERO_MODE));
                let warhero = named(&s, super::super::WARHERO, radiant);
                assert_eq!(crate::preview_seen(&s, P2, &id), vec![("the printed card".to_string(), 1, warhero)]);
            }
        }
    }
}
