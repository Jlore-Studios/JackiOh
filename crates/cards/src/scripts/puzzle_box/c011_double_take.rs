//! SPEC §8.17 PB #11 Double Take (R8363000, R8364005, R30, R70, R3044000).
//! A sourceless this-turn `echoNextSpell` rider, as #79 Twinspell's Activate leaves: the next Spell takes it,
//! a permanent played first does not, and cleanup ends it unused (§2.2). This Spell is resolving as it is
//! made, so it never echoes itself.

use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-011";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            vec![add_player_modifier(json_as(json!({
                "player": "self",
                "mod": {
                    "kind": "echoNextSpell",
                    "amount": param(&*ctx, "echo"),
                    "expiry": { "until": "thisTurn", "turn": ctx.state.turn },
                },
            })))]
        })),
        ..Script::default()
    };
    // The same script: the numbers are catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// PB #4 Mana Key: gains 2 mana each time it resolves.
    const KEY: &str = "puzzlebox-004";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [card_spec(ID, radiant), VANILLA, KEY, { "def": KEY, "tag": "second" }, FILLER],
                "library": crate::filler(2),
                "mana": 3,
            },
            "p2": { "library": crate::filler(2) },
        }))
    }

    fn mana(s: &Scenario) -> i32 {
        s.state().players[P1].mana.current
    }

    #[test]
    fn r8364005_the_next_spell_resolves_twice_and_only_that_one() {
        let mut s = board(false);
        s.play(ID, json!({}));
        let before = mana(&s);
        s.play(KEY, json!({}));
        assert_eq!(mana(&s), before + 4);
        s.play(KEY, json!({}));
        assert_eq!(mana(&s), before + 6);
    }

    #[test]
    fn r8364005_a_unit_played_first_leaves_it_waiting() {
        let mut s = board(false);
        s.play(ID, json!({}));
        s.play(VANILLA, json!({}));
        let before = mana(&s);
        s.play(KEY, json!({}));
        assert_eq!(mana(&s), before + 4);
    }

    #[test]
    fn radiant_the_next_spell_resolves_three_times() {
        let mut s = board(true);
        s.play(ID, json!({}));
        let before = mana(&s);
        s.play(KEY, json!({}));
        assert_eq!(mana(&s), before + 6);
    }
}
