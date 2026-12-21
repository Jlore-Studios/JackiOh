//! C #65 Ace in the Hole (SPEC §8.6 row 65; §2.2, §6.3 Recruit; R33, R62, R78, R99, R386, R1438, R1440, R2652000, R2652001, R4238000, R686, R177, R987, R767000, R7370003).
//! One seeded coin in the `endOfTurn` hook, at its controller's end of turn only (R62, before the trap window). The hook flips once, remembers a heads on the instance under the turn's number, and on the Radiant's tails recruits there and then (no `trapFired`, the trap stays face-down). The window's check (R99) only reads that memory, so no predicate draws from the rng; a memory from another turn or stay (R78) arms nothing.
//! Heads is better on both faces (R1440): the trap's own Lucky (`lucky_on`, R1438) flips that many more coins, heads kept.
//! Coins are reported as they land (`report_rolls`, R2652001). The base face flips face-down, so the opponent sees the flip only on heads, when the trap fires in the same action; Radiant is Revealed first, so both see every flip (R2652000).
//! Since issue #8566 (R8566005) it is a Field Trap on both faces, so a fired one stays to fire again; every card it
//! recruits is Buffed once (§6.3, `upgrade`) as it lands, and the base face, once it has recruited on heads,
//! Tributes itself (a Sacrifice, §6.3), so it fires once as a Trap did; the Radiant face stays. `script_before_balance_vg_ii`
//! keeps the Trap's script (R767000).

use jackioh_engine::effects::{SacrificeArgs, TargetSpec, TuneArgs, recruit, remember, reveal, sacrifice, upgrade};
use jackioh_engine::prelude::*;

pub const ID: &str = "classic-065";

const HEADS: &str = "headsOnTurn";

/// R8566005: what a recruit does since #8566: Buff each card it brought once.
fn buff_recruited() -> Effect {
    for_each_card(ForEachCardArgs {
        cards: Arc::new(|ctx: &mut EffectContext<'_>| summoned_so_far(ctx)),
        each: Arc::new(|instance_id: &str| {
            upgrade(TuneArgs {
                instance_id: Some(instance_id.to_string()),
                ..TuneArgs::default()
            })
        }),
    })
}

/// `count` recruits, each Buffed once when `buffs` (R8566005).
fn recruits(count: i32, buffs: bool) -> Vec<Effect> {
    let mut effects = vec![recruit(json_as(json!({ "count": count })))];
    if buffs {
        effects.push(buff_recruited());
    }
    effects
}

/// The heads recruit; with `tributes` the card then Tributes itself (R8566005's base face).
fn fire(buffs: bool, tributes: bool) -> TriggerDef {
    TriggerDef::new("ace-in-the-hole", &[GameEventType::TurnEnded], move |ctx, _event| {
        let mut effects = recruits(param(&*ctx, "recruits"), buffs);
        if tributes {
            effects.push(sacrifice(SacrificeArgs {
                target: TargetSpec::SelfCard,
                allow_enemy: None,
            }));
        }
        effects
    })
    .with_when(|ctx, event| {
        matches!(event, GameEvent::TurnEnded { player, .. } if *player == ctx.controller)
            && recalled(ctx, HEADS).and_then(|value| value.as_i64()) == Some(i64::from(ctx.state.turn))
    })
}

fn flip(on_tails: bool, buffs: bool) -> Hook {
    hook(move |ctx| {
        // R987: the controller's Luck flips extra times beside the card's own Lucky.
        let lucky = ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me)) + luck_of(&*ctx.state, ctx.controller);
        let coin = flip_coin(ctx, lucky);
        let heads = coin.heads();
        // R2652000, R2652001: the coin is shown first; to the opponent only if the trap fires on it.
        let mut effects = vec![report_rolls(RollKind::Coin, ROLL_COIN_SIDES, vec![coin])];
        if heads {
            effects.push(remember(json_as(
                json!({ "key": HEADS, "value": ctx.state.turn }),
            )));
        } else if on_tails {
            effects.extend(recruits(1, buffs));
        }
        effects
    })
}

/// `balance_vg_ii`: since #8566 (R8566005), recruits Buffed and the base face Tributing itself.
fn ace(balance_vg_ii: bool) -> CardScripts {
    let base = Script {
        end_of_turn: Some(flip(false, balance_vg_ii)),
        triggers: vec![fire(balance_vg_ii, balance_vg_ii)],
        ..Script::default()
    };

    // Radiant is Revealed regardless of the coin (R686): shown to both first, then flipped.
    let radiant = Script {
        end_of_turn: Some(hook(move |ctx| {
            let tails = flip(true, balance_vg_ii)(ctx);
            let mut effects = vec![reveal(json_as(json!({})))];
            effects.extend(tails);
            effects
        })),
        triggers: vec![fire(balance_vg_ii, false)],
        ..Script::default()
    };

    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    ace(true)
}

/// R767000: through issue #8566, the Trap's: recruits unbuffed, and nothing Tributed.
pub fn script_before_balance_vg_ii() -> CardScripts {
    ace(false)
}

// R33, R62, R386: the coin is the match rng's next draw as its controller's turn ends, so each case picks a seed whose next coin is the face it needs (`with_coin`).
#[cfg(test)]
mod tests {
    use crate::testing::*;

    const ACE: &str = "classic-065";
    const VANILLA: &str = "core-008";
    const GARY: &str = "core-004";

    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Coin {
        Heads,
        Tails,
    }

    impl Coin {
        fn as_str(self) -> &'static str {
            match self {
                Coin::Heads => "heads",
                Coin::Tails => "tails",
            }
        }
    }

    fn next_coin(state: &GameState) -> Coin {
        if Rng::new(&state.seed, state.rng_cursor).coin() {
            Coin::Heads
        } else {
            Coin::Tails
        }
    }

    fn with_coin(coin: Coin, opts: Value) -> Scenario {
        for attempt in 0..64 {
            let mut ace = json!({ "def": ACE, "faceUp": false });
            if opts["radiant"] == true {
                ace["radiant"] = json!(true);
            }
            let mut p1 = json!({
                "hand": [FILLER],
                "backrow": [ace],
                "library": [LUNAR, VANILLA, GARY, VANILLA],
            });
            if let Some(overrides) = opts["p1"].as_object() {
                for (key, value) in overrides {
                    p1[key] = value.clone();
                }
            }
            let mut setup = json!({
                "seed": format!("ace-in-the-hole-{}-{attempt}", coin.as_str()),
                "p1": p1,
                "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
            });
            if !opts["active"].is_null() {
                setup["active"] = opts["active"].clone();
            }
            let s = scenario(setup);
            if next_coin(s.state()) == coin {
                return s;
            }
        }
        panic!("no seed gave {}", coin.as_str());
    }

    fn rolled(events: &[GameEvent]) -> Vec<GameEvent> {
        events
            .iter()
            .filter(|event| event.event_type() == GameEventType::Rolled)
            .cloned()
            .collect()
    }

    fn from_the_flip(events: &[GameEvent]) -> Vec<GameEventType> {
        events
            .iter()
            .map(GameEvent::event_type)
            .skip_while(|kind| *kind != GameEventType::Rolled)
            .collect()
    }

    fn units(s: &Scenario) -> Vec<Option<String>> {
        (1..=5)
            .map(|lane| s.unit(P1, lane).map(|unit| unit.def_id.clone()))
            .collect()
    }

    fn lanes(ids: [Option<&str>; 5]) -> Vec<Option<String>> {
        ids.iter().map(|id| id.map(str::to_string)).collect()
    }

    mod c_65_ace_in_the_hole {
        use super::*;

        mod base {
            use super::*;

            #[test]
            fn r33_it_is_set_face_down_and_never_named_in_the_opponents_view() {
                let mut s = scenario(json!({ "p1": { "hand": [ACE, FILLER] }, "p2": { "hand": [FILLER] } }));
                s.play(ACE, json!({}));
                assert_ne!(s.card(ACE).face_up, Some(true));
                assert_eq!(js(&s.view(P2))["opponent"]["backrow"][0]["faceDown"], true);
                assert!(!js(&s.view(P2)).to_string().contains(ACE));
            }

            #[test]
            fn r62_heads_at_the_end_of_your_turn_it_fires_face_up_to_the_graveyard_and_recruits_the_first_permanent_from_the_top_of_your_deck()
             {
                crate::register_all();
                let mut s = with_coin(Coin::Heads, json!({}));
                let ace = s.card(ACE).clone();
                let cursor = s.state().rng_cursor;
                s.end_turn();
                assert!(s.state().rng_cursor > cursor);
                s.expect_events(json!(["turnEnded", "trapFired", "summoned"]));
                assert_eq!(units(&s), lanes([Some(VANILLA), None, None, None, None]));
                s.expect_in_zone(&ace, "graveyard");
                assert_eq!(
                    def_ids(&s.pile(P1, "library")),
                    vec![LUNAR, GARY, VANILLA],
                );
            }

            /// R8566005: the base face recruits 1, Buffs it, then Tributes itself to the graveyard.
            #[test]
            fn r8566005_base_heads_buffs_the_recruit_and_tributes_itself() {
                crate::register_all();
                let mut s = with_coin(Coin::Heads, json!({}));
                let ace = s.card(ACE).clone();
                s.end_turn();
                assert_eq!(s.count(GameEventType::TrapFired), 1);
                assert_eq!(units(&s), lanes([Some(VANILLA), None, None, None, None]));
                assert_eq!(s.count(GameEventType::Upgraded), 1);
                s.expect_in_zone(&ace, "graveyard");
            }

            /// R8566005: both faces are Field Traps.
            #[test]
            fn r8566005_it_is_a_field_trap() {
                crate::register_all();
                let def = jackioh_engine::catalog::def_of(None, ACE);
                assert_eq!(def.type_, CardType::FieldTrap);
            }

            /// R1438, R1440: set from the hand with Lucky 1 given, it flips twice and keeps heads.
            #[test]
            fn r1438_r1440_given_lucky_1_tails_then_heads_fires_it() {
                crate::register_all();
                for attempt in 0..256 {
                    let mut s = scenario(json!({
                        "seed": format!("ace-in-the-hole-lucky-{attempt}"),
                        "p1": { "hand": [ACE, FILLER], "library": [LUNAR, VANILLA, GARY, VANILLA] },
                        "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
                    }));
                    crate::give_lucky(&mut s, ACE, 1);
                    s.play(ACE, json!({}));
                    let mut coins = Rng::new(&s.state().seed, s.state().rng_cursor);
                    if coins.coin() || !coins.coin() {
                        continue;
                    }
                    let ace = s.card(ACE).clone();
                    assert_eq!(lucky_on(s.state(), &ace), 1);
                    let cursor = s.state().rng_cursor;
                    s.end_turn();
                    assert!(s.state().rng_cursor >= cursor + 2);
                    assert_eq!(s.count(GameEventType::TrapFired), 1);
                    assert_eq!(units(&s), lanes([Some(VANILLA), None, None, None, None]));
                    s.expect_in_zone(&ace, "graveyard");
                    return;
                }
                panic!("no seed flipped tails then heads");
            }

            /// R1440: given Lucky 1 it fires wherever it fires with none, and at more seeds.
            #[test]
            fn r1440_given_lucky_1_it_fires_more_often_over_100_seeds() {
                crate::register_all();
                let fires = |seed: usize, lucky: bool| -> bool {
                    let mut s = scenario(json!({
                        "seed": format!("ace-in-the-hole-seeds-{seed}"),
                        "p1": {
                            "hand": [FILLER],
                            "backrow": [{ "def": ACE, "faceUp": false }],
                            "library": [LUNAR, VANILLA, GARY, VANILLA],
                        },
                        "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
                    }));
                    if lucky {
                        crate::give_lucky(&mut s, ACE, 1);
                    }
                    s.end_turn();
                    s.count(GameEventType::TrapFired) == 1
                };
                let plain: Vec<usize> = (0..100).filter(|seed| fires(*seed, false)).collect();
                let lucky: Vec<usize> = (0..100).filter(|seed| fires(*seed, true)).collect();
                for seed in &plain {
                    assert!(lucky.contains(seed));
                }
                assert!(lucky.len() > plain.len());
            }

            /// R987, R767000: a game played through v0.5.11r folds Feng Shui under its kept script, "You have
            /// Luck 1": beside it the Ace's coin at its controller's end of turn flips once more and keeps heads
            /// (R1440), so a tails and a heads fire it.
            #[test]
            fn r987_r767000_a_game_on_v0_5_11r_with_feng_shui_flips_its_coin_once_more() {
                crate::register_all();
                const FENG_SHUI: &str = "meditative-040"; // Feng Shui
                let shipped = crate::shipped_catalog("v0.5.11r").expect("v0.5.11r is carried");
                jackioh_engine::with_shipped(Some(shipped), || {
                    let board = |attempt: usize, feng_shui: bool| {
                        let mut backrow = vec![json!({ "def": ACE, "faceUp": false })];
                        if feng_shui {
                            backrow.push(json!(FENG_SHUI));
                        }
                        scenario(json!({
                            "seed": format!("ace-in-the-hole-feng-shui-{attempt}"),
                            "p1": { "hand": [FILLER], "backrow": backrow, "library": [LUNAR, VANILLA, GARY, VANILLA] },
                            "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
                        }))
                    };
                    // A seed whose next two coins differ, so keeping heads and keeping tails part.
                    let attempt = (0..64)
                        .find(|attempt| {
                            let state = board(*attempt, true).state().clone();
                            let mut coins = Rng::new(&state.seed, state.rng_cursor);
                            coins.coin() != coins.coin()
                        })
                        .expect("a seed whose two coins differ");
                    let roll = |feng_shui: bool| {
                        let mut s = board(attempt, feng_shui);
                        s.end_turn();
                        let raw = rolled(s.events());
                        assert_eq!(raw.len(), 1);
                        let GameEvent::Rolled { rolls, .. } = &raw[0] else {
                            panic!("a rolled event");
                        };
                        (rolls[0].faces.len(), rolls[0].heads(), s.count(GameEventType::TrapFired))
                    };
                    assert_eq!(roll(true), (2, true, 1));
                    assert_eq!(roll(false).0, 1);
                });
            }

            #[test]
            fn tails_nothing_happens_and_it_stays_set_face_down_never_named_to_the_opponent() {
                crate::register_all();
                let mut s = with_coin(Coin::Tails, json!({}));
                let ace = s.card(ACE).clone();
                s.end_turn();
                assert_eq!(s.count(GameEventType::TrapFired), 0);
                assert!(!s.events().iter().map(js).any(|event| event["type"] == "summoned"));
                s.expect_in_zone(&ace, "field");
                assert_ne!(s.card(&ace).face_up, Some(true));
                assert!(!js(&s.view(P2)).to_string().contains(ACE));
            }

            #[test]
            fn r177_tails_leaves_the_opponent_nothing_to_read_their_events_and_the_shared_counter_match_a_face_down_sheepishs()
             {
                crate::register_all();
                let mut s = with_coin(Coin::Tails, json!({}));
                let mut plain = scenario(json!({
                    "seed": s.state().seed.clone(),
                    "p1": {
                        "hand": [FILLER],
                        "backrow": [{ "def": SHEEPISH, "faceUp": false }],
                        "library": [LUNAR, VANILLA, GARY, VANILLA],
                    },
                    "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
                }));
                s.end_turn();
                plain.end_turn();
                assert_eq!(s.state().next_seq, plain.state().next_seq);
                assert_eq!(s.view(P2).events, plain.view(P2).events);
            }

            /// R2652000: a face-down tails is one coin reported to its controller alone.
            #[test]
            fn r2652000_base_tails_the_flip_reaches_its_controller_alone() {
                crate::register_all();
                let mut s = with_coin(Coin::Tails, json!({}));
                let ace = s.card(ACE).clone();
                s.end_turn();
                let raw = rolled(s.events());
                assert_eq!(raw.len(), 1);
                let GameEvent::Rolled {
                    player,
                    instance_id,
                    kind,
                    rolls,
                    face_down,
                    ..
                } = &raw[0]
                else {
                    panic!("a rolled event");
                };
                assert_eq!((*player, instance_id.as_str(), *kind), (P1, ace.id.as_str(), RollKind::Coin));
                assert_eq!(rolls, &vec![RollResult { faces: vec![ROLL_TAILS], kept: 0 }]);
                assert_eq!(*face_down, Some(true));

                let mine = rolled(&s.view(P1).events);
                assert_eq!(mine.len(), 1);
                // `faceDown` is the engine's: no view forwards it.
                assert!(matches!(&mine[0], GameEvent::Rolled { face_down: None, def_id, .. } if def_id == ACE));
                assert!(rolled(&s.view(P2).events).is_empty());
                assert!(!js(&s.view(P2)).to_string().contains(ACE));
            }

            /// R2652000, R645: a host that slices a view by the step's event count (the server's bot
            /// personas) is told the opponent's view holds two events fewer (the flip and the marker of
            /// the hook that flipped it, R2783000), so it reads exactly the events the view carries.
            #[test]
            fn r2652000_a_host_slicing_a_view_by_the_step_reads_the_step_alone() {
                crate::register_all();
                let mut s = with_coin(Coin::Tails, json!({}));
                s.end_turn();
                let fresh = s.last_events().len();
                assert_eq!(jackioh_engine::viewed_of_newest(s.state(), P1, fresh), fresh);
                assert_eq!(jackioh_engine::viewed_of_newest(s.state(), P2, fresh), fresh - 2);
                let theirs = s.view(P2).events;
                let step: Vec<GameEvent> = s
                    .last_events()
                    .iter()
                    .filter(|event| {
                        !matches!(event.event_type(), GameEventType::Rolled | GameEventType::HookResolving)
                    })
                    .cloned()
                    .collect();
                let seen = &theirs[theirs.len() - jackioh_engine::viewed_of_newest(s.state(), P2, fresh)..];
                assert_eq!(
                    seen.iter().map(GameEvent::event_type).collect::<Vec<_>>(),
                    step.iter().map(GameEvent::event_type).collect::<Vec<_>>()
                );
                let total: usize = s.state().applied.iter().map(|entry| entry.events.len()).sum();
                assert_eq!(jackioh_engine::viewed_of_newest(s.state(), P1, total + 5), total);
            }

            /// R2652000, R168: deep in a game the opponent's window is still full after a face-down tails
            /// or Sheepish: the flip is out before the window is taken, or it would tell a card rolled.
            #[test]
            fn r2652000_a_withheld_flip_leaves_the_opponent_a_full_window_as_a_face_down_sheepishs() {
                crate::register_all();
                let mut s = with_coin(Coin::Tails, json!({}));
                let mut plain = scenario(json!({
                    "seed": s.state().seed.clone(),
                    "p1": {
                        "hand": [FILLER],
                        "backrow": [{ "def": SHEEPISH, "faceUp": false }],
                        "library": [LUNAR, VANILLA, GARY, VANILLA],
                    },
                    "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
                }));
                let earlier: Vec<AppliedAction> = (0..VIEW_EVENT_LIMIT)
                    .map(|i| AppliedAction {
                        nonce: format!("earlier-{i}"),
                        events: vec![json_as(json!({ "type": "manaChanged", "player": "p2", "current": i, "max": 4 }))],
                    })
                    .collect();
                for game in [&mut s, &mut plain] {
                    game.state_mut().applied.splice(0..0, earlier.clone());
                    game.end_turn();
                }
                assert_eq!(rolled(s.last_events()).len(), 1);
                let theirs = s.view(P2).events;
                assert_eq!(theirs.len(), VIEW_EVENT_LIMIT);
                assert_eq!(theirs, plain.view(P2).events);
            }

            /// R2652000: on heads the trap fires in the same action, so the opponent sees the flip too.
            #[test]
            fn r2652000_base_heads_the_opponent_sees_the_flip_with_the_trap_it_fired() {
                crate::register_all();
                let mut s = with_coin(Coin::Heads, json!({}));
                s.end_turn();
                for viewer in [P1, P2] {
                    let view = s.view(viewer);
                    let seen = rolled(&view.events);
                    assert_eq!(seen.len(), 1, "{viewer} sees the flip");
                    assert!(matches!(
                        &seen[0],
                        GameEvent::Rolled { def_id, rolls, face_down: None, .. }
                            if def_id == ACE && rolls[0].heads()
                    ));
                    let order = from_the_flip(&view.events);
                    assert_eq!(order[0], GameEventType::Rolled);
                    assert!(order.contains(&GameEventType::TrapFired));
                }
            }

            #[test]
            fn a_trap_left_set_flips_again_at_your_next_end_of_turn_one_coin_each_time() {
                crate::register_all();
                let mut s = with_coin(Coin::Tails, json!({}));
                s.end_turn(); // p1's end: tails.
                s.end_turn(); // p2's end: no coin.
                let second = next_coin(s.state());
                s.end_turn(); // p1's end again: a fresh coin.
                assert_eq!(s.count(GameEventType::TrapFired), if second == Coin::Heads { 1 } else { 0 });
                s.expect_in_zone(
                    ACE,
                    if second == Coin::Heads {
                        "graveyard"
                    } else {
                        "field"
                    },
                );
            }

            #[test]
            fn the_opponents_turns_flip_nothing_their_end_of_turn_draws_no_coin_and_leaves_it_set() {
                crate::register_all();
                let mut s = with_coin(Coin::Heads, json!({ "active": "p2" }));
                let cursor = s.state().rng_cursor;
                s.end_turn();
                assert_eq!(s.state().rng_cursor, cursor);
                assert_eq!(s.count(GameEventType::TrapFired), 0);
                s.expect_in_zone(ACE, "field");
            }

            #[test]
            fn heads_with_no_permanent_in_the_deck_it_fires_and_recruits_nothing() {
                crate::register_all();
                let mut s = with_coin(Coin::Heads, json!({ "p1": { "library": [LUNAR, FILLER] } }));
                s.end_turn();
                assert_eq!(s.count(GameEventType::TrapFired), 1);
                assert!(!s.events().iter().map(js).any(|event| event["type"] == "summoned"));
                s.expect_in_zone(ACE, "graveyard");
            }

            #[test]
            fn heads_with_the_unit_row_full_it_fires_and_the_unit_stays_on_top_of_the_deck() {
                crate::register_all();
                let mut s = with_coin(
                    Coin::Heads,
                    json!({ "p1": { "field": [GARY, GARY, GARY, GARY, GARY], "library": [VANILLA, LUNAR] } }),
                );
                s.end_turn();
                assert_eq!(s.count(GameEventType::TrapFired), 1);
                assert!(!s.events().iter().map(js).any(|event| event["type"] == "summoned"));
                assert_eq!(
                    s.pile(P1, "library").first().map(|card| card.def_id.clone()),
                    Some(VANILLA.to_string())
                );
            }

            #[test]
            fn r33_a_recruited_trap_lands_face_down_unnamed_in_the_opponents_view() {
                crate::register_all();
                let mut s = with_coin(Coin::Heads, json!({ "p1": { "library": [SHEEPISH, VANILLA] } }));
                s.end_turn();
                let sheepish = s.card(SHEEPISH).clone();
                assert_eq!(js(&sheepish.zone)["z"], "field");
                assert_ne!(sheepish.face_up, Some(true));
                assert!(!js(&s.view(P2)).to_string().contains(SHEEPISH));
            }

            #[test]
            fn r386_an_upgrade_recruits_2_on_heads() {
                crate::register_all();
                let mut s = with_coin(Coin::Heads, json!({}));
                step_param(s.card_mut(ACE), "recruits", 1);
                s.end_turn();
                assert_eq!(units(&s), lanes([Some(VANILLA), Some(GARY), None, None, None]));
            }

            #[test]
            fn the_coin_is_seeded_a_round_tripped_state_flips_the_same_coin_and_replays_the_same_turn_end() {
                crate::register_all();
                let s = with_coin(Coin::Heads, json!({}));
                let thawed: GameState =
                    serde_json::from_value(js(s.state())).expect("the state round-trips through JSON");
                let end: Action =
                    json_as(json!({ "type": "endTurn", "playerId": "p1", "nonce": "ace-roundtrip" }));
                let live = reduce(s.state(), &end);
                let frozen = reduce(&thawed, &end);
                assert!(live.error.is_none());
                assert_eq!(frozen.state, live.state);
                assert_eq!(frozen.events, live.events);
                assert!(
                    live.events
                        .iter()
                        .map(js)
                        .any(|event| event["type"] == "trapFired")
                );
            }
        }

        mod radiant {
            use super::*;

            /// R8566005: a Field Trap, it fires, recruits 3 and stays to flip again.
            #[test]
            fn r8566005_heads_it_fires_recruits_3_and_stays() {
                crate::register_all();
                let mut s = with_coin(Coin::Heads, json!({ "radiant": true }));
                s.end_turn();
                assert_eq!(s.count(GameEventType::TrapFired), 1);
                assert_eq!(
                    units(&s),
                    lanes([Some(VANILLA), Some(GARY), Some(VANILLA), None, None])
                );
                assert_eq!(s.count(GameEventType::Upgraded), 3);
                s.expect_in_zone(ACE, "field");
            }

            /// R767000: the kept script's heads recruits unbuffed (its Trap type is the catalog's, folded by version).
            #[test]
            fn r8566005_the_kept_script_recruits_unbuffed() {
                crate::register_all();
                crate::under_kept(ACE, super::super::super::script_before_balance_vg_ii(), || {
                    let mut s = with_coin(Coin::Heads, json!({ "radiant": true }));
                    s.end_turn();
                    assert_eq!(s.count(GameEventType::TrapFired), 1);
                    assert_eq!(s.count(GameEventType::Upgraded), 0);
                    assert_eq!(units(&s), lanes([Some(VANILLA), Some(GARY), Some(VANILLA), None, None]));
                });
            }

            #[test]
            fn r7370003_it_is_revealed_at_your_end_of_turn_and_hidden_before() {
                crate::register_all();
                let mut s = with_coin(Coin::Tails, json!({ "radiant": true }));
                let ace = s.card(ACE).clone();
                assert_ne!(s.card(&ace).revealed, Some(true));
                assert_eq!(js(&s.view(P2))["opponent"]["backrow"][0]["faceDown"], true);
                s.end_turn();
                assert_eq!(s.card(&ace).revealed, Some(true));
                assert_eq!(js(&s.view(P2))["opponent"]["backrow"][0]["faceDown"], false);
            }

            #[test]
            fn r686_tails_it_recruits_1_without_firing_and_stays_set_revealed_readable_still_armed() {
                crate::register_all();
                let mut s = with_coin(Coin::Tails, json!({ "radiant": true }));
                let ace = s.card(ACE).clone();
                s.end_turn();
                assert_eq!(s.count(GameEventType::TrapFired), 0);
                assert_eq!(units(&s), lanes([Some(VANILLA), None, None, None, None]));
                s.expect_in_zone(&ace, "field");
                assert_ne!(s.card(&ace).face_up, Some(true));
                // R686: Revealed regardless of the coin: the opponent reads its face, but it never fired.
                assert_eq!(s.card(&ace).revealed, Some(true));
                let theirs = js(&s.view(P2));
                assert!(theirs.to_string().contains(ACE));
                assert_eq!(theirs["opponent"]["backrow"][0]["faceDown"], false);
            }

            #[test]
            fn tails_a_recruited_trap_lands_face_down_r33_and_the_set_trap_flips_again_at_your_next_end_of_turn()
             {
                crate::register_all();
                let mut s = with_coin(
                    Coin::Tails,
                    json!({ "radiant": true, "p1": { "library": [SHEEPISH, VANILLA, GARY, VANILLA] } }),
                );
                s.end_turn(); // p1's end: tails, Sheepish recruited.
                assert_eq!(js(&s.card(SHEEPISH).zone)["z"], "field");
                assert_ne!(s.card(SHEEPISH).face_up, Some(true));
                assert!(!js(&s.view(P2)).to_string().contains(SHEEPISH));
                s.end_turn(); // p2's end: no coin.
                let second = next_coin(s.state());
                s.end_turn(); // p1's end again: a fresh coin — heads recruits 3, tails 1.
                assert_eq!(s.count(GameEventType::TrapFired), if second == Coin::Heads { 1 } else { 0 });
                assert_eq!(
                    units(&s).iter().filter(|unit| unit.is_some()).count(),
                    if second == Coin::Heads { 3 } else { 1 },
                );
                s.expect_in_zone(
                    ACE,
                    if second == Coin::Heads {
                        "graveyard"
                    } else {
                        "field"
                    },
                );
            }

            #[test]
            fn tails_replays_the_same_from_a_round_tripped_state_one_coin_one_recruit_no_firing() {
                crate::register_all();
                let s = with_coin(Coin::Tails, json!({ "radiant": true }));
                let thawed: GameState =
                    serde_json::from_value(js(s.state())).expect("the state round-trips through JSON");
                let end: Action =
                    json_as(json!({ "type": "endTurn", "playerId": "p1", "nonce": "ace-radiant-roundtrip" }));
                let live = reduce(s.state(), &end);
                let frozen = reduce(&thawed, &end);
                assert!(live.error.is_none());
                assert_eq!(frozen.state, live.state);
                assert_eq!(frozen.events, live.events);
                // One coin; since issue #8566 the recruit's Buff draws from the rng too (R8566005).
                let rolled: Vec<Value> =
                    live.events.iter().map(js).filter(|event| event["type"] == "rolled").collect();
                assert_eq!(rolled.len(), 1, "{rolled:?}");
                let upgraded = live.events.iter().map(js).filter(|event| event["type"] == "upgraded").count();
                assert_eq!(upgraded, 1);
                let summoned: Vec<Value> =
                    live.events.iter().map(js).filter(|event| event["type"] == "summoned").collect();
                assert_eq!(summoned.len(), 1, "{summoned:?}");
                assert!(
                    !live
                        .events
                        .iter()
                        .map(js)
                        .any(|event| event["type"] == "trapFired")
                );
            }

            /// R2652000: Radiant is Revealed before it flips, so its tails reaches both players.
            #[test]
            fn r2652000_radiant_the_revealed_trap_flips_in_both_views() {
                crate::register_all();
                let mut s = with_coin(Coin::Tails, json!({ "radiant": true }));
                s.end_turn();
                assert_eq!(s.count(GameEventType::TrapFired), 0);
                let raw = rolled(s.events());
                assert_eq!(raw.len(), 1);
                assert!(matches!(&raw[0], GameEvent::Rolled { face_down: None, .. }));
                for viewer in [P1, P2] {
                    let seen = rolled(&s.view(viewer).events);
                    assert_eq!(seen.len(), 1, "{viewer} sees the flip");
                    assert!(matches!(
                        &seen[0],
                        GameEvent::Rolled { def_id, rolls, .. } if def_id == ACE && !rolls[0].heads()
                    ));
                }
            }

            /// R1440, R2652001: given Lucky 1 its two coins are one batch, in draw order, heads kept.
            #[test]
            fn r2652001_given_lucky_1_its_two_coins_are_one_report() {
                crate::register_all();
                let mut s = with_coin(Coin::Tails, json!({ "radiant": true }));
                crate::give_lucky(&mut s, ACE, 1);
                let mut coins = Rng::new(&s.state().seed, s.state().rng_cursor);
                let face = |heads: bool| if heads { ROLL_HEADS } else { ROLL_TAILS };
                let faces = vec![face(coins.coin()), face(coins.coin())];
                s.end_turn();
                let raw = rolled(s.events());
                assert_eq!(raw.len(), 1);
                let GameEvent::Rolled { rolls, .. } = &raw[0] else {
                    panic!("a rolled event");
                };
                assert_eq!(rolls.len(), 1);
                assert_eq!(rolls[0].faces, faces);
                assert_eq!(rolls[0].heads(), faces.contains(&ROLL_HEADS));
                assert_eq!(s.count(GameEventType::TrapFired), usize::from(rolls[0].heads()));
            }

            #[test]
            fn tails_with_nothing_to_recruit_nothing_happens_and_it_stays_set() {
                crate::register_all();
                let mut s = with_coin(
                    Coin::Tails,
                    json!({ "radiant": true, "p1": { "library": [LUNAR] } }),
                );
                s.end_turn();
                assert_eq!(s.count(GameEventType::TrapFired), 0);
                assert!(!s.events().iter().map(js).any(|event| event["type"] == "summoned"));
                s.expect_in_zone(ACE, "field");
            }

            #[test]
            fn the_opponents_turns_flip_nothing_and_recruit_nothing() {
                crate::register_all();
                let mut s = with_coin(Coin::Tails, json!({ "radiant": true, "active": "p2" }));
                let cursor = s.state().rng_cursor;
                s.end_turn();
                assert_eq!(s.state().rng_cursor, cursor);
                assert!(!s.events().iter().map(js).any(|event| event["type"] == "summoned"));
            }

            #[test]
            fn r33_a_recruited_trap_lands_face_down() {
                crate::register_all();
                let mut s = with_coin(
                    Coin::Heads,
                    json!({ "radiant": true, "p1": { "library": [SHEEPISH] } }),
                );
                s.end_turn();
                assert_ne!(s.card(SHEEPISH).face_up, Some(true));
                assert!(!js(&s.view(P2)).to_string().contains(SHEEPISH));
            }

            #[test]
            fn r386_a_degrade_recruits_2_on_heads() {
                crate::register_all();
                let mut s = with_coin(Coin::Heads, json!({ "radiant": true }));
                step_param(s.card_mut(ACE), "recruits", -1);
                s.end_turn();
                assert_eq!(units(&s), lanes([Some(VANILLA), Some(GARY), None, None, None]));
            }
        }
    }
}
