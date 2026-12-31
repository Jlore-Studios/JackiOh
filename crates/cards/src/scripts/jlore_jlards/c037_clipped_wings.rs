//! SPEC §8.20 JJ #37 Clipped Wings (R10372000).
//! The mana paid counts, so a Radiant copy's price does, and a discount comes off it.

use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-037";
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
    let trigger =
        TriggerDef::new("clipped-wings", &[GameEventType::Bought], |ctx, _event| vec![cursed_pigs(ctx)])
            .with_when(|ctx, event| {
                let price = param(ctx, "price");
                mana_purchase(ctx.state, event)
                    .is_some_and(|bought| bought.player != ctx.controller && bought.price >= price)
            });
    let base = Script { triggers: vec![trigger], ..Script::default() };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::{CURSED_PIG, ID};
    use crate::testing::*;

    const AT_FIVE: &str = "stand-in (5) 1/1";
    const AT_FOUR: &str = "stand-in (4) 1/1";

    /// The Cursed Pigs in the enemy's graveyard once they buy `ware`.
    fn pigs_after(radiant: bool, ware: &str, bought_radiant: bool) -> usize {
        let mut s = scenario(json!({
            "p1": { "backrow": [{ "def": ID, "radiant": radiant }] },
            "p2": { "mana": 10 },
            "active": "p2",
        }));
        s.jlards().stock(ware, 5).buy(ware, bought_radiant);
        let pigs = s.pile("p2", "graveyard").iter().filter(|card| card.def_id == CURSED_PIG).count();
        assert_eq!(s.backrow("p1", 1).is_none(), pigs > 0, "spent if it answered");
        pigs
    }

    #[test]
    fn base_answers_a_dear_purchase_with_two_pigs() {
        assert_eq!(pigs_after(false, AT_FIVE, false), 2);
        assert_eq!(pigs_after(false, AT_FOUR, false), 0);
    }

    #[test]
    fn radiant_answers_with_four() {
        assert_eq!(pigs_after(true, AT_FIVE, false), 4);
    }

    #[test]
    fn r10372000_the_mana_paid_is_what_counts() {
        assert_eq!(pigs_after(false, AT_FOUR, true), 2, "a Radiant copy at (8)");
    }
}
