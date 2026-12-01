//! C #88 Siphon Squad (SPEC §8.6 row 88; §2.5, §3.2, §10.4, §10.8, R13, R280, R403, R686, R1149000, R2197005,
//! R2500000, R767000).
//! A layer-5 aura (§10.4), attack floored at 0; Radiant's 0 is set last, after every other layer. Dormant
//! until revealed: set and unrevealed, the aura and the preview show nothing (R1149000); revealed by its
//! own start of turn or anything else (R686), or face-up, it works. The self-Tribute is a condition at
//! every state check, the one right after it is set included, live while face-down (R403). The preview
//! (R280) shows X once revealed, to its controller only while not face-up (§10.8). `script_v0_3_7b`
//! keeps the aura working from the moment the card was set (R403's first reading) for replays (R767000).
//! A body carrying this text without being the card (a fusion, a granted text) that arrived this turn
//! holds no self-Tribute (R2500000, as R2197005 ends Floodgates' sweep): else S #112's "Death: Resummon
//! this" would be Tributed again at every state check; REVIEW A3.6's terminator for a self-recursive Death.

use jackioh_engine::effects::reveal;
use jackioh_engine::prelude::*;

pub const ID: &str = "classic-088";

type Read<'a> = HookArgs<'a>;

fn read_of(c: ConditionContext<'_>) -> Read<'_> {
    HookArgs {
        state: c.state,
        self_: c.self_,
        radiant: c.radiant,
    }
}

fn enemy_units(read: Read<'_>) -> i32 {
    active_units_of(read.state, opponent_of(read.self_.controller)).len() as i32
}

/// R2500000: a body that carries this text without being the card and arrived this turn.
fn arrived_carrying_it(read: Read<'_>) -> bool {
    read.self_.def_id != ID && read.self_.summoned_turn == Some(read.state.turn)
}

fn x_now(read: Read<'_>) -> i32 {
    param(&read, "multiplier") * enemy_units(read)
}

/// R1149000: set and neither revealed (R686) nor face-up: dormant, no aura, no preview.
fn dormant(read: Read<'_>) -> bool {
    read.self_.zone.z() == ZoneName::Field
        && read.self_.face_up != Some(true)
        && read.self_.revealed != Some(true)
}

fn siphon(
    mod_: fn(Read<'_>) -> StatMod,
    preview: fn(Read<'_>) -> Vec<PreviewValue>,
    live_face_down: bool,
) -> Script {
    Script {
        // R686: at its controller's start of turn the card shows its face to both, and from then on its
        // aura works (R1149000); a Field Trap fires face-down or up alike.
        start_of_turn: Some(hook(|_ctx| vec![reveal(Default::default())])),
        aura: Some(aura_hook(move |read| {
            if !live_face_down && dormant(read) {
                return vec![];
            }
            vec![AuraEntry {
                applies: Box::new(move |unit: &CardInstance| {
                    unit.zone.z() == ZoneName::Field && unit.controller != read.self_.controller
                }),
                mod_: mod_(read),
            }]
        })),
        // R2500000: v0.3.7b's has no terminator (it folds its replays as it ran, R767000).
        tribute_when: Some(read_hook(move |read| {
            enemy_units(read) == 0 && (live_face_down || !arrived_carrying_it(read))
        })),
        preview: Some(condition_hook(move |c| {
            let read = read_of(c);
            if !live_face_down && dormant(read) {
                return vec![];
            }
            preview(read)
        })),
        // R1487000: the engine puts every face-down card's aura to sleep; v0.3.7b's stays awake.
        live_face_down,
        ..Script::default()
    }
}

fn scripts(live_face_down: bool) -> CardScripts {
    let base = siphon(
        |read| StatMod {
            attack: Some(-x_now(read)),
            ..StatMod::default()
        },
        |read| {
            vec![PreviewValue {
                label: "−X Attack".into(),
                value: x_now(read),
                display: None,
                ids: None,
            }]
        },
        live_face_down,
    );

    // The Radiant face has no X: its preview is empty, which is no preview (R280).
    let radiant = siphon(
        |_read| StatMod {
            set_attack: Some(0),
            ..StatMod::default()
        },
        |_read| vec![],
        live_face_down,
    );

    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    scripts(false)
}

/// R767000: v0.3.7b and before, live from the moment the card was set (R403's first reading).
pub fn script_v0_3_7b() -> CardScripts {
    scripts(true)
}

// R1149000, R686, R403, R386. Unrevealed, the opponent's view shows no Attack drop and never names the
// card (R33). Radiant's 0 comes after all other layers (§10.4), so their hits are no hits (R63).
#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const SIPHON: &str = "classic-088";
    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const MENACE: &str = "core-019"; // Midrange Menace
    const TIMMY: &str = "stand-in (1) 3/3 Rush, First Strike R6/6 Charge, First Strike";
    const WEAPONS: &str = "core-014"; // Jlockeed's Weapons
    const FIENDER: &str = "core-092"; // Felinor Fiender
    const HIT_JOB: &str = "core-016"; // Hit Job
    const ANCHOR: &str = "core-010"; // Rapid Replenish

    use crate::scenario;

    use crate::js;

    use crate::matches_object;

    fn attack_of(s: &Scenario, player: PlayerId, lane: i32) -> i32 {
        match s.unit(player, lane) {
            Some(unit) => s.stats(&unit).attack,
            None => panic!("no unit in {player} lane {lane}"),
        }
    }

    fn set_against(enemies: &[&str], radiant_face: bool, mine: &[&str]) -> Scenario {
        let field: Vec<Value> = enemies
            .iter()
            .enumerate()
            .map(|(at, enemy)| json!({ "def": enemy, "lane": at + 1 }))
            .collect();
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": SIPHON, "radiant": radiant_face }, ANCHOR, HIT_JOB], "field": mine, "mana": 10 },
            "p2": { "hand": [ANCHOR], "field": field }
        }));
        s.play(SIPHON, json!({}));
        s
    }

    /// R686: as its own start of turn or any other reveal leaves it.
    fn reveal_siphon(s: &mut Scenario) {
        s.card_mut(SIPHON).revealed = Some(true);
    }

    /// `set_against`, then revealed (R1149000).
    fn revealed_against(enemies: &[&str], radiant_face: bool, mine: &[&str]) -> Scenario {
        let mut s = set_against(enemies, radiant_face, mine);
        reveal_siphon(&mut s);
        s
    }

    mod base {
        use super::*;

        /// R1149000: unrevealed, enemy Units keep their Attack; revealed, each takes −2 × 2
        #[test]
        fn r1149000_set_and_unrevealed_enemy_units_keep_their_attack_and_lose_it_once_revealed() {
            let mut s = set_against(&[VANILLA, MENACE], false, &[]);
            let siphon = s.card(SIPHON).clone();

            assert_ne!(s.card(&siphon).face_up, Some(true));
            assert_ne!(s.card(&siphon).revealed, Some(true));
            assert!(!s.events().iter().any(|event| matches!(event, GameEvent::TrapFired { .. })));
            assert_eq!(attack_of(&s, P2, 1), 4);
            assert_eq!(attack_of(&s, P2, 2), 9);

            reveal_siphon(&mut s);
            assert_ne!(s.card(&siphon).face_up, Some(true));
            assert_eq!(attack_of(&s, P2, 1), 0);
            assert_eq!(attack_of(&s, P2, 2), 5);
        }

        /// R1149000: the preview shows nothing while unrevealed, and X once it is
        #[test]
        fn r1149000_the_base_preview_shows_nothing_while_unrevealed() {
            let mut s = set_against(&[VANILLA, MENACE], false, &[]);
            let preview = |s: &Scenario| js(&s.view(P1))["you"]["backrow"][0].get("preview").cloned();

            assert_eq!(preview(&s), None);
            reveal_siphon(&mut s);
            let shown = must(preview(&s), "the preview once revealed");
            assert_eq!(shown[0]["value"], json!(4));
        }

        /// R767000: a v0.3.7 game folds under the kept script, live from the set (R403)
        #[test]
        fn r1149000_r767000_a_game_on_v0_3_7_folds_under_the_kept_script_live_while_set_and_unrevealed() {
            crate::register_all();
            let shipped = crate::shipped_catalog("v0.3.0c").expect("v0.3.0c is carried");
            jackioh_engine::with_shipped(Some(shipped), || {
                let s = set_against(&[VANILLA, MENACE], false, &[]);
                assert_ne!(s.card(SIPHON).revealed, Some(true));
                assert_eq!(attack_of(&s, P2, 1), 0);
                assert_eq!(attack_of(&s, P2, 2), 5);
            });
        }

        /// R686 at its controller's next start of turn it shows its face, still armed
        #[test]
        fn r686_r1149000_start_of_turn_reveal_at_its_controller_s_next_start_of_turn_it_shows_its_face_and_wakes() {
            let mut s = set_against(&[VANILLA, MENACE], false, &[]);
            assert_ne!(s.card(SIPHON).revealed, Some(true));
            s.end_turn(); // p2's turn: nothing shows, the aura sleeps.
            assert_ne!(s.card(SIPHON).revealed, Some(true));
            assert_eq!(attack_of(&s, P2, 1), 4);
            assert_eq!(attack_of(&s, P2, 2), 9);
            s.end_turn(); // p1's turn: the start of turn reveals it.
            assert_eq!(s.card(SIPHON).revealed, Some(true));
            assert_ne!(s.card(SIPHON).face_up, Some(true));
            assert!(!s.events().iter().any(|event| matches!(event, GameEvent::TrapFired { .. })));
            assert!(serde_json::to_string(&s.view(P2)).expect("serializable").contains(SIPHON));
            assert_eq!(attack_of(&s, P2, 1), 0);
            assert_eq!(attack_of(&s, P2, 2), 5);
        }

        #[test]
        fn its_own_units_are_untouched() {
            let s = revealed_against(&[VANILLA], false, &[MENACE]);
            assert_eq!(attack_of(&s, P1, 1), 9);
            assert_eq!(attack_of(&s, P2, 1), 2);
        }

        #[test]
        fn x_is_recomputed_on_every_change_one_enemy_unit_fewer_x_drops_from_4_to_2() {
            let mut s = revealed_against(&[VANILLA, MENACE], false, &[]);
            assert_eq!(attack_of(&s, P2, 2), 5);

            let vanilla = s.card(VANILLA).clone();
            s.play(HIT_JOB, json!({ "targets": pick::instance(&vanilla) }));

            assert_eq!(attack_of(&s, P2, 2), 7);
        }

        #[test]
        fn s10_4_attack_floors_at_0_three_enemy_units_x_6_a_3_attack_unit_reads_0() {
            let s = revealed_against(&[TIMMY, VANILLA, MENACE], false, &[]);
            assert_eq!(attack_of(&s, P2, 1), 0);
            assert_eq!(attack_of(&s, P2, 3), 3);
        }

        #[test]
        fn r403_right_after_it_is_set_with_the_opponent_holding_no_units_it_tributes_itself() {
            let mut s = set_against(&[], false, &[]);
            let siphon = s.card(SIPHON).clone();

            s.expect_in_zone(&siphon, "graveyard");
            assert!(s.events().iter().any(
                |event| matches!(event, GameEvent::Destroyed { instance_id, .. } if *instance_id == siphon.id)
            ));
        }

        #[test]
        fn r403_whenever_the_opponent_s_last_unit_leaves_the_next_state_check_tributes_it() {
            let mut s = set_against(&[VANILLA], false, &[]);
            let siphon = s.card(SIPHON).clone();
            s.expect_in_zone(&siphon, "field");

            let vanilla = s.card(VANILLA).clone();
            s.play(HIT_JOB, json!({ "targets": pick::instance(&vanilla) }));

            s.expect_in_zone(&siphon, "graveyard");
        }

        /// R33, R1149000: unrevealed, the opponent's view never names it and shows no drop
        #[test]
        fn r33_r1149000_unrevealed_the_opponent_s_view_never_names_the_card_and_shows_no_drop() {
            let mut s = set_against(&[VANILLA, MENACE], false, &[]);
            let theirs = js(&s.view(P2));

            let text = serde_json::to_string(&theirs).expect("serializable");
            assert!(!text.contains(SIPHON));
            assert!(!text.contains("Siphon Squad"));
            let menace = &theirs["you"]["units"][1];
            assert!(matches_object(menace, &json!({ "defId": MENACE, "attack": 9 })));

            reveal_siphon(&mut s);
            let theirs = js(&s.view(P2));
            assert!(serde_json::to_string(&theirs).expect("serializable").contains(SIPHON));
            let menace = &theirs["you"]["units"][1];
            assert!(matches_object(menace, &json!({ "defId": MENACE, "attack": 5 })));
        }

        #[test]
        fn s3_2_r13_a_stack_pile_is_one_unit_only_its_top_counts_toward_x_and_takes_the_x() {
            let mut s = scenario(json!({
                "p1": { "hand": [SIPHON, ANCHOR] },
                "p2": { "hand": [ANCHOR], "field": [VANILLA, { "def": FIENDER, "stack": true }] }
            }));
            s.play(SIPHON, json!({}));
            reveal_siphon(&mut s);

            assert_eq!(attack_of(&s, P2, 1), 5 - 2);
        }

        #[test]
        fn its_own_controller_s_units_never_count_toward_x() {
            let s = revealed_against(&[MENACE], false, &[VANILLA, TIMMY]);
            assert_eq!(attack_of(&s, P2, 1), 7);
        }

        #[test]
        fn r386_an_upgrade_makes_it_3_the_count() {
            let mut s = scenario(json!({
                "p1": { "hand": [SIPHON, ANCHOR] },
                "p2": { "hand": [ANCHOR], "field": [MENACE, { "def": VANILLA, "lane": 2 }] }
            }));
            step_param(s.card_mut(SIPHON), "multiplier", 1);
            s.play(SIPHON, json!({}));
            reveal_siphon(&mut s);

            assert_eq!(attack_of(&s, P2, 1), 3);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1149000_radiant_unrevealed_keeps_attack_revealed_sets_0() {
            let mut s = set_against(&[VANILLA, MENACE], true, &[]);

            assert_ne!(s.card(SIPHON).face_up, Some(true));
            assert_eq!(attack_of(&s, P2, 1), 4);
            assert_eq!(attack_of(&s, P2, 2), 9);

            reveal_siphon(&mut s);
            assert_ne!(s.card(SIPHON).face_up, Some(true));
            assert_eq!(attack_of(&s, P2, 1), 0);
            assert_eq!(attack_of(&s, P2, 2), 0);
        }

        #[test]
        fn s10_4_the_0_is_set_after_every_other_layer_a_buffed_unit_under_an_attack_aura_still_reads_0() {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": SIPHON, "radiant": true }, ANCHOR] },
                "p2": { "hand": [ANCHOR], "field": [MENACE], "backrow": [WEAPONS] }
            }));
            let menace = s.card(MENACE).id.clone();
            must(find_instance_mut(s.state_mut(), &menace), "the Menace").buffs.attack += 5;
            assert_eq!(attack_of(&s, P2, 1), 9 + 5 + 1);

            s.play(SIPHON, json!({}));
            reveal_siphon(&mut s);

            assert_eq!(attack_of(&s, P2, 1), 0);
        }

        #[test]
        fn r63_their_hits_are_no_hits_a_9_9_s_strike_back_deals_nothing_and_a_0_attack_unit_can_t_attack_at_all() {
            let mut s = revealed_against(&[MENACE], true, &[VANILLA]);
            let mine = s.card(VANILLA).clone();

            let menace = s.card(MENACE).clone();
            s.attack(&mine, &menace);

            assert!(!s.last_events().iter().any(
                |event| matches!(event, GameEvent::Damage { target_id, .. } if *target_id == mine.id)
            ));
            s.expect_stats(&mine, json!({ "health": 4 }));
            s.end_turn();
            assert!(!legal_actions(s.state(), P2).iter().any(|action| js(action)["type"] == json!("attack")));
            let menace = s.card(MENACE).clone();
            s.expect_refused_with(|s| s.attack(&menace, "hero"), "0 attack");
        }

        #[test]
        fn r403_it_tributes_itself_when_the_opponent_controls_no_units() {
            let mut empty = set_against(&[], true, &[]);
            empty.expect_in_zone(SIPHON, "graveyard");

            let mut s = set_against(&[VANILLA], true, &[]);
            let vanilla = s.card(VANILLA).clone();
            s.play(HIT_JOB, json!({ "targets": pick::instance(&vanilla) }));
            s.expect_in_zone(SIPHON, "graveyard");
        }

        #[test]
        fn its_own_units_keep_their_attack() {
            let s = revealed_against(&[VANILLA], true, &[MENACE]);
            assert_eq!(attack_of(&s, P1, 1), 9);
        }

        #[test]
        fn r386_the_multiplier_changes_nothing_on_the_radiant_face() {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": SIPHON, "radiant": true }, ANCHOR] },
                "p2": { "hand": [ANCHOR], "field": [MENACE] }
            }));
            step_param(s.card_mut(SIPHON), "multiplier", 1);
            s.play(SIPHON, json!({}));
            reveal_siphon(&mut s);

            assert_eq!(attack_of(&s, P2, 1), 0);
        }
    }

    /// R2500000: Siphon Squad's Tribute and S #112's "Death: Resummon this" fused onto one Unit, the
    /// opponent holding none: the board never settled (daily fuzz seeds 7243 and, in Duos, 1231).
    mod r2500000_a_fused_tribute_meets_a_resummon_that_comes_back {
        use super::*;
        use jackioh_engine::effects::fuse_cards;
        use jackioh_engine::prelude::{EngineSink, Rng};

        const JOB_APPLICATION: &str = "stinkyscape-112";

        /// P1's Unit with both texts fused, P2 holding no Units. It stood there before this turn, or
        /// (`arrived_this_turn`) was played now.
        fn fused_unit(seed: &str, arrived_this_turn: bool) -> (Scenario, String) {
            let library = vec![MENACE; 10];
            let mut s = scenario(json!({
                "seed": seed,
                "p1": {
                    "hand": if arrived_this_turn { json!([VANILLA]) } else { json!([]) },
                    "field": if arrived_this_turn { json!([]) } else { json!([{ "def": VANILLA, "lane": 1 }]) },
                    "library": library,
                    "mana": 10,
                },
                "p2": { "library": library },
            }));
            if arrived_this_turn {
                s.play(VANILLA, json!({ "zone": 1 }));
            }
            let id = s.unit_at(P1, 1).id;
            let fuse = fuse_cards(json_as(json!({
                "instanceIds": [id],
                "defIds": [SIPHON, JOB_APPLICATION],
                "targetInstanceId": id,
            })));
            crate::run_as(&mut s, fuse, P1);
            assert!(s.card(id.as_str()).def_id.starts_with("t-"), "fused into a new definition");
            (s, id)
        }

        fn settle(s: &mut Scenario) -> Vec<GameEvent> {
            let mut events: Vec<GameEvent> = Vec::new();
            let state = s.state_mut();
            let mut rng = Rng::new(&state.seed, state.rng_cursor);
            {
                let mut sink = EngineSink::new(&mut *state, &mut events, &mut rng);
                jackioh_engine::state_check::state_check(&mut sink);
            }
            state.rng_cursor = rng.cursor();
            events
        }

        fn deaths_of(events: &[GameEvent], id: &str) -> usize {
            events
                .iter()
                .filter(|event| matches!(event, GameEvent::Destroyed { instance_id, .. } if instance_id == id))
                .count()
        }

        #[test]
        fn r2500000_a_body_that_stood_there_before_is_tributed_returns_and_then_stays() {
            let (mut s, id) = fused_unit("r2500000-older", false);
            let events = settle(&mut s);
            assert_eq!(deaths_of(&events, &id), 1, "Tributed once, resummoned, and the check settled");
            s.expect_in_zone(id.as_str(), "field");
        }

        #[test]
        fn r2500000_a_body_that_arrived_this_turn_is_not_tributed_at_all() {
            let (mut s, id) = fused_unit("r2500000-arrived", true);
            let events = settle(&mut s);
            assert_eq!(deaths_of(&events, &id), 0, "it arrived this turn");
            s.expect_in_zone(id.as_str(), "field");
        }

        #[test]
        fn r2500000_a_printed_siphon_squad_still_tributes_the_turn_it_is_set() {
            let mut s = set_against(&[], false, &[]);
            s.expect_in_zone(SIPHON, "graveyard");
        }
    }
}
