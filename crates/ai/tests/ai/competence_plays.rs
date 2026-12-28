//! #8631: the scenes `training/history/screen-8631-weak-cards.md` tabulates, four cards Hard plays far less
//! often than Easy in the 2026-12-19 sweep. Each is played where it is the better play. #9771: both Drills on their
//! Radiant faces too, which the 2026-12-26 sweep banned (`training/history/screen-9771-giga-drills.md`).
//! #9815: Ego Death and Alternate Fate (`training/history/screen-9815-ego-death-alternate-fate.md`).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, act, is_legal, register_cards, trace};

const AIRBLAST_DRILL: &str = "stinkyscapeplus-052";
const LASER_DRILL: &str = "stinkyscapeplus-053";
/// A 10/10 with Tribute 1, Indestructible.
const THE_ROCK: &str = "core-066";
const DOOMSAYER: &str = "stinkyscapeplus-081";
const LAST_HURRAH: &str = "classic-037";
/// FvH #173 Plagiarized: Ego Death: swap hands, the cards received (1) cheaper, (2) when Radiant.
const EGO_DEATH: &str = "felinorsvshumans-173";
/// M #26: neither player's mana refreshes naturally, and each end of turn fills both backrows with Mana Wells.
const ALTERNATE_FATE: &str = "meditative-026";
/// VG #216 Superscout 2000, a Field Spell.
const FIELD_SPELL: &str = "vainglorious-216";
/// VG #115 Scout Mine, a Trap.
const TRAP: &str = "vainglorious-115";
const VANILLA: &str = "core-008";
const TIMMY: &str = "core-011";
const DECK: [&str; 3] = ["core-008", "core-011", "core-020"];
/// FvH #13 Mr. Small at (9): a hand card with nothing to play.
const SMALL: &str = "felinorsvshumans-013";
const PRICED_OUT: i32 = 3;
const EASY_CRYSTALS: i32 = MAX_MANA;
const HARD_CRYSTALS: [i32; 2] = [MAX_MANA + 1, AI_DIFFICULTY.hard.mana_cap];
const CURSORS: u32 = 4;
const PLAYED: &str = "P P P P";
const HELD: &str = "- - - -";
const TRADED: &str = "T T T T";
/// Hands, the Drill counted, from the Drill alone to a full one; Hard held it from 6 and Easy from 7 while
/// it asked a Tribute.
const HANDS: [usize; 4] = [1, 4, 7, HAND_CAP as usize];

/// The sweep's two tiers, Hard at both its crystals.
fn tiers() -> Vec<(bool, i32)> {
    let mut tiers = vec![(false, EASY_CRYSTALS)];
    tiers.extend(HARD_CRYSTALS.iter().map(|crystals| (true, *crystals)));
    tiers
}

fn radiant(card: &str) -> Value {
    json!({ "def": card, "radiant": true })
}

/// `card` in hand beside `beside` and `dead` priced-out cards; `hard` seats it on Hard's handicap.
fn scene(
    card: impl Into<Value>,
    tier: (bool, i32),
    field: Value,
    beside: &[&str],
    dead: usize,
    library: Value,
) -> Scenario {
    scene_against(card, tier, field, beside, dead, library, (&[TIMMY], &[]))
}

/// `scene` against an enemy holding `their_hand` behind `their_backrow`.
fn scene_against(
    card: impl Into<Value>,
    (hard, crystals): (bool, i32),
    field: Value,
    beside: &[&str],
    dead: usize,
    library: Value,
    (their_hand, their_backrow): (&[&str], &[&str]),
) -> Scenario {
    register_cards();
    let mut hand = vec![card.into()];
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
        "p2": { "hand": their_hand, "library": DECK, "field": [VANILLA], "backrow": their_backrow },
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

/// Every decision of `turn` is legal where it was made, no fallback, and simulated without a panic.
fn assert_clean(s: &Scenario, turn: &AiTurnResult) {
    assert_eq!(turn.decisions.len(), turn.actions.len(), "a refused decision");
    let mut state = s.state().clone();
    for (decision, action) in turn.decisions.iter().zip(&turn.actions) {
        assert!(
            is_legal(&state, AI, &decision.action),
            "an illegal decision: {}",
            trace(turn)
        );
        assert_ne!(
            decision.reason,
            DecisionReason::Fallback,
            "a fallback: {}",
            trace(turn)
        );
        assert_eq!(
            decision.stats.sim_panics,
            0,
            "a simulation panicked: {}",
            trace(turn)
        );
        state = act(&state, AI, &action.body);
    }
}

/// Per cursor at `AI_GATE_BUDGET`: `P` played `card`, `T` traded it, `-` held it; each turn is clean
/// (`assert_clean`).
fn ai_plays(s: &Scenario, card: &str) -> String {
    let id = s.card(card).id.clone();
    (0..CURSORS)
        .map(|cursor| {
            let turn = ai_turn(s, cursor);
            assert_clean(s, &turn);
            let played = turn.decisions.iter().any(
                |decision| matches!(&decision.action, ActionBody::Play { instance_id, .. } if *instance_id == id),
            );
            let traded = turn.decisions.iter().any(
                |decision| matches!(&decision.action, ActionBody::Trade { instance_id } if *instance_id == id),
            );
            match (played, traded) {
                (true, _) => "P",
                (_, true) => "T",
                _ => "-",
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Airblast Drill has no Tribute since #9280, so even the one card it fills a full hand with is worth its
/// play.
#[test]
fn airblast_drill_is_played_on_a_thin_hand_and_on_a_full_one_on_either_tier() {
    for tier in tiers() {
        for hand in HANDS {
            let s = scene(AIRBLAST_DRILL, tier, json!([VANILLA]), &[], hand - 1, json!(DECK));
            assert_eq!(ai_plays(&s, AIRBLAST_DRILL), PLAYED, "{tier:?}, hand {hand}");
        }
    }
}

#[test]
fn a_radiant_airblast_drill_is_played_on_a_thin_hand_and_on_a_full_one_on_either_tier() {
    for tier in tiers() {
        for hand in HANDS {
            let s = scene(
                radiant(AIRBLAST_DRILL),
                tier,
                json!([VANILLA]),
                &[],
                hand - 1,
                json!(DECK),
            );
            assert!(s.card(AIRBLAST_DRILL).radiant);
            assert_eq!(ai_plays(&s, AIRBLAST_DRILL), PLAYED, "{tier:?}, hand {hand}");
        }
    }
}

/// Hard plays it with its extra draw, which the full hand burns, and without.
#[test]
fn airblast_drill_is_played_on_hard_with_or_without_the_extra_draw_a_full_hand_burns() {
    for crystals in HARD_CRYSTALS {
        let mut s = scene(
            AIRBLAST_DRILL,
            (true, crystals),
            json!([VANILLA]),
            &[],
            HAND_CAP as usize - 1,
            json!(DECK),
        );
        assert_eq!(ai_plays(&s, AIRBLAST_DRILL), PLAYED, "crystals {crystals}");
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

/// On a Hard seat, the Vanilla attacks before The Rock tributes it.
#[test]
fn a_hard_seat_attacks_with_the_rocks_tribute_before_it_plays_the_rock() {
    let s = scene(
        THE_ROCK,
        (true, HARD_CRYSTALS[1]),
        json!([VANILLA]),
        &[],
        2,
        json!(DECK),
    );
    let vanilla = s.card(VANILLA).id.clone();
    let rock = s.card(THE_ROCK).id.clone();
    for cursor in 0..CURSORS {
        let turn = ai_turn(&s, cursor);
        let attacked = turn.decisions.iter().position(
            |decision| matches!(&decision.action, ActionBody::Attack { attacker_id, .. } if *attacker_id == vanilla),
        );
        let played = turn.decisions.iter().position(|decision| {
            matches!(&decision.action, ActionBody::Play { instance_id, tributes, .. }
                if *instance_id == rock && tributes.as_ref().is_some_and(|ids| ids.contains(&vanilla)))
        });
        assert!(
            attacked.zip(played).is_some_and(|(attack, play)| attack < play),
            "cursor {cursor}: {}",
            trace(&turn)
        );
    }
}

/// What Laser Drill's scenes hold beside it: other cards, and `dead` priced-out ones.
const LASER_HANDS: [(&[&str], usize); 3] = [(&[], 2), (&[], 5), (&[TIMMY], 2)];

#[test]
fn laser_drill_is_played_on_an_open_backrow_on_either_tier() {
    for tier in tiers() {
        for (beside, dead) in LASER_HANDS {
            let s = scene(LASER_DRILL, tier, json!([]), beside, dead, json!(DECK));
            assert_eq!(
                ai_plays(&s, LASER_DRILL),
                PLAYED,
                "{tier:?}, beside {beside:?}, dead {dead}"
            );
        }
    }
}

#[test]
fn a_radiant_laser_drill_is_played_on_an_open_backrow_on_either_tier() {
    for tier in tiers() {
        for (beside, dead) in LASER_HANDS {
            let s = scene(radiant(LASER_DRILL), tier, json!([]), beside, dead, json!(DECK));
            assert!(s.card(LASER_DRILL).radiant);
            assert_eq!(
                ai_plays(&s, LASER_DRILL),
                PLAYED,
                "{tier:?}, beside {beside:?}, dead {dead}"
            );
        }
    }
}

/// Doomsayer is held while a Unit worth more than its free Terminus card (R9981000) stands for it to exile.
#[test]
fn doomsayer_is_played_on_a_poor_board_and_held_over_a_unit_worth_more() {
    for tier in tiers() {
        for (field, beside, kept) in [
            (json!([]), &[][..], PLAYED),
            (json!([]), &[TIMMY][..], PLAYED),
            (json!([VANILLA]), &[][..], PLAYED),
            (json!([THE_ROCK]), &[][..], HELD),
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

/// Both faces of `card`, as `scene` takes them.
fn faces(card: &str) -> [Value; 2] {
    [json!(card), radiant(card)]
}

/// The seat gives nothing away and takes a full hand at a discount.
#[test]
fn ego_death_is_played_on_a_thin_hand_against_a_full_one_on_either_tier() {
    let full = [TIMMY; HAND_CAP as usize];
    for tier in tiers() {
        for face in faces(EGO_DEATH) {
            let foe = (&full[..], &[][..]);
            let s = scene_against(face.clone(), tier, json!([VANILLA]), &[], 0, json!(DECK), foe);
            assert_eq!(ai_plays(&s, EGO_DEATH), PLAYED, "{tier:?}, {face}");
        }
    }
}

#[test]
fn ego_death_is_held_on_a_full_hand_against_a_thin_one_on_either_tier() {
    let beside = [TIMMY; HAND_CAP as usize - 1];
    for tier in tiers() {
        for face in faces(EGO_DEATH) {
            let foe = (&[TIMMY][..], &[][..]);
            let s = scene_against(face.clone(), tier, json!([VANILLA]), &beside, 0, json!(DECK), foe);
            assert_eq!(ai_plays(&s, EGO_DEATH), HELD, "{tier:?}, {face}");
        }
    }
}

/// R9131020: a dead Tradable card while the enemy shows no Field Spell or Field Trap.
#[test]
fn alternate_fate_is_traded_while_the_enemy_shows_no_field_card() {
    for tier in tiers() {
        for face in faces(ALTERNATE_FATE) {
            let s = scene(face.clone(), tier, json!([VANILLA]), &[TIMMY], 2, json!(DECK));
            assert_eq!(ai_plays(&s, ALTERNATE_FATE), TRADED, "{tier:?}, {face}");
        }
    }
}

/// The card's best case: the enemy's five zones are full, so only the seat gains Wells.
#[test]
fn alternate_fate_is_played_beside_a_full_enemy_backrow() {
    let backrow = [FIELD_SPELL, TRAP, TRAP, TRAP, TRAP];
    for tier in tiers() {
        for face in faces(ALTERNATE_FATE) {
            let foe = (&[TIMMY][..], &backrow[..]);
            let s = scene_against(
                face.clone(),
                tier,
                json!([VANILLA]),
                &[TIMMY],
                2,
                json!(DECK),
                foe,
            );
            assert_eq!(ai_plays(&s, ALTERNATE_FATE), PLAYED, "{tier:?}, {face}");
        }
    }
}
