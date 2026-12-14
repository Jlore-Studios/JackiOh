//! SPEC §8.16 VG #82 DC Glitch (R1438, R5865305, R5865306, R5865934).
//! One roll as it resolves, `Rng::lucky_outcome` over the declared `ban`, `nothing` and `immune` weights,
//! listed worst first (R5865306): `ban` is `lose_game` for its caster, `nothing` nothing, `immune`
//! `make_hero_immune` with `ownTurns` 2, so through the opponent's next two turns (R5865305). The roll's Lucky
//! is the card's own (`lucky_on`, R1438: a Minion's Foot's Lucky counts) plus Lucky 3 when it was played
//! Embiggened (R5865934). The base face then ends its caster's turn (`end_turn`, R456): the turn ends once the
//! roll's outcome stands, so a ban ends the game first; the Radiant face ends no turn.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-082";

/// "Embiggened (+3): Lucky 3": the roll's extra Lucky when it was played Embiggened.
const EMBIGGENED_LUCKY: i32 = 3;
/// R5865305: "your opponent's next two turns", counted as the caster's own turns that close them.
const IMMUNE_OWN_TURNS: i32 = 2;

/// The outcomes in `lucky_outcome`'s order, worst first.
const BANNED: usize = 0;
const IMMUNE: usize = 2;

fn face(ends_turn: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let weights = [param(&*ctx, "ban"), param(&*ctx, "nothing"), param(&*ctx, "immune")];
            let own = ctx.self_.as_ref().map_or(0, |card| lucky_on(ctx.state, card));
            let lucky = own + if ctx.embiggened { EMBIGGENED_LUCKY } else { 0 };
            let outcome = ctx.sink.rng.lucky_outcome(&weights, lucky);
            let mut effects = match outcome {
                BANNED => vec![lose_game(json_as(json!({})))],
                IMMUNE => vec![make_hero_immune(json_as(json!({ "ownTurns": IMMUNE_OWN_TURNS })))],
                _ => vec![],
            };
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
        let _open = preview_sets(&[SetName::Vainglorious]);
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
    fn declares_its_three_weights() {
        let def = crate::card_def(ID);
        let params = def.params.as_ref().expect("params");
        let weight = |key: &str| {
            let p = params.iter().find(|p| p.key == key).expect(key);
            (p.base, p.radiant)
        };
        assert_eq!(weight("ban"), (10, 1));
        assert_eq!(weight("nothing"), (40, 24));
        assert_eq!(weight("immune"), (50, 75));
    }

    #[test]
    fn r5865305_base_a_ban_loses_the_game_for_its_caster() {
        let seed = seed_for("glitch-ban", false, Outcome::Banned);
        let s = glitch(&seed, false, false);
        let result = must(s.state().result.clone(), "the game is over");
        assert_eq!(result.winner, Winner::P2);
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
    fn r5865934_embiggened_rolls_with_lucky_3_and_never_does_worse() {
        let mut better = 0;
        for i in 0..SEED_SEARCH_BOUND.min(120) {
            let seed = format!("glitch-lucky-{i}");
            let rank = |o: Outcome| match o {
                Outcome::Banned => 0,
                Outcome::Nothing => 1,
                Outcome::Immune => 2,
            };
            let plain = rank(outcome(&glitch(&seed, false, false)));
            let lucky = rank(outcome(&glitch(&seed, false, true)));
            assert!(lucky >= plain, "seed {seed}: Lucky never does worse");
            if lucky > plain {
                better += 1;
            }
        }
        assert!(better > 0, "Lucky 3 does better on some seed");
    }
}
