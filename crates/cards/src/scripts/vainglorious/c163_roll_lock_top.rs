//! SPEC §8.16 VG #163 Roll Lock: Top (R5865100, R7779000; §6.3, R64, §2.4, R4).
//! `roll_lock` is the five Roll Locks' one script (`query::ROLL_LOCKS`): its Loser and Mobile Loser summoned
//! into R64's leftmost open unit zones, then `units` different ones of its six Units at random made in hand, a full
//! hand burning the rest (§2.4, R10343010; all six in the text's order in `script_before_10343`, R767000). The
//! Radiant face makes every one Radiant.

use jackioh_engine::prelude::*;

use crate::query::{RollLock, roll_lock, roll_lock_units};

pub const ID: &str = "vainglorious-163";

const LOSER_KEYS: [&str; 2] = ["rollLockLoser", "rollLockMobileLoser"];

/// `cries` triggers its Losers' Cries (R8389005); `every` adds all six Units, not `units` of them (R10343010).
fn roll_lock_face(lock: &'static RollLock, radiant: bool, cries: bool, every: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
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
            if !every {
                effects.push(add_random_from_catalog(json_as(json!({
                    "query": roll_lock_units(lock),
                    "count": param(&*ctx, "units"),
                    "radiant": radiant,
                }))));
                return effects;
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

fn both_faces(id: &str, cries: bool, every: bool) -> CardScripts {
    let lock = roll_lock(id);
    let [base, radiant] = [false, true].map(|radiant| roll_lock_face(lock, radiant, cries, every));
    CardScripts { base, radiant }
}

/// R7779000, R10343010: the Roll Lock `id`'s two faces.
pub(crate) fn roll_lock_scripts(id: &str) -> CardScripts {
    both_faces(id, false, false)
}

pub(crate) fn roll_lock_scripts_with_cries(id: &str) -> CardScripts {
    both_faces(id, true, false)
}

/// R767000: before #10343, all six Units added.
pub(crate) fn roll_lock_scripts_before_10343(id: &str) -> CardScripts {
    both_faces(id, false, true)
}

pub(crate) fn roll_lock_scripts_with_cries_before_10343(id: &str) -> CardScripts {
    both_faces(id, true, true)
}

pub fn script() -> CardScripts {
    roll_lock_scripts(ID)
}

pub fn script_before_10343() -> CardScripts {
    roll_lock_scripts_before_10343(ID)
}

/// R7779000: the five Roll Locks' shared proof, each file's tests calling it with its own id.
#[cfg(test)]
pub(crate) mod proof {
    use crate::query::{RollLock, roll_lock};
    use crate::testing::*;
    use jackioh_engine::CardScripts;

    pub(crate) fn cast(id: &str, radiant: bool, p1: Value) -> Scenario {
        let mut side = merged(json!({ "library": filler(4), "mana": 10 }), p1);
        let mut hand = vec![card_spec(id, radiant), json!(FILLER)];
        hand.extend(side.get("hand").and_then(Value::as_array).cloned().unwrap_or_default());
        side["hand"] = Value::Array(hand);
        let mut s = scenario(json!({ "p1": side, "p2": idle() }));
        s.play(id, json!({}));
        s
    }

    /// R10343010: how many of its six a Roll Lock adds.
    pub(crate) const ADDED: usize = 3;

    /// `cards` are different Units of `lock`'s six.
    pub(crate) fn are_different_ones_of(lock: &RollLock, cards: &[String]) {
        let different: IndexSet<&String> = cards.iter().collect();
        assert_eq!(different.len(), cards.len(), "{cards:?}");
        assert!(cards.iter().all(|id| lock.units.contains(&id.as_str())), "{cards:?}");
    }

    pub(crate) fn the_kept_script_adds_its_six(id: &str, kept: CardScripts) {
        crate::under_kept(id, kept, || {
            let s = cast(id, false, json!({}));
            // Mid Loser's Cry adds its card before them.
            let hand = def_ids(&s.hand(P1));
            assert!(hand.ends_with(&roll_lock(id).units.map(str::to_string)), "{hand:?}");
        });
    }

    pub(crate) fn summons_its_losers_and_adds_three_of_its_six(id: &str, radiant: bool) {
        let lock = roll_lock(id);
        let s = cast(id, radiant, json!({ "field": [VANILLA] }));
        let (loser, mobile) = (s.unit_at(P1, 2), s.unit_at(P1, 3));
        assert_eq!((loser.def_id.as_str(), mobile.def_id.as_str()), (lock.loser, lock.mobile_loser));
        assert_eq!((loser.radiant, mobile.radiant), (radiant, radiant));
        let hand = s.hand(P1);
        assert_eq!(hand.len(), 1 + ADDED);
        are_different_ones_of(lock, &def_ids(&hand[1..]));
        assert!(hand[1..].iter().all(|card| card.radiant == radiant), "every one added Radiant: {radiant}");
        assert!(!hand[0].radiant, "the Stockpile held is untouched");
    }

    pub(crate) fn a_full_hand_burns_the_rest(id: &str, radiant: bool) {
        let lock = roll_lock(id);
        let room = HAND_CAP as usize - 2;
        let s = cast(id, radiant, json!({ "hand": filler(room - 1) }));
        let hand = s.hand(P1);
        assert_eq!(hand.len(), HAND_CAP as usize);
        let mut added = def_ids(&hand[room..]);
        let burned: Vec<String> = def_ids(&s.pile(P1, "graveyard")).into_iter().filter(|card| card != id).collect();
        assert_eq!((added.len(), burned.len()), (2, ADDED - 2), "{burned:?} burned");
        added.extend(burned);
        are_different_ones_of(lock, &added);
    }

    pub(crate) fn a_full_board_summons_nothing(id: &str, radiant: bool) {
        let lock = roll_lock(id);
        let s = cast(id, radiant, json!({ "field": [VANILLA, VANILLA, VANILLA, VANILLA, VANILLA] }));
        assert!((1..=5).all(|lane| s.unit_at(P1, lane).def_id == VANILLA));
        are_different_ones_of(lock, &def_ids(&s.hand(P1)[1..]));
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use super::proof::*;

    #[test]
    fn r767000_r10343010_the_kept_script_adds_all_six() {
        the_kept_script_adds_its_six(ID, super::script_before_10343());
    }

    mod base {
        use super::*;

        #[test]
        fn r7779000_r10343010_summons_its_losers_and_adds_three_of_its_six() {
            summons_its_losers_and_adds_three_of_its_six(ID, false);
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
        fn r7779000_r10343010_summons_its_radiant_losers_and_adds_three_of_its_six_radiant() {
            summons_its_losers_and_adds_three_of_its_six(ID, true);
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
