//! #79 Twinspell (SPEC §8.3 row 79; §2.2, §6.2 Echo, §10.5 step 6, R384, R3044000, R5236006, R5236005,
//! R7203003, R386, R5359002).
//! An Activate, once a turn (R384): it puts a sourceless this-turn `echoNextSpell` rider on its controller,
//! granting its own amount to the next Spell they play, a cast included (R70); cleanup ends it unused
//! (§2.2). The base face then goes to the graveyard by a plain move, no death (R3044000), once its
//! Durability is spent (R5236006). Through v0.5.11r it was a lasting `staticFlags.echoGrant` (R30, R209;
//! `script_v0_5_11o`, kept, R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "core-079";

/// R3044000: a sourceless rider grants its own amount (`echo::echo_grant_of`), spent by the next Spell
/// its player plays (§10.5 step 4, `echo::granted_echo`) or ended at cleanup (§2.2).
fn next_spell_echoes(ctx: &EffectContext<'_>) -> Effect {
    add_player_modifier(json_as(json!({
        "player": "self",
        "mod": {
            "kind": "echoNextSpell",
            "amount": param(ctx, "echoGain"),
            "expiry": { "until": "thisTurn", "turn": ctx.state.turn },
        },
    })))
}

/// The one Activate (R384). The base face then moves itself to the graveyard (not a death, R3044000) when
/// its Durability 1 is spent (R5236006); a card printing none (an older catalog, R767000) moves after every
/// use, as does `reads_durability` off, the script `KEPT_SCRIPTS` folds earlier replays under (`history.rs`).
pub(crate) fn twinspell(stays: bool, reads_durability: bool) -> Script {
    let echo = ActivationDecl {
        id: "echo".to_string(),
        label: "The next Spell you play this turn gains Echo".to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let mut effects = vec![next_spell_echoes(ctx)];
            let left = ctx.live_self().and_then(|card| durability_left(&*ctx.state, card));
            if !stays && (!reads_durability || left.is_none_or(|left| left <= DURABILITY_SPENT_OUT)) {
                effects.push(send_to_graveyard(json_as(json!({ "target": { "of": "self" } }))));
            }
            effects
        }),
    };
    Script {
        activations: vec![echo],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: twinspell(false, true),
        radiant: twinspell(true, true),
    }
}


/// R767000, R30, R209: through v0.5.11r a lasting grant: the engine reads the declared `echoGain` (R386)
/// off the face worn when a Spell takes it and buries the Twinspell. `KEPT_SCRIPTS` folds those replays.
fn twinspell_v0_5_11o(amount: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            echo_grant: Some(amount),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

/// R767000: the script for v0.5.11r and before.
pub fn script_v0_5_11o() -> CardScripts {
    CardScripts {
        base: twinspell_v0_5_11o(1),
        radiant: twinspell_v0_5_11o(2),
    }
}

// #79: the echo count is read through The Coin (§7), whose "Gain 1 mana" makes each resolution a number:
// one extra is +2, two extra +3. Fresh prompts per repeat are the engine's (`engine/tests/rules/echo.rs`).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const TWINSPELL: &str = "core-079";
    const COIN: &str = "core-t-coin";
    const VANILLA: &str = "core-008";

    const LIBRARY: [&str; 4] = ["core-008", "core-008", "core-008", "core-008"];

    /// No `mods()` accessor: read off the state.
    fn echo_riders(s: &Scenario) -> Vec<Value> {
        s.state()
            .players
            .p1
            .mods
            .iter()
            .map(js)
            .filter(|modifier| modifier["kind"] == "echoNextSpell")
            .collect()
    }

    fn first_echo_rider(s: &Scenario) -> Value {
        echo_riders(s).into_iter().next().expect("an echoNextSpell modifier")
    }

    /// Mana 4: Twinspell (1), The Coin (0) and the Vanilla (1) fit one turn.
    fn with_coin(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [{ "def": TWINSPELL, "radiant": radiant }, COIN, VANILLA],
                "mana": 4,
                "library": LIBRARY
            },
            "p2": { "hand": ["core-005"], "field": ["core-019"], "library": LIBRARY }
        }))
    }

    fn activated(radiant: bool) -> Scenario {
        let mut s = with_coin(radiant);
        s.play(TWINSPELL, json!({}));
        s.activate(TWINSPELL, json!({}));
        s
    }

    #[test]
    fn r3044000_r767000_the_kept_script_is_the_lasting_grant_echo_1_and_radiant_echo_2() {
        let kept = script_v0_5_11o();
        let grant = |face: &Script| face.static_flags.as_ref().and_then(|flags| flags.echo_grant);
        assert_eq!(grant(&kept.base), Some(1));
        assert_eq!(grant(&kept.radiant), Some(2));
        assert!(kept.base.activations.is_empty() && kept.radiant.activations.is_empty());
        let now = script();
        assert_eq!(grant(&now.base), None);
        assert_eq!(grant(&now.radiant), None);
    }

    #[test]
    fn r386_an_upgrade_grants_echo_2_and_neither_face_can_be_nerfed_below_echo_1() {
        for radiant in [false, true] {
            let mut s = with_coin(radiant);
            assert!(!can_degrade_number(&s, TWINSPELL, "echoGain"), "radiant {radiant}");
            assert!(can_upgrade_number(&s, TWINSPELL, "echoGain"), "radiant {radiant}");
            assert_eq!(upgrade_number(&mut s, TWINSPELL, "echoGain"), 2);
            s.play(TWINSPELL, json!({}));
            s.activate(TWINSPELL, json!({}));
            assert_eq!(first_echo_rider(&s)["amount"], 2);

            // Once per resolution: 3 left, plus three.
            s.play(COIN, json!({}));

            s.expect_mana(P1, 3 + 1 + 2);
        }
    }

    #[test]
    fn r7203003_both_faces_print_tradable_and_only_the_base_durability_1() {
        let def = crate::card_def(TWINSPELL);
        for face in [&def.base, &def.radiant] {
            assert!(face.keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Tradable));
        }
        assert!(def.base.keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Durability));
        assert!(!def.radiant.keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Durability));
    }

    mod n79_twinspell_base {
        use super::*;

        #[test]
        fn r384_playing_it_grants_nothing_until_it_is_activated() {
            let mut s = with_coin(false);
            s.play(TWINSPELL, json!({}));

            assert_eq!(echo_riders(&s).len(), 0);
            s.play(COIN, json!({}));

            s.expect_mana(P1, 4);
            s.expect_in_zone(TWINSPELL, "field");
        }

        #[test]
        fn r3044000_its_activate_puts_a_this_turn_echo_1_rider_with_no_source_on_its_controller() {
            let s = activated(false);

            assert_eq!(echo_riders(&s).len(), 1);
            let rider = first_echo_rider(&s);
            assert!(
                matches_object(
                    &rider,
                    &json!({
                        "kind": "echoNextSpell",
                        "amount": 1,
                        "expiry": { "until": "thisTurn", "turn": s.state().turn },
                    })
                ),
                "{rider}"
            );
            assert_eq!(rider.get("sourceId"), None, "{rider}");
        }

        #[test]
        fn r3044000_then_it_goes_to_the_graveyard_by_a_plain_move_and_not_a_death() {
            let mut s = with_coin(false);
            let twin = s.card(TWINSPELL).clone();
            s.play(TWINSPELL, json!({}));

            s.activate(TWINSPELL, json!({}));

            s.expect_in_zone(&twin, "graveyard");
            assert!(
                s.last_events()
                    .iter()
                    .all(|event| event.event_type() != GameEventType::Destroyed)
            );
            assert_eq!(s.state().counters.destroyed, 0);
        }

        /// R5359002, R5236006: a fusion sums its ingredients' Durability, so base+base has 2: the first use
        /// leaves it, the second sends it to the graveyard.
        #[test]
        fn r5359002_two_fused_base_twinspells_stay_for_a_second_use() {
            let mut s = with_coin(false);
            let twin = s.card(TWINSPELL).clone();
            s.play(TWINSPELL, json!({}));
            let kept = s.card(&twin).clone();
            let mut events: Vec<GameEvent> = Vec::new();
            let mut rng = Rng::new(&s.state().seed.clone(), s.state().rng_cursor);
            let state = s.state_mut();
            let phantom = new_instance(state, TWINSPELL, P1, Zone::Gone { player: P1 });
            let fused = jackioh_engine::subsystems::fuse::fuse(
                &mut EngineSink::new(state, &mut events, &mut rng),
                jackioh_engine::subsystems::fuse::FuseArgs {
                    ingredients: vec![kept.clone(), phantom],
                    target: Some(kept),
                    ..Default::default()
                },
            );
            assert!(fused.is_some(), "the fusion is made");
            assert_eq!(durability_left(s.state(), s.card(&twin)), Some(2));

            // The fusion carries both Activates, so the action names one (R102, R384).
            s.activate(&twin, json!({ "ability": "echo" }));
            s.expect_in_zone(&twin, "field");
            assert_eq!(durability_left(s.state(), s.card(&twin)), Some(1));

            s.end_turn();
            s.end_turn();
            s.activate(&twin, json!({ "ability": "echo" }));
            s.expect_in_zone(&twin, "graveyard");
        }

        #[test]
        fn r3044000_indestructible_does_not_keep_it_on_the_field() {
            let mut s = with_coin(false);
            let twin = s.card(TWINSPELL).clone();
            s.play(TWINSPELL, json!({}));
            s.card_mut(TWINSPELL)
                .granted_keywords
                .push(Keyword::Indestructible);

            s.activate(TWINSPELL, json!({}));

            s.expect_in_zone(&twin, "graveyard");
            assert_eq!(echo_riders(&s).len(), 1);
        }

        #[test]
        fn s10_5_step_6_the_next_spell_this_turn_resolves_one_extra_time() {
            let mut s = activated(false); // 4 − 1 = 3

            s.play(COIN, json!({})); // 0, then 1 mana per resolution

            s.expect_mana(P1, 5);
            assert_eq!(echo_riders(&s).len(), 0);
        }

        #[test]
        fn r3044000_a_unit_played_first_leaves_the_grant_for_the_next_spell() {
            let mut s = activated(false); // 3
            s.play(VANILLA, json!({})); // 2
            assert_eq!(echo_riders(&s).len(), 1);

            s.play(COIN, json!({})); // +1 twice

            s.expect_mana(P1, 4);
            assert_eq!(echo_riders(&s).len(), 0);
        }

        #[test]
        fn r3044000_only_the_next_spell_echoes_a_second_spell_resolves_once() {
            let mut s = scenario(json!({
                "p1": { "hand": [TWINSPELL, COIN, COIN], "mana": 4, "library": LIBRARY },
                "p2": { "hand": ["core-005"], "field": ["core-019"], "library": LIBRARY }
            }));
            s.play(TWINSPELL, json!({})); // 4 − 1 = 3
            s.activate(TWINSPELL, json!({}));
            let coins: Vec<CardInstance> = s.hand(P1).into_iter().filter(|card| card.def_id == COIN).collect();
            let (Some(first), Some(second)) = (coins.first().cloned(), coins.get(1).cloned()) else {
                panic!("setup: two Coins in hand");
            };
            s.play(&first, json!({})); // +1 per resolution, twice: 5
            s.expect_mana(P1, 5);

            s.play(&second, json!({})); // +1 once: 6

            // The rider was spent on the first spell, so this one carries no Echo (§10.5 step 6).
            s.expect_mana(P1, 6);
            assert_eq!(echo_riders(&s).len(), 0);
        }

        #[test]
        fn s2_2_an_unused_grant_ends_at_this_turns_cleanup() {
            let mut s = activated(false);

            s.end_turn();

            assert_eq!(echo_riders(&s).len(), 0);
            s.end_turn();
            let before = s.state().players.p1.mana.current;
            s.play(COIN, json!({}));
            s.expect_mana(P1, before + 1);
        }
    }

    mod n79_twinspell_radiant {
        use super::*;

        #[test]
        fn r3044000_its_activate_grants_echo_1_and_it_stays_on_the_field() {
            let mut s = with_coin(true);
            let twin = s.card(TWINSPELL).clone();
            s.play(TWINSPELL, json!({}));

            s.activate(TWINSPELL, json!({}));

            s.expect_in_zone(&twin, "field");
            let rider = first_echo_rider(&s);
            assert!(
                matches_object(
                    &rider,
                    &json!({
                        "kind": "echoNextSpell",
                        "amount": 1,
                        "expiry": { "until": "thisTurn", "turn": s.state().turn },
                    })
                ),
                "{rider}"
            );
            assert_eq!(rider.get("sourceId"), None, "{rider}");
        }

        #[test]
        fn s10_5_step_6_radiant_makes_the_next_spell_resolve_one_extra_time() {
            let mut s = activated(true); // 3

            s.play(COIN, json!({})); // two resolutions of +1

            s.expect_mana(P1, 5);
            s.expect_in_zone(TWINSPELL, "field");
        }

        #[test]
        fn r384_once_a_turn_a_second_activation_is_refused() {
            let mut s = activated(true);

            s.expect_refused(|s| s.activate(TWINSPELL, json!({})));

            assert_eq!(echo_riders(&s).len(), 1);
        }

        #[test]
        fn r384_it_serves_again_on_its_controllers_next_turn() {
            let mut s = activated(true);
            s.end_turn();
            assert_eq!(echo_riders(&s).len(), 0);
            s.end_turn();

            s.activate(TWINSPELL, json!({}));
            let before = s.state().players.p1.mana.current;
            s.play(COIN, json!({}));

            s.expect_mana(P1, before + 2);
            s.expect_in_zone(TWINSPELL, "field");
        }
    }
}
