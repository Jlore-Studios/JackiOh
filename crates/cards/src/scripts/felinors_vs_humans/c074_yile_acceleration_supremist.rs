//! FvH #74 Yile, Acceleration Supremacist (SPEC §8.14 row 74; R4, R80, R311, R5382015, R1, R172).
//! M #49's Catalyst shape. The Cry `add_to_hand`s FvH #79; a full hand burns it (R4). The Death
//! `shuffle_into`s one FvH #74.1 at a uniformly random place in the deck of the player who controlled it as
//! it died, turned away at the deck cap (R80); its owner's own-library list shows it (R311). Radiant faces
//! pass Radiant.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-074";

const AESTHETIST: &str = "felinorsvshumans-079";
const PRIME: &str = "felinorsvshumans-074-1";

fn yile(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![add_to_hand(json_as(
                json!({ "defId": AESTHETIST, "radiant": radiant }),
            ))]
        })),
        death: Some(hook(move |_ctx| {
            vec![shuffle_into(json_as(json!({
                "defId": PRIME,
                "count": 1,
                "player": "self",
                "radiant": radiant,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: yile(false),
        radiant: yile(true),
    }
}

// FvH #74 Yile, Acceleration Supremacist — SPEC §8.14 row 74.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const KILL: &str = "core-016";

    fn yile_game(radiant: bool, library: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, KILL, FILLER], "library": library, "mana": 10 },
            "p2": { "hand": [FILLER] },
        }))
    }

    fn of_def(cards: Vec<CardInstance>, def_id: &str) -> Vec<CardInstance> {
        cards.into_iter().filter(|card| card.def_id == def_id).collect()
    }

    /// Plays Yile, then destroys it with the removal.
    fn play_and_kill(s: &mut Scenario) {
        s.play(ID, json!({}));
        let yile = s.card(ID).id.clone();
        s.play(KILL, pick::targets(pick::id(&yile)));
        s.expect_in_zone(yile.as_str(), "graveyard");
    }

    /// R172: a Yile p2 stole from p1 dies as p2's, so the Prime goes into p2's deck.
    fn a_stolen_ones_prime_goes_to_the_thief(radiant: bool) {
        let mut s = scenario(json!({
            "p1": { "hand": [KILL, FILLER], "library": [FILLER], "mana": 10 },
            "p2": { "hand": [FILLER], "field": [{ "def": ID, "radiant": radiant }], "library": [FILLER] },
        }));
        let yile = s.unit_at(P2, 1).id;
        s.card_mut(&yile).owner = P1;
        s.play(KILL, pick::targets(pick::id(&yile)));
        assert!(
            of_def(s.pile(P1, "library"), PRIME).is_empty(),
            "radiant {radiant}: none for its owner"
        );
        let primes = nonempty(
            of_def(s.pile(P2, "library"), PRIME),
            "the Prime in the thief's deck",
        );
        assert_eq!(primes.len(), 1);
        assert_eq!(primes[0].radiant, radiant);
    }

    #[test]
    fn r172_a_stolen_ones_prime_goes_into_the_deck_of_the_player_who_controlled_it() {
        a_stolen_ones_prime_goes_to_the_thief(false);
        a_stolen_ones_prime_goes_to_the_thief(true);
    }

    mod base {
        use super::*;

        #[test]
        fn its_cry_adds_a_post_human_aesthetist_to_your_hand() {
            let mut s = yile_game(false, json!([FILLER]));
            s.play(ID, json!({}));
            let added = nonempty(of_def(s.hand(P1), AESTHETIST), "the Aesthetist in hand");
            assert_eq!(added.len(), 1);
            assert!(!added[0].radiant);
        }

        #[test]
        fn its_death_shuffles_a_prime_into_your_deck() {
            let mut s = yile_game(false, json!([FILLER]));
            play_and_kill(&mut s);
            let primes = nonempty(of_def(s.pile(P1, "library"), PRIME), "the Prime in the deck");
            assert_eq!(primes.len(), 1);
            assert!(!primes[0].radiant);
            assert_eq!(s.pile(P1, "library").len(), 2);
        }

        #[test]
        fn a_full_deck_turns_the_prime_away() {
            let full: Vec<&str> = vec![FILLER; LIBRARY_CAP as usize];
            let mut s = yile_game(false, json!(full));
            play_and_kill(&mut s);
            assert!(of_def(s.pile(P1, "library"), PRIME).is_empty());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_cry_adds_a_radiant_post_human_aesthetist() {
            let mut s = yile_game(true, json!([FILLER]));
            s.play(ID, json!({}));
            let added = nonempty(of_def(s.hand(P1), AESTHETIST), "the Aesthetist in hand");
            assert!(added[0].radiant);
        }

        #[test]
        fn its_death_shuffles_a_radiant_prime_into_your_deck() {
            let mut s = yile_game(true, json!([FILLER]));
            play_and_kill(&mut s);
            let primes = nonempty(of_def(s.pile(P1, "library"), PRIME), "the Prime in the deck");
            assert_eq!(primes.len(), 1);
            assert!(primes[0].radiant);
        }
    }
}
