//! SPEC §8.16 VG #133 Disenchant Button (R5865100, R7758000, R7783003, R7760020, R1840005).
//! A Spell: both lines are its caster's player modifiers for the rest of the game (R7783003), the Credits by
//! the Disenchanted card's printed rarity, read as it resolves and kept in the watch's data.

use jackioh_engine::effects::{
    GainMarketCreditsArgs, WatchDisenchantsArgs, gain_market_credits, watch_disenchants,
};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-133";

/// The step the watch re-enters.
const CREDITS: &str = "credits";

/// The param read for each printed rarity, Common to Mythic.
const RARITY_PARAMS: [(PrintedRarity, &str); 5] = [
    (PrintedRarity::Common, "common"),
    (PrintedRarity::Rare, "rare"),
    (PrintedRarity::Epic, "epic"),
    (PrintedRarity::Legendary, "legendary"),
    (PrintedRarity::Mythic, "mythic"),
];

/// R7783003: the rarity a Disenchanted card pays by: its printed one, a token's `printedRarity`.
fn rarity_of(def: &CardDef) -> Option<PrintedRarity> {
    match def.rarity {
        Rarity::Common => Some(PrintedRarity::Common),
        Rarity::Rare => Some(PrintedRarity::Rare),
        Rarity::Epic => Some(PrintedRarity::Epic),
        Rarity::Legendary => Some(PrintedRarity::Legendary),
        Rarity::Mythic => Some(PrintedRarity::Mythic),
        Rarity::Token => def.printed_rarity,
    }
}

/// The watch's answer: the Credits its data holds for the card's rarity.
fn gain(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let Some(def_id) = ctx.data.get("defId").and_then(Value::as_str) else {
        return Vec::new();
    };
    let Some(rarity) = rarity_of(def_of(Some(&*ctx.state), def_id)) else {
        return Vec::new();
    };
    let Some((_, key)) = RARITY_PARAMS.iter().find(|(each, _)| *each == rarity) else {
        return Vec::new();
    };
    let amount = ctx
        .data
        .get(*key)
        .and_then(Value::as_i64)
        .and_then(|amount| i32::try_from(amount).ok())
        .unwrap_or(0);
    vec![gain_market_credits(GainMarketCreditsArgs {
        amount,
        player: None,
    })]
}

fn face() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let data: IndexMap<String, Value> = RARITY_PARAMS
                .iter()
                .map(|(_, key)| (key.to_string(), json!(param(&*ctx, key))))
                .collect();
            vec![
                add_player_modifier(json_as(json!({
                    "mod": {
                        "expiry": { "until": "never" },
                        "kind": "handHasKeyword",
                        "keyword": { "kind": "Disenchant" },
                    },
                }))),
                watch_disenchants(WatchDisenchantsArgs {
                    step: CREDITS.to_string(),
                    label: "When you Disenchant a card, gain Credits by its rarity".to_string(),
                    data: Some(data),
                }),
            ]
        })),
        resume: IndexMap::from([(CREDITS, hook(gain))]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(),
        radiant: face(),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::query::market_credits_of;

    /// Core #16 Hit Job, a Common.
    const COMMON: &str = HIT_JOB;
    /// Classic+ #38 Solarius, an Epic.
    const EPIC: &str = SOLARIUS;
    /// The Coin, a Spell token.
    const COIN: &str = "core-t-coin";
    /// Core #17 Flood, a Rare.
    const RARE: &str = "core-017";
    /// Core #83 Transmogulate, a Legendary.
    const LEGENDARY: &str = "core-083";
    /// Core #97 Zephrys, a Mythic.
    const MYTHIC: &str = "core-097";

    /// Disenchants the Rare, the Legendary and the Mythic in turn, the Credits after each.
    fn rare_legendary_mythic(radiant: bool) -> Vec<i32> {
        let mut s = button(radiant, json!([RARE, LEGENDARY, MYTHIC]));
        [RARE, LEGENDARY, MYTHIC]
            .into_iter()
            .map(|def| {
                let id = id_of(&s, P1, def);
                s.disenchant(id.as_str());
                market_credits_of(s.state(), P1)
            })
            .collect()
    }

    fn button(radiant: bool, hand: Value) -> Scenario {
        let mut cards = vec![card_spec(ID, radiant)];
        cards.extend(hand.as_array().cloned().unwrap_or_default());
        let mut s = scenario(json!({
            "seed": "vg-133",
            "p1": { "hand": cards, "library": filler(6), "mana": 1 },
            "p2": idle(),
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s.play(ID, json!({}));
        s
    }

    fn id_of(s: &Scenario, player: PlayerId, def: &str) -> String {
        s.hand(player)
            .iter()
            .find(|card| card.def_id == def)
            .map(|card| card.id.clone())
            .unwrap_or_else(|| panic!("{def} in {player:?}'s hand"))
    }

    fn disenchantable(s: &Scenario, player: PlayerId) -> usize {
        legal_actions(s.state(), player)
            .into_iter()
            .filter(|action| matches!(action, ActionBody::Disenchant { .. }))
            .count()
    }

    mod base {
        use super::*;

        #[test]
        fn r7783003_every_card_in_its_casters_hand_has_disenchant_for_the_rest_of_the_game() {
            let mut s = button(false, json!([COMMON, EPIC]));
            assert_eq!(disenchantable(&s, P1), 2);
            s.end_turn();
            assert_eq!(disenchantable(&s, P2), 0, "its caster's hand alone");
            s.end_turn();
            assert_eq!(
                disenchantable(&s, P1),
                s.hand(P1).len(),
                "the card drawn since has it too"
            );
        }

        #[test]
        fn r7783003_a_disenchant_gains_credits_by_rarity() {
            let mut s = button(false, json!([COMMON, EPIC]));
            let common = id_of(&s, P1, COMMON);
            s.disenchant(common.as_str());
            assert_eq!(market_credits_of(s.state(), P1), 5);
            let epic = id_of(&s, P1, EPIC);
            s.disenchant(epic.as_str());
            assert_eq!(market_credits_of(s.state(), P1), 5 + 15);
            s.expect_in_zone(common.as_str(), "graveyard");
        }

        #[test]
        fn r7783003_a_rare_gains_10_a_legendary_20_and_a_mythic_25() {
            assert_eq!(rare_legendary_mythic(false), vec![10, 10 + 20, 10 + 20 + 25]);
        }

        #[test]
        fn r7783003_a_token_pays_by_its_printed_rarity_and_none_pays_nothing() {
            let mut s = button(false, json!([COIN]));
            let coin = id_of(&s, P1, COIN);
            let expected = match card_def(COIN).printed_rarity {
                Some(PrintedRarity::Common) => 5,
                Some(PrintedRarity::Rare) => 10,
                Some(PrintedRarity::Epic) => 15,
                Some(PrintedRarity::Legendary) => 20,
                Some(PrintedRarity::Mythic) => 25,
                None => 0,
            };
            s.disenchant(coin.as_str());
            assert_eq!(market_credits_of(s.state(), P1), expected);
        }

        #[test]
        fn r7783003_a_unit_token_is_never_disenchanted() {
            let s = button(false, json!([RUSH_TOKEN]));
            assert_eq!(disenchantable(&s, P1), 0, "it would cease to exist (R7760021)");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7783003_radiant_doubles_every_rarity() {
            let mut s = button(true, json!([COMMON, EPIC]));
            let common = id_of(&s, P1, COMMON);
            s.disenchant(common.as_str());
            assert_eq!(market_credits_of(s.state(), P1), 10);
            let epic = id_of(&s, P1, EPIC);
            s.disenchant(epic.as_str());
            assert_eq!(market_credits_of(s.state(), P1), 10 + 30);
        }

        #[test]
        fn r7783003_radiant_a_rare_gains_20_a_legendary_40_and_a_mythic_50() {
            assert_eq!(rare_legendary_mythic(true), vec![20, 20 + 40, 20 + 40 + 50]);
        }
    }
}
