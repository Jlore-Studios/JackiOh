//! SPEC §8.16 VG #80 Yile, Mechanical Anomaly (R5865100, R4, R80, R311, R172, R5865304).
//! FvH #74 Yile's Catalyst shape. The Cry `add_to_hand`s a Mechanic Break mk1 (#80.3); on the base face its
//! effect is fixed at random as it is made (R5865304's `stampRandom`, one of its four), the Radiant face's a
//! Radiant one, which chooses as it is played. A full hand burns it (R4). The Death `shuffle_into`s a Yile,
//! Mechanical Anomaly Prime (#80.1) into the deck of the player who controlled it as it died (R172), turned
//! away at the deck cap (R80); the Radiant face's is Radiant. #80.1 and #80.2 share this builder.

use jackioh_engine::prelude::*;

use super::c080_3_mechanic_break_v1::made_random;

pub const ID: &str = "vainglorious-080";

const BREAK: &str = "vainglorious-080-3";
const PRIME: &str = "vainglorious-080-1";

/// Its four effects (#80.3's `MODES`).
const BREAK_EFFECTS: usize = super::c080_3_mechanic_break_v1::MODES.len();

/// The Yile shape: a Cry adding `break_id` (stamped with one of `effects` on the base face) and, with
/// `prime`, a Death shuffling it in.
pub(crate) fn yile(radiant: bool, break_id: &'static str, effects: usize, prime: Option<&'static str>) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            let mut add: AddToHandArgs = json_as(json!({ "defId": break_id, "radiant": radiant }));
            if !radiant {
                add.stamp_random = Some(made_random(effects));
            }
            vec![add_to_hand(add)]
        })),
        death: prime.map(|prime| {
            hook(move |_ctx| {
                vec![shuffle_into(json_as(json!({
                    "defId": prime,
                    "count": 1,
                    "player": "self",
                    "radiant": radiant,
                })))]
            })
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: yile(false, BREAK, BREAK_EFFECTS, Some(PRIME)),
        radiant: yile(true, BREAK, BREAK_EFFECTS, Some(PRIME)),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use super::super::c080_3_mechanic_break_v1::EFFECT_KEY;
    use crate::testing::*;

    const KILL: &str = "core-016";

    pub(crate) fn of_def(cards: Vec<CardInstance>, def_id: &str) -> Vec<CardInstance> {
        cards.into_iter().filter(|card| card.def_id == def_id).collect()
    }

    /// Plays the Yile `id`, checks the Break it added, then destroys it and returns the deck's Primes.
    pub(crate) fn play_and_kill(
        id: &str,
        radiant: bool,
        break_id: &str,
        effects: i32,
        prime: Option<&str>,
    ) {
        let mut s = scenario(json!({
            "seed": format!("{id}-{radiant}"),
            "p1": { "hand": [{ "def": id, "radiant": radiant }, KILL, FILLER], "library": [FILLER], "mana": 10 },
            "p2": { "hand": [FILLER] },
        }));
        s.play(id, json!({}));
        let added = of_def(s.hand(P1), break_id);
        assert_eq!(added.len(), 1, "{id}: one Break added");
        assert_eq!(added[0].radiant, radiant);
        let printed = stamped_number(&added[0], EFFECT_KEY);
        if radiant {
            assert_eq!(printed, None, "{id}: the Radiant Break chooses as it is played");
        } else {
            assert!(printed.is_some_and(|index| (0..effects).contains(&index)), "{id}: {printed:?}");
        }
        let yile = s.card(id).id.clone();
        s.play(KILL, pick::targets(pick::id(&yile)));
        assert!(active_units_of(s.state(), P1).iter().all(|card| card.id != yile), "{id}: destroyed");
        let primes: Vec<CardInstance> = match prime {
            Some(prime) => of_def(s.pile(P1, "library"), prime),
            None => Vec::new(),
        };
        assert_eq!(primes.len(), usize::from(prime.is_some()), "{id}: the Prime shuffled in");
        assert!(primes.iter().all(|card| card.radiant == radiant));
        assert_eq!(s.pile(P1, "library").len(), 1 + primes.len());
    }

    mod base {
        use super::*;

        #[test]
        fn r5865304_its_cry_adds_a_break_with_one_effect_printed_and_its_death_shuffles_a_prime() {
            play_and_kill(ID, false, BREAK, 4, Some(PRIME));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_cry_adds_a_radiant_break_and_its_death_a_radiant_prime() {
            play_and_kill(ID, true, BREAK, 4, Some(PRIME));
        }
    }
}
