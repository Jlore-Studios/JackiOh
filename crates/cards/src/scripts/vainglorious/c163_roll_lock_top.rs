//! SPEC §8.16 VG #163 Roll Lock: Top (R5865100, R7779000; §6.3, R64, §2.4, R4).
//! `roll_lock` is the five Roll Locks' one script (`query::ROLL_LOCKS`): its Loser and Mobile Loser summoned
//! into R64's leftmost open unit zones, then its six Units made in hand in its text's order, a full hand
//! burning the rest (§2.4). The Radiant face makes every one Radiant.

use jackioh_engine::prelude::*;

use crate::query::{RollLock, roll_lock};

pub const ID: &str = "vainglorious-163";

/// Where each summoned Loser's id is kept, for its Cry (R8389005).
const LOSER_KEYS: [&str; 2] = ["rollLockLoser", "rollLockMobileLoser"];

/// `cries`: whether each Loser summoned then has its Cry triggered (Roll Lock: Mid since issue #8389, R8389005).
fn roll_lock_face(lock: &'static RollLock, radiant: bool, cries: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            let mut effects: Vec<Effect> = [lock.loser, lock.mobile_loser]
                .into_iter()
                .zip(LOSER_KEYS)
                .map(|(def_id, key)| {
                    let mut args = json!({ "defId": def_id, "radiant": radiant });
                    if cries {
                        args["rememberAs"] = json!(key);
                    }
                    summon(json_as(args))
                })
                .collect();
            if cries {
                effects.extend(LOSER_KEYS.into_iter().map(|key| {
                    for_each_card(ForEachCardArgs {
                        cards: Arc::new(move |ctx: &mut EffectContext<'_>| {
                            recalled(ctx, key)
                                .and_then(|id| id.as_str().map(str::to_string))
                                .into_iter()
                                .collect()
                        }),
                        each: Arc::new(|id: &str| trigger_cry(json_as(json!({ "instanceId": id })))),
                    })
                }));
            }
            effects.extend(
                lock.units
                    .into_iter()
                    .map(|def_id| add_to_hand(json_as(json!({ "defId": def_id, "radiant": radiant })))),
            );
            effects
        })),
        ..Script::default()
    }
}

/// R7779000: the Roll Lock `id`'s two faces.
pub(crate) fn roll_lock_scripts(id: &str) -> CardScripts {
    let lock = roll_lock(id);
    CardScripts {
        base: roll_lock_face(lock, false, false),
        radiant: roll_lock_face(lock, true, false),
    }
}

/// R8389005: the Roll Lock `id`'s two faces, each Loser's Cry triggered once it is summoned.
pub(crate) fn roll_lock_scripts_with_cries(id: &str) -> CardScripts {
    let lock = roll_lock(id);
    CardScripts {
        base: roll_lock_face(lock, false, true),
        radiant: roll_lock_face(lock, true, true),
    }
}

pub fn script() -> CardScripts {
    roll_lock_scripts(ID)
}

/// R7779000: the five Roll Locks' shared proof, each file's tests calling it with its own id.
#[cfg(test)]
pub(crate) mod proof {
    use crate::query::roll_lock;
    use crate::testing::*;

    pub(crate) fn cast(id: &str, radiant: bool, p1: Value) -> Scenario {
        let mut side = merged(json!({ "library": filler(4), "mana": 10 }), p1);
        let mut hand = vec![card_spec(id, radiant), json!(FILLER)];
        hand.extend(side.get("hand").and_then(Value::as_array).cloned().unwrap_or_default());
        side["hand"] = Value::Array(hand);
        let mut s = scenario(json!({ "p1": side, "p2": idle() }));
        s.play(id, json!({}));
        s
    }

    pub(crate) fn summons_its_losers_and_adds_its_six(id: &str, radiant: bool) {
        let lock = roll_lock(id);
        let s = cast(id, radiant, json!({ "field": [VANILLA] }));
        let (loser, mobile) = (s.unit_at(P1, 2), s.unit_at(P1, 3));
        assert_eq!((loser.def_id.as_str(), mobile.def_id.as_str()), (lock.loser, lock.mobile_loser));
        assert_eq!((loser.radiant, mobile.radiant), (radiant, radiant));
        let hand = s.hand(P1);
        assert_eq!(def_ids(&hand[1..]), lock.units);
        assert!(hand[1..].iter().all(|card| card.radiant == radiant), "every one added Radiant: {radiant}");
        assert!(!hand[0].radiant, "the Stockpile held is untouched");
    }

    pub(crate) fn a_full_hand_burns_the_rest(id: &str, radiant: bool) {
        let lock = roll_lock(id);
        let room = HAND_CAP as usize - 2;
        let s = cast(id, radiant, json!({ "hand": filler(room - 1) }));
        let hand = s.hand(P1);
        assert_eq!(hand.len(), HAND_CAP as usize);
        assert_eq!(def_ids(&hand[room..]), lock.units[..2]);
        let graveyard = def_ids(&s.pile(P1, "graveyard"));
        for burned in &lock.units[2..] {
            assert!(graveyard.contains(&burned.to_string()), "{burned} burned");
        }
    }

    pub(crate) fn a_full_board_summons_nothing(id: &str, radiant: bool) {
        let lock = roll_lock(id);
        let s = cast(id, radiant, json!({ "field": [VANILLA, VANILLA, VANILLA, VANILLA, VANILLA] }));
        assert!((1..=5).all(|lane| s.unit_at(P1, lane).def_id == VANILLA));
        assert_eq!(def_ids(&s.hand(P1)[1..]), lock.units);
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use super::proof::*;

    mod base {
        use super::*;

        #[test]
        fn r7779000_summons_its_losers_and_adds_its_six() {
            summons_its_losers_and_adds_its_six(ID, false);
        }

        #[test]
        fn r7779000_a_full_hand_burns_the_rest() {
            a_full_hand_burns_the_rest(ID, false);
        }

        #[test]
        fn r7779000_a_full_board_summons_nothing() {
            a_full_board_summons_nothing(ID, false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7779000_summons_its_radiant_losers_and_adds_its_six_radiant() {
            summons_its_losers_and_adds_its_six(ID, true);
        }

        #[test]
        fn r7779000_a_full_hand_burns_the_rest() {
            a_full_hand_burns_the_rest(ID, true);
        }

        #[test]
        fn r7779000_a_full_board_summons_nothing() {
            a_full_board_summons_nothing(ID, true);
        }
    }
}
