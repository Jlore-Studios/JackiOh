//! SPEC §8.16 VG #82 DC Glitch (R8853000, R456, R1438, R5865305, R5865306, R5865934, R7053001, R8907000).
//! `Rng::lucky_outcome` over `ban`, `nothing`, `immune` (R5865306), Lucky `lucky_on` plus 3 Embiggened
//! (R1438, R5865934): `lose_game` or `make_hero_immune` (R5865305); the base face then ends the turn.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-082";

const EMBIGGENED_LUCKY: i32 = 3;
const IMMUNE_OWN_TURNS: i32 = 2;

const BANNED: usize = 0;
const IMMUNE: usize = 2;

fn face(ends_turn: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let weights = [param(&*ctx, "ban"), param(&*ctx, "nothing"), param(&*ctx, "immune")];
            let turns = param_or(&*ctx, "turns", IMMUNE_OWN_TURNS);
            let own = ctx.self_.as_ref().map_or(0, |card| lucky_on(ctx.state, card));
            let lucky = own + if ctx.embiggened { EMBIGGENED_LUCKY } else { 0 };
            let outcome = ctx.sink.rng.lucky_outcome(&weights, lucky);
            let names = ["Banned for the game", "Nothing", "Immune"];
            let odds = names.iter().zip(weights).map(|(name, weight)| (name.to_string(), name.to_string(), f64::from(weight)));
            let told = report_chance(ChanceRoll::new(names[outcome], lucky, odds.collect()));
            let mut effects = match outcome {
                BANNED => vec![note_failed_roll(), lose_game(json_as(json!({})))],
                IMMUNE => vec![make_hero_immune(json_as(json!({ "ownTurns": turns })))],
                _ => vec![note_failed_roll()],
            };
            effects.insert(0, told);
            if ends_turn {
                effects.push(end_turn(json_as(json!({}))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(true),
        radiant: face(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SPELL: &str = "stand-in (1) Spell";

    #[derive(Debug, PartialEq, Eq, Clone, Copy)]
    enum Outcome {
        Banned,
        Nothing,
        Immune,
    }

    fn glitch(seed: &str, radiant: bool, embiggen: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, SPELL, SPELL], "library": filler(6), "mana": 10 },
            "p2": { "hand": [SPELL], "library": filler(6) },
        }));
        s.play(ID, json!({ "embiggen": embiggen }));
        s
    }

    fn outcome(s: &Scenario) -> Outcome {
        if s.state().result.is_some() {
            return Outcome::Banned;
        }
        let immune = s.state().players[P1]
            .mods
            .iter()
            .any(|modifier| matches!(modifier.kind, ModifierKind::HeroImmune));
        if immune { Outcome::Immune } else { Outcome::Nothing }
    }

    fn seed_for(prefix: &str, radiant: bool, wanted: Outcome) -> String {
        seed_where(prefix, |seed| outcome(&glitch(seed, radiant, false)) == wanted)
    }

    #[test]
    fn both_faces_print_tradable_and_trade_for_a_draw() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": filler(2) },
                "p2": { "hand": [FILLER], "library": filler(2) },
            }));
            let card = s.card(ID).clone();
            assert!(jackioh_engine::is_tradable(s.state(), &card), "radiant {radiant}");
            let mana = s.state().players.p1.mana.current;
            s.trade(&card.id);
            s.expect_events(json!(["traded", "shuffledIn", "drawn"]));
            assert_eq!(s.hand(P1).len(), 2, "radiant {radiant}: one card went in and one came out");
            assert_eq!(s.state().players.p1.mana.current, mana, "radiant {radiant}: at no mana");
        }
    }

    #[test]
    fn declares_its_three_weights() {
        let def = crate::card_def(ID);
        let params = def.params.as_ref().expect("params");
        let weight = |key: &str| {
            let p = params.iter().find(|p| p.key == key).expect(key);
            (p.base, p.radiant)
        };
        assert_eq!(weight("ban"), (10, 4));
        assert_eq!(weight("nothing"), (40, 21));
        assert_eq!(weight("immune"), (50, 75));
    }

    #[test]
    fn r5865305_base_a_ban_loses_the_game_for_its_caster() {
        let seed = seed_for("glitch-ban", false, Outcome::Banned);
        let s = glitch(&seed, false, false);
        let result = must(s.state().result, "the game is over");
        assert_eq!(result.winner, Winner::P2);
    }
    #[test]
    fn r7053001_a_ban_names_dc_glitch_as_the_winners_card() {
        let seed = seed_for("glitch-ban", false, Outcome::Banned);
        let s = glitch(&seed, false, false);
        let result = must(s.state().result, "the game is over");
        assert_eq!(result.reason, GameOverReason::WonByEffect);
        let won_by = s.events().iter().rev().find_map(|event| match event {
            GameEvent::GameOver { won_by, .. } => Some(won_by.clone()),
            _ => None,
        });
        assert_eq!(won_by.flatten().as_deref(), Some(ID), "the opponent's win names DC Glitch");
    }

    #[test]
    fn r5865305_base_immune_holds_through_the_opponents_next_two_turns_and_the_turn_ends() {
        let seed = seed_for("glitch-immune", false, Outcome::Immune);
        let mut s = glitch(&seed, false, false);
        assert_eq!(s.state().active, P2, "the base face ends its caster's turn");
        for _ in 0..3 {
            assert_eq!(outcome(&s), Outcome::Immune);
            s.end_turn();
        }
        assert_eq!(s.state().active, P1);
        s.end_turn();
        assert_eq!(outcome(&s), Outcome::Nothing, "gone after the opponent's second turn");
    }

    #[test]
    fn base_nothing_happens_but_the_turn_ends() {
        let seed = seed_for("glitch-nothing", false, Outcome::Nothing);
        let s = glitch(&seed, false, false);
        assert_eq!(outcome(&s), Outcome::Nothing);
        assert!(s.state().result.is_none());
        assert_eq!(s.state().active, P2);
    }

    #[test]
    fn radiant_rolls_and_ends_no_turn() {
        let seed = seed_for("glitch-radiant", true, Outcome::Immune);
        let s = glitch(&seed, true, false);
        assert_eq!(outcome(&s), Outcome::Immune);
        assert_eq!(s.state().active, P1, "the Radiant face ends no turn");
    }

    #[test]
    fn r5865305_radiant_immune_holds_through_the_opponents_next_two_turns() {
        let seed = seed_for("glitch-radiant", true, Outcome::Immune);
        let mut s = glitch(&seed, true, false);
        for _ in 0..4 {
            assert_eq!(outcome(&s), Outcome::Immune);
            s.end_turn();
        }
        assert_eq!(s.state().active, P1);
        s.end_turn();
        assert_eq!(outcome(&s), Outcome::Nothing, "gone after the opponent's second turn");
    }

    #[test]
    fn r5865934_embiggened_rolls_with_lucky_3_and_never_does_worse() {
        for radiant in [false, true] {
            let mut better = 0;
            for i in 0..SEED_SEARCH_BOUND.min(120) {
                let seed = format!("glitch-lucky-{i}");
                let rank = |o: Outcome| match o {
                    Outcome::Banned => 0,
                    Outcome::Nothing => 1,
                    Outcome::Immune => 2,
                };
                let plain = rank(outcome(&glitch(&seed, radiant, false)));
                let lucky = rank(outcome(&glitch(&seed, radiant, true)));
                assert!(lucky >= plain, "seed {seed}: Lucky never does worse");
                if lucky > plain {
                    better += 1;
                }
            }
            assert!(better > 0, "radiant {radiant}: Lucky 3 does better on some seed");
        }
    }
}
