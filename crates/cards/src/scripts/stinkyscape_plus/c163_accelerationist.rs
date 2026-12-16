//! SPEC §8.12 S+ #163 Accelerationist (R1420, R3535000, R3542000, R65, R7619003).
//! A self aura (§10.4 layer 5) of the declared `buff` for each mana its controller's plays from a hand were
//! discounted this game (`mana_discounted_this_game`): each play's printed cost (R65) less what it cost,
//! never below 0, a cast or a health-priced play counting nothing. `reads_play_discounts` starts the log
//! once it is anywhere (R7619003), its own play's discount included. It gives nothing at 0.
//! `script_before_7619` keeps the count of evolutions (R767000).
//! Row: R3536004, R3536000, R3536003.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-163";

fn accelerationist() -> Script {
    Script {
        aura: Some(aura_hook(|args| {
            let discounted = mana_discounted_this_game(args.state, args.self_.controller);
            if discounted <= 0 {
                return Vec::new();
            }
            let bonus = discounted.saturating_mul(param(&args, "buff"));
            let id = args.self_.id.clone();
            vec![AuraEntry {
                applies: Box::new(move |card: &CardInstance| card.id == id),
                mod_: StatMod {
                    attack: Some(bonus),
                    max_health: Some(bonus),
                    ..StatMod::default()
                },
            }]
        })),
        static_flags: Some(StaticFlags {
            reads_play_discounts: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // One script: the Radiant face's +2/+2 is its declared `buff`.
    let base = accelerationist();
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

/// R767000: replays before issue #7619, whose script ran an Evolve text.
pub fn script_before_7619() -> CardScripts {
    before_7619::script()
}

mod before_7619 {
    use jackioh_engine::prelude::*;

    fn accelerationist(key: &'static str) -> Script {
        Script {
            aura: Some(aura_hook(move |args| {
                let evolved: i32 = PLAYER_IDS.iter().map(|player| evolutions_of(args.state, *player)).sum();
                if evolved == 0 {
                    return Vec::new();
                }
                let bonus = evolved * param(&args, key);
                let id = args.self_.id.clone();
                vec![AuraEntry {
                    applies: Box::new(move |card: &CardInstance| card.id == id),
                    mod_: StatMod {
                        attack: Some(bonus),
                        max_health: Some(bonus),
                        ..StatMod::default()
                    },
                }]
            })),
            ..Script::default()
        }
    }

    pub fn script() -> CardScripts {
        CardScripts {
            base: accelerationist("buff"),
            radiant: accelerationist("buff2"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// A (3) 3/3 Unit, played at a discount by its `costMod`.
    const THREE: &str = "stand-in (3) 3/3";

    fn board(radiant: bool, field: bool, hand: Value) -> Scenario {
        let mut hand_cards = vec![];
        let mut field_cards = vec![];
        if field {
            field_cards.push(json!(card_spec(ID, radiant)));
        } else {
            hand_cards.push(json!(card_spec(ID, radiant)));
        }
        if let Value::Array(more) = hand {
            hand_cards.extend(more);
        }
        scenario(json!({
            "p1": { "mana": 10, "field": field_cards, "hand": hand_cards, "library": crate::filler(4) },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }))
    }

    /// R7619003: a (3) card played for (1) gives +2/+2; Radiant +4/+4.
    #[test]
    fn r7619003_each_mana_discounted_gives_its_bonus() {
        for (radiant, base, gain) in [(false, 6, 2), (true, 12, 4)] {
            let mut s = board(radiant, true, json!([{ "def": THREE, "costMod": -2 }]));
            let this = s.unit_at(P1, 1);
            s.expect_stats(&this, json!({ "attack": base, "health": base }));
            s.play(THREE, json!({}));
            s.expect_stats(&this, json!({ "attack": base + gain, "health": base + gain }));
            assert_eq!(mana_discounted_this_game(s.state(), P1), 2);
        }
    }

    /// R7619003: a play at full price, or an opponent's discount, gives nothing.
    #[test]
    fn r7619003_full_price_and_the_opponents_discounts_count_nothing() {
        let mut s = scenario(json!({
            "p1": { "mana": 10, "field": [ID], "hand": [THREE], "library": crate::filler(4) },
            "p2": { "mana": 10, "hand": [{ "def": THREE, "costMod": -3 }, FILLER], "library": crate::filler(4) },
        }));
        let this = s.unit_at(P1, 1);
        s.play(THREE, json!({}));
        s.end_turn();
        s.play(THREE, json!({}));
        s.expect_stats(&this, json!({ "attack": 6, "health": 6 }));
        assert_eq!(mana_discounted_this_game(s.state(), P1), 0);
        assert_eq!(mana_discounted_this_game(s.state(), P2), 3);
    }

    /// R7619003: its own play at a discount counts.
    #[test]
    fn r7619003_its_own_discount_counts() {
        let mut s = board(false, false, json!([]));
        s.card_mut(ID).cost_mod = -1;
        s.play(ID, json!({ "zone": 1 }));
        s.expect_stats(ID, json!({ "attack": 7, "health": 7 }));
    }

    /// R7619003, R767000: with no reader anywhere the game logs nothing, so its state is as it was.
    #[test]
    fn r7619003_no_reader_no_log() {
        let mut s = scenario(json!({
            "p1": { "mana": 10, "hand": [{ "def": THREE, "costMod": -2 }], "library": crate::filler(4) },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        s.play(THREE, json!({}));
        assert!(s.state().players.p1.game_log.as_ref().is_none_or(|log| log.mana_discounted.is_none()));
    }

    #[test]
    fn no_discount_no_bonus() {
        let mut s = scenario(json!({ "p1": { "field": [ID] } }));
        let this = s.unit_at(P1, 1);
        s.expect_stats(&this, json!({ "attack": 6, "health": 6 }));
    }
}
