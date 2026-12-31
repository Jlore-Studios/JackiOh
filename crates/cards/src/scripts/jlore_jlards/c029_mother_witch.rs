//! SPEC §8.20 JJ #29 Mother Witch.
//! The enemy's hand is the one drawn for their next turn (§19.1), so the card is lost before it is played, and for
//! good: a transformed card is a Cursed Pig (JJ #13) wherever it goes.

use jackioh_engine::prelude::*;
use jackioh_engine::query::zone_cards;
use jackioh_engine::zones::OffFieldZone;

pub const ID: &str = "jlorejlards-029";
const CURSED_PIG: &str = "jlorejlards-013";

fn hand_to_pigs(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let hand: Vec<String> = zone_cards(ctx.state, opponent_of(ctx.controller), OffFieldZone::Hand)
        .iter()
        .map(|card| card.id.clone())
        .collect();
    let count = usize::try_from(param(&*ctx, "cards")).unwrap_or_default();
    let turned = ctx.rng.shuffle(&hand).into_iter().take(count);
    turned.map(|id| transform(json_as(json!({ "instanceId": id, "defId": CURSED_PIG })))).collect()
}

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
    let base = Script {
        cry: Some(hook(|ctx| {
            let mut effects = hand_to_pigs(ctx);
            effects.push(cursed_pigs(ctx));
            effects
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::{CURSED_PIG, ID};
    use crate::testing::*;

    const CARD: &str = "stand-in (1) 1/1";

    /// The Cursed Pigs in the enemy's hand of three and in their graveyard once this is played.
    fn pigs_after(radiant: bool) -> (usize, usize) {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "mana": 10 },
            "p2": { "hand": [CARD, CARD, CARD] },
        }));
        s.jlards().play(ID, json!({ "zone": 1 }));
        assert_eq!(s.hand("p2").len(), 3);
        let pigs = |cards: Vec<CardInstance>| cards.iter().filter(|card| card.def_id == CURSED_PIG).count();
        (pigs(s.hand("p2")), pigs(s.pile("p2", "graveyard")))
    }

    #[test]
    fn base_turns_a_hand_card_into_a_pig_and_adds_two() {
        assert_eq!(pigs_after(false), (1, 2));
    }

    #[test]
    fn radiant_turns_two_and_adds_four() {
        assert_eq!(pigs_after(true), (2, 4));
    }

    #[test]
    fn an_empty_hand_leaves_the_pigs_for_the_graveyard() {
        let mut s = scenario(json!({ "p1": { "hand": [ID], "mana": 10 }, "p2": { "hand": [] } }));
        s.jlards().play(ID, json!({ "zone": 1 }));
        assert_eq!(s.pile("p2", "graveyard").len(), 2);
    }
}
