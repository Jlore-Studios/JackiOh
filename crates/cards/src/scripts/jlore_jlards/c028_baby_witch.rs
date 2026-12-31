//! SPEC §8.20 JJ #28 Baby Witch.
//! The Pigs (JJ #13) are the enemy's cards, so they come around with their deck (§19.1, R10370002).

use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-028";
const CURSED_PIG: &str = "jlorejlards-013";

/// Each Pig is the enemy's from then on (R10370002).
fn cursed_pigs(ctx: &EffectContext<'_>) -> Effect {
    let gained = GainCardArgs {
        def_id: CURSED_PIG.to_string(),
        player: Some(PlayerSpec::Enemy),
        ..GainCardArgs::default()
    };
    gain_cards(param(ctx, "copies"), gained)
}

pub fn script() -> CardScripts {
    let base = Script { cry: Some(hook(|ctx| vec![cursed_pigs(ctx)])), ..Script::default() };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::{CURSED_PIG, ID};
    use crate::testing::*;

    /// The Cursed Pigs in the enemy's graveyard once this is played.
    fn pigs_after(radiant: bool) -> usize {
        let mut s = scenario(json!({ "p1": { "hand": [{ "def": ID, "radiant": radiant }] } }));
        s.jlards().play(ID, json!({ "zone": 1 }));
        s.pile("p2", "graveyard").iter().filter(|card| card.def_id == CURSED_PIG).count()
    }

    #[test]
    fn base_puts_a_cursed_pig_in_the_enemys_graveyard() {
        assert_eq!(pigs_after(false), 1);
    }

    #[test]
    fn radiant_puts_two() {
        assert_eq!(pigs_after(true), 2);
    }

    #[test]
    fn the_pig_comes_around_in_the_enemys_deck_and_takes_their_valor() {
        let mut s = scenario(json!({
            "p1": { "hand": [ID, FILLER] },
            "p2": { "library": [FILLER, FILLER, FILLER, FILLER] },
        }));
        s.jlards().set_valor(PlayerId::P2, 5, 0).play(ID, json!({ "zone": 1 }));
        // The enemy's library has one card too few for their next hand, so their graveyard comes round.
        s.end_turn().end_turn();
        assert_eq!(jackioh_engine::jlards::valor_of(s.state(), PlayerId::P2), 4);
    }
}
