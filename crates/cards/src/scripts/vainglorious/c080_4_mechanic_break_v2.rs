//! SPEC §8.16 VG #80.4 Mechanic Break mk2 (R5865100, R5865304, R5237006, R1840005, R5113001, R81, R90, R5865963,
//! Also R8566010.
//! R5865964, R5865965, R5865216, R4079000).
//! A Spell token of #80.1 printing four effects: (0) a Unit becomes a Field Spell, Animated on your turn; (1) a
//! Unit gains "End of turn: double this one's Attack and Health" (R5237006, lost leaving the field, R78, capped
//! R4079000); (2) a Unit gains Immune to Spells, Indestructible and Evasive (R5113001); (3) gain 200 credits
//! (R1840005). A Unit is its controller's (R5865963), picked as it resolves, declared with the Radiant mode (R81,
//! R90).
//! (0) is A16's `become_animated_field_spell` (R5865216, R5865965); the stamp (R5865304), an unstamped draw
//! (R5865964) and the Radiant modes reach all four.

use jackioh_engine::effects::{GainMarketCreditsArgs, gain_market_credits};
use jackioh_engine::items::become_animated_field_spell;
use jackioh_engine::prelude::*;

use super::c080_3_mechanic_break_v1::{chosen_effect, fixed_effect};

pub const ID: &str = "vainglorious-080-4";

/// The printed effects, in order.
const PRINTED: [&str; 4] = [
    "Transform a Unit into an Animated Field Spell",
    "End of turn: Double Attack and Health",
    "Immune to Spells, Indestructible and Evasive",
    "Gain Credits",
];

/// R5865965: every printed effect, by index into `PRINTED`; the stamp is an index into this.
pub(crate) const BUILT: [usize; 4] = [0, 1, 2, 3];

/// The Radiant face's modes: the effects' captions.
const MODES: [&str; 4] = PRINTED;

const UNIT_STEP: &str = "unit";
const GRANT_KEY: &str = "doubleAtEndOfTurn";

fn double_up(target: TargetSpec, radiant: bool) -> Effect {
    let mut grant: GrantAbilityArgs = json_as(json!({ "grant": format!("{ID}#{GRANT_KEY}"), "radiant": radiant }));
    grant.target.target = Some(target);
    grant.on = Some(GrantOn::EndOfTurn);
    grant_ability(grant)
}

/// R5113001: the three at once, so Immune to Spells, given, turns none of the others away.
fn hardened(target: &TargetSpec) -> Vec<Effect> {
    vec![grant_keywords(GrantKeywordsArgs {
        target: target.clone(),
        keywords: vec![Keyword::ImmuneToSpells, Keyword::Indestructible, Keyword::Evasive],
    })]
}

fn on_unit(printed: usize, target: TargetSpec, radiant: bool) -> Vec<Effect> {
    match printed {
        0 => vec![become_animated_field_spell(target)],
        1 => vec![double_up(target, radiant)],
        2 => hardened(&target),
        _ => vec![],
    }
}

fn effect(ctx: &EffectContext<'_>, printed: usize, declared_unit: bool, radiant: bool) -> Vec<Effect> {
    match printed {
        0..=2 if declared_unit => on_unit(printed, TargetSpec::Chosen { index: None }, radiant),
        0..=2 => vec![choose_target(json_as(json!({
            "step": UNIT_STEP,
            "prompt": PRINTED[printed],
            "scope": { "side": "ally", "of": ["unit"] },
            "data": { "printed": printed },
        })))],
        3 => vec![gain_market_credits(GainMarketCreditsArgs {
            amount: param(ctx, "credits"),
            player: None,
        })],
        _ => vec![],
    }
}

/// The granted End of turn: the holder's Attack and Health doubled, capped like every doubling (R4079000).
fn double_hook() -> Hook {
    hook(|_ctx| vec![double_stats(DoubleStatsArgs { target: TargetSpec::SelfCard })])
}

fn face(radiant: bool) -> Script {
    let resume = IndexMap::from([(
        UNIT_STEP,
        hook(move |ctx| {
            let printed = ctx
                .data
                .get("printed")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            on_unit(printed, TargetSpec::Chosen { index: None }, radiant)
        }),
    )]);
    let grants = IndexMap::from([(GRANT_KEY, double_hook())]);
    if !radiant {
        return Script {
            cry: Some(hook(|ctx| {
                let printed = BUILT[fixed_effect(ctx, BUILT.len())];
                effect(ctx, printed, false, false)
            })),
            resume,
            grants,
            ..Script::default()
        };
    }
    let mut unit = TargetDecl::target(1, 1, json!({ "side": "ally", "of": ["unit"] }));
    unit.aim = Some(TargetAim::Help);
    unit.for_modes = Some(vec![MODES[0].to_string(), MODES[1].to_string(), MODES[2].to_string()]);
    Script {
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: MODES.iter().map(|mode| (*mode).to_string()).collect(),
        }],
        targets: vec![unit],
        cry: Some(hook(|ctx| match chosen_effect(ctx, &MODES) {
            Some(index) => effect(ctx, BUILT[index], true, true),
            None => vec![],
        })),
        resume,
        grants,
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::c080_3_mechanic_break_v1::EFFECT_KEY;
    use crate::testing::*;

    const PAWN: &str = "stand-in (1) 3/4";

    fn board(card: Value, seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [card, FILLER], "field": [PAWN], "mana": 10 },
            "p2": { "hand": [FILLER] },
        }))
    }

    fn stamped(built: i32, seed: &str) -> Scenario {
        let mut s = board(json!(ID), seed);
        let id = s.card(ID).id.clone();
        s.card_mut(&id).stamped = Some(IndexMap::from([(EFFECT_KEY.to_string(), built)]));
        s
    }

    fn pawn(s: &Scenario) -> String {
        s.unit_at(P1, 1).id
    }

    fn doubles_at_end_of_turn(s: &mut Scenario) {
        let id = pawn(s);
        s.end_turn();
        let view = unit_view(s.state(), s.card(&id));
        assert_eq!((view.attack, view.health), (6, 8));
    }

    fn hardened(s: &Scenario) {
        let keywords = unit_view(s.state(), s.card(pawn(s))).keywords;
        for kind in [KeywordKind::ImmuneToSpells, KeywordKind::Indestructible, KeywordKind::Evasive] {
            assert!(keywords.iter().any(|keyword| keyword.kind() == kind), "{kind:?}");
        }
    }

    /// R5865216: made a Field Spell with Animated on your turn.
    fn animated(s: &Scenario, id: &str) {
        let card = s.card(id);
        assert_eq!(card.became, Some(CardType::FieldSpell));
        assert!(unit_view(s.state(), card).keywords.contains(&Keyword::AnimatedOnYourTurn));
    }

    fn credits(s: &Scenario) -> i32 {
        jackioh_engine::query::market_credits_of(s.state(), P1)
    }

    mod base {
        use super::*;

        #[test]
        fn r5865965_effect_0_makes_the_unit_an_animated_field_spell() {
            let mut s = stamped(0, "vg-080-4-animate");
            s.play(ID, json!({}));
            let id = pawn(&s);
            s.answer(pick::id(&id));
            animated(&s, &id);
        }

        #[test]
        fn its_double_effect_doubles_the_unit_at_end_of_turn() {
            let mut s = stamped(1, "vg-080-4-double");
            s.play(ID, json!({}));
            let id = pawn(&s);
            s.answer(pick::id(&id));
            doubles_at_end_of_turn(&mut s);
        }

        /// R4079000: the granted doubling stops at `MULTIPLIED_STAT_CAP`.
        #[test]
        fn r4079000_the_granted_doubling_stops_at_the_cap() {
            let mut s = scenario(json!({
                "seed": "vg-080-4-cap",
                "p1": { "hand": [ID, FILLER], "field": ["stand-in (1) 600/700"], "mana": 10 },
                "p2": { "hand": [FILLER] },
            }));
            let id = s.card(ID).id.clone();
            s.card_mut(&id).stamped = Some(IndexMap::from([(EFFECT_KEY.to_string(), 1)]));
            s.play(ID, json!({}));
            let big = pawn(&s);
            s.answer(pick::id(&big));
            s.end_turn();
            let view = unit_view(s.state(), s.card(&big));
            let cap = jackioh_engine::config::MULTIPLIED_STAT_CAP;
            assert_eq!((view.attack, view.health), (cap, cap));
        }

        #[test]
        fn its_keyword_effect_gives_the_three_keywords() {
            let mut s = stamped(2, "vg-080-4-keywords");
            s.play(ID, json!({}));
            let id = pawn(&s);
            s.answer(pick::id(&id));
            hardened(&s);
        }

        #[test]
        fn its_credits_effect_gains_200_credits() {
            let mut s = stamped(3, "vg-080-4-credits");
            let before = credits(&s);
            s.play(ID, json!({}));
            assert_eq!(credits(&s), before + 200);
        }
    }

    mod radiant {
        use super::*;

        fn radiant_board(seed: &str) -> Scenario {
            board(json!({ "def": ID, "radiant": true }), seed)
        }

        #[test]
        fn r5865965_the_chosen_unit_becomes_an_animated_field_spell() {
            let mut s = radiant_board("vg-080-4-ranimate");
            let id = pawn(&s);
            s.play(ID, json!({ "modes": [MODES[0]], "targets": pick::id(&id) }));
            animated(&s, &id);
        }

        #[test]
        fn the_chosen_double_effect_doubles_the_unit() {
            let mut s = radiant_board("vg-080-4-rdouble");
            let id = pawn(&s);
            s.play(ID, json!({ "modes": [MODES[1]], "targets": pick::id(&id) }));
            doubles_at_end_of_turn(&mut s);
        }

        #[test]
        fn the_chosen_keywords_are_given() {
            let mut s = radiant_board("vg-080-4-rkeywords");
            let id = pawn(&s);
            s.play(ID, json!({ "modes": [MODES[2]], "targets": pick::id(&id) }));
            hardened(&s);
        }

        #[test]
        fn the_chosen_credits_are_gained() {
            let mut s = radiant_board("vg-080-4-rcredits");
            let before = credits(&s);
            s.play(ID, json!({ "modes": [MODES[3]] }));
            assert_eq!(credits(&s), before + 200);
        }
    }
}
