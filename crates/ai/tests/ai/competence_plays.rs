//! #8631: the scenes `training/history/screen-8631-weak-cards.md` tabulates, four cards Hard plays far less
//! often than Easy in the 2026-12-19 sweep. Each is played where it is the better play.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, register_cards, trace};

const AIRBLAST_DRILL: &str = "stinkyscapeplus-052";
const LASER_DRILL: &str = "stinkyscapeplus-053";
const DOOMSAYER: &str = "stinkyscapeplus-081";
const LAST_HURRAH: &str = "classic-037";
const VANILLA: &str = "core-008";
const TIMMY: &str = "core-011";
const DECK: [&str; 3] = ["core-008", "core-011", "core-020"];
/// FvH #13 Mr. Small at (9): a hand card with nothing to play.
const SMALL: &str = "felinorsvshumans-013";
const PRICED_OUT: i32 = 4;
const EASY_CRYSTALS: i32 = 4;
const HARD_CRYSTALS: [i32; 2] = [5, AI_DIFFICULTY.hard.mana_cap];
const CURSORS: u32 = 4;
const PLAYED: &str = "P P P P";
const HELD: &str = "- - - -";
/// The smallest hand, the Drill counted, each tier holds Airblast Drill on.
const EASY_HOLDS_FROM: usize = 7;
const HARD_HOLDS_FROM: usize = 6;
const LARGEST_HAND: usize = 8;

/// The sweep's two tiers, Hard at both its crystals.
fn tiers() -> Vec<(bool, i32)> {
    let mut tiers = vec![(false, EASY_CRYSTALS)];
    tiers.extend(HARD_CRYSTALS.iter().map(|crystals| (true, *crystals)));
    tiers
}

/// `card` in hand beside `beside` and `dead` priced-out cards; `hard` seats it on Hard's handicap.
fn scene(
    card: &str,
    (hard, crystals): (bool, i32),
    field: Value,
    beside: &[&str],
    dead: usize,
    library: Value,
) -> Scenario {
    register_cards();
    let mut hand = vec![json!(card)];
    hand.extend(beside.iter().map(|def| json!(def)));
    hand.extend((0..dead).map(|_| json!({ "def": SMALL, "costMod": PRICED_OUT })));
    let handicap = AI_DIFFICULTY.hard;
    let turns_started = if hard {
        crystals - handicap.mana_bonus
    } else {
        crystals
    };
    let mut s = scenario(json!({
        "seed": "r8631", "active": AI, "turn": 2 * turns_started - 1,
        "p1": { "hand": hand, "mana": crystals, "library": library, "field": field },
        "p2": { "hand": [TIMMY], "library": DECK, "field": [VANILLA] },
    }));
    if hard {
        s.state_mut().players[AI].handicap = Some(handicap);
    }
    assert_eq!(max_mana_for(&s.state().players[AI]), crystals);
    s
}

fn ai_turn(s: &Scenario, cursor: u32) -> AiTurnResult {
    play_ai_turn(
        s.state(),
        AI,
        &mut AiOptions::with_budget(create_rng("r8631", cursor), AI_GATE_BUDGET),
    )
}

/// Per cursor at `AI_GATE_BUDGET`: `P` played `card`, `-` held it.
fn ai_plays(s: &Scenario, card: &str) -> String {
    let id = s.card(card).id.clone();
    (0..CURSORS)
        .map(|cursor| {
            let played = ai_turn(s, cursor).decisions.iter().any(
                |decision| matches!(&decision.action, ActionBody::Play { instance_id, .. } if *instance_id == id),
            );
            if played { "P" } else { "-" }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Airblast Drill's fill shrinks as the hand grows: played while it is large, held near a full hand.
#[test]
fn airblast_drill_is_played_on_a_thin_hand_and_held_on_a_full_one_on_either_tier() {
    for tier in tiers() {
        let holds_from = if tier.0 { HARD_HOLDS_FROM } else { EASY_HOLDS_FROM };
        for hand in 1..=LARGEST_HAND {
            let s = scene(AIRBLAST_DRILL, tier, json!([VANILLA]), &[], hand - 1, json!(DECK));
            let kept = if hand < holds_from { PLAYED } else { HELD };
            assert_eq!(ai_plays(&s, AIRBLAST_DRILL), kept, "{tier:?}, hand {hand}");
        }
    }
}

/// Hard holds a card sooner for its extra draw, which the full hand burns.
#[test]
fn airblast_drill_is_held_one_card_sooner_on_hard_for_the_extra_draw_a_full_hand_burns() {
    for crystals in HARD_CRYSTALS {
        let mut s = scene(
            AIRBLAST_DRILL,
            (true, crystals),
            json!([VANILLA]),
            &[],
            HARD_HOLDS_FROM - 1,
            json!(DECK),
        );
        assert_eq!(ai_plays(&s, AIRBLAST_DRILL), HELD, "crystals {crystals}");
        let handicap = s.state_mut().players[AI]
            .handicap
            .as_mut()
            .expect("Hard's handicap");
        handicap.extra_draws_per_turn = 0;
        assert_eq!(
            ai_plays(&s, AIRBLAST_DRILL),
            PLAYED,
            "crystals {crystals}, no extra draw"
        );
    }
}

/// On a Hard seat, the Vanilla attacks before the Drill tributes it.
#[test]
fn a_hard_seat_attacks_with_airblast_drills_tribute_before_it_plays_the_drill() {
    let s = scene(
        AIRBLAST_DRILL,
        (true, HARD_CRYSTALS[1]),
        json!([VANILLA]),
        &[],
        2,
        json!(DECK),
    );
    let vanilla = s.card(VANILLA).id.clone();
    let drill = s.card(AIRBLAST_DRILL).id.clone();
    for cursor in 0..CURSORS {
        let turn = ai_turn(&s, cursor);
        let attacked = turn.decisions.iter().position(
            |decision| matches!(&decision.action, ActionBody::Attack { attacker_id, .. } if *attacker_id == vanilla),
        );
        let played = turn.decisions.iter().position(|decision| {
            matches!(&decision.action, ActionBody::Play { instance_id, tributes, .. }
                if *instance_id == drill && tributes.as_ref().is_some_and(|ids| ids.contains(&vanilla)))
        });
        assert!(
            attacked.zip(played).is_some_and(|(attack, play)| attack < play),
            "cursor {cursor}: {}",
            trace(&turn)
        );
    }
}

#[test]
fn laser_drill_is_played_on_an_open_backrow_on_either_tier() {
    for tier in tiers() {
        for (beside, dead) in [(&[][..], 2), (&[][..], 5), (&[TIMMY][..], 2)] {
            let s = scene(LASER_DRILL, tier, json!([]), beside, dead, json!(DECK));
            assert_eq!(
                ai_plays(&s, LASER_DRILL),
                PLAYED,
                "{tier:?}, beside {beside:?}, dead {dead}"
            );
        }
    }
}

/// Doomsayer is held while a Unit of the seat's stands for it to exile.
#[test]
fn doomsayer_is_played_on_an_empty_board_and_held_over_a_unit_it_would_exile() {
    for tier in tiers() {
        for (field, beside, kept) in [
            (json!([]), &[][..], PLAYED),
            (json!([]), &[TIMMY][..], PLAYED),
            (json!([VANILLA]), &[][..], HELD),
        ] {
            let s = scene(DOOMSAYER, tier, field.clone(), beside, 2, json!(DECK));
            assert_eq!(
                ai_plays(&s, DOOMSAYER),
                kept,
                "{tier:?}, field {field}, beside {beside:?}"
            );
        }
    }
}

#[test]
fn last_hurrah_is_played_on_either_tier() {
    let past_the_cap = HAND_CAP as usize + 2;
    for tier in tiers() {
        for library in [json!([VANILLA, TIMMY]), json!(vec![VANILLA; past_the_cap])] {
            let s = scene(LAST_HURRAH, tier, json!([]), &[], 2, library.clone());
            assert_eq!(ai_plays(&s, LAST_HURRAH), PLAYED, "{tier:?}, library {library}");
        }
    }
}
