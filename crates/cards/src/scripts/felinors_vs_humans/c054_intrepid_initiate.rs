//! FvH #54 Intrepid Initiate (SPEC §8.14 row 54; R783005, R70, R78, R5382015).
//! Triggers on its controller's `cardPlayed` of a Spell (`played_type_of`), a cast included (R70): a
//! permanent `buff` of Attack (§10.4 layer 4), then `grant_keyword` Divine Shield, which restores a
//! spent shield (§6.1). Base: once per stay on the field, an instance memory mark that leaving clears
//! (R78); Radiant: every Spell.

use jackioh_engine::prelude::*;

use crate::live_counts::{on_field, once as spent, remembers_true};

pub const ID: &str = "felinorsvshumans-054";

/// The base face's mark: it has answered its first Spell.
const ANSWERED: &str = "firstSpell";

fn spell_by_you(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {
    let GameEvent::CardPlayed { player, .. } = event else {
        return false;
    };
    *player == ctx.controller && played_type_of(&*ctx.state, event) == Some(CardType::Spell)
}

fn answered(ctx: &EffectContext<'_>) -> bool {
    recalled(ctx, ANSWERED) == Some(Value::Bool(true))
}

fn embolden(ctx: &EffectContext<'_>, once: bool) -> Vec<Effect> {
    let mut effects = Vec::new();
    if once {
        effects.push(remember(RememberArgs {
            key: ANSWERED.to_string(),
            value: Value::Bool(true),
        }));
    }
    effects.push(buff(json_as(json!({
        "target": { "of": "self" },
        "attack": param(ctx, "attack"),
    }))));
    effects.push(grant_keyword(GrantKeywordArgs {
        target: TargetSpec::SelfCard,
        keyword: Keyword::DivineShield,
    }));
    effects
}

fn initiate(once: bool) -> Script {
    Script {
        triggers: vec![
            TriggerDef::new("intrepid-initiate", &[GameEventType::CardPlayed], move |ctx, event| {
                if !spell_by_you(ctx, event) || (once && answered(ctx)) {
                    return vec![];
                }
                embolden(ctx, once)
            })
            .with_when(move |ctx, event| spell_by_you(ctx, event) && !(once && answered(ctx))),
        ],
        preview: once.then(|| {
            on_field(|ctx| [spent("The first time you play a Spell", remembers_true(ctx.self_, ANSWERED))])
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: initiate(true),
        radiant: initiate(false),
    }
}

// FvH #54 Intrepid Initiate — SPEC §8.14 row 54.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;


    const SPELL: &str = "stand-in (0) Spell";
    const UNIT: &str = "stand-in (0) 1/1";
    const FLOOD: &str = "core-017"; // Flood: returns the Initiate to its owner's hand.
    /// Recurring Felinor (Classic #47): its Cry casts Ancient Acquisition, a Spell.
    const CASTER: &str = "classic-047";

    /// The Initiate on p1's field, `hand` in p1's hand.
    fn ready(radiant: bool, hand: Value) -> Scenario {
        scenario(json!({
            "p1": { "field": [card_spec(ID, radiant)], "hand": hand },
            "p2": { "hand": [SPELL, FILLER] },
        }))
    }

    fn shielded(s: &Scenario) -> bool {
        s.stats(ID).keywords.iter().any(|keyword| keyword.kind() == KeywordKind::DivineShield)
            && s.card(ID).divine_shield_spent != Some(true)
    }

    /// R70: p1 plays Recurring Felinor (Classic #47), a Unit whose Cry casts Ancient Acquisition, a Spell:
    /// that cast is a Spell played.
    fn a_cast_counts(radiant: bool, attack: i32) {
        let mut s = scenario(json!({
            "p1": {
                "field": [card_spec(ID, radiant)],
                "hand": [CASTER, FILLER],
                "library": filler(3),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": filler(3) },
        }));
        let before = s.stats(ID).attack;
        s.play(CASTER, json!({ "zone": 2 }));
        assert_eq!(s.stats(ID).attack, before + attack, "radiant {radiant}");
        assert!(shielded(&s), "radiant {radiant}");
    }

    #[test]
    fn r70_a_spell_cast_by_a_cry_counts() {
        a_cast_counts(false, 3);
        a_cast_counts(true, 6);
    }

    mod base {
        use super::*;

        #[test]
        fn the_first_spell_you_play_gives_3_attack_and_divine_shield() {
            let mut s = ready(false, json!([SPELL, FILLER]));
            let before = s.stats(ID).attack;
            assert!(!shielded(&s));
            s.play(SPELL, json!({}));
            assert_eq!(s.stats(ID).attack, before + 3);
            assert!(shielded(&s));
        }

        #[test]
        fn a_second_spell_gives_nothing_more() {
            let mut s = ready(false, json!([SPELL, SPELL, FILLER]));
            let before = s.stats(ID).attack;
            s.play(SPELL, json!({}));
            let id = s.card(ID).id.clone();
            must(find_instance_mut(s.state_mut(), &id), "the Initiate").divine_shield_spent = Some(true);
            s.play(SPELL, json!({}));
            assert_eq!(s.stats(ID).attack, before + 3);
            assert!(!shielded(&s), "no second shield");
        }

        #[test]
        fn a_unit_play_gives_nothing() {
            let mut s = ready(false, json!([UNIT, FILLER]));
            let before = s.stats(ID).attack;
            s.play(UNIT, json!({}));
            assert_eq!(s.stats(ID).attack, before);
            assert!(!shielded(&s));
        }

        #[test]
        fn the_opponents_spell_gives_nothing() {
            let mut s = ready(false, json!([FILLER]));
            let before = s.stats(ID).attack;
            s.end_turn();
            s.play(SPELL, json!({}));
            assert_eq!(s.stats(ID).attack, before);
            assert!(!shielded(&s));
        }

        #[test]
        fn r78_its_mark_clears_when_it_leaves_so_played_again_it_answers_a_first_spell_again() {
            let mut s = scenario(json!({
                "p1": { "field": [{ "def": ID }], "hand": [SPELL, FLOOD, SPELL, FILLER], "mana": 10 },
                "p2": { "hand": [SPELL, FILLER] },
            }));
            let initiate = s.card(ID).clone();
            let before = s.stats(ID).attack;
            s.play(SPELL, json!({}));
            assert_eq!(s.stats(ID).attack, before + 3);
            s.play(FLOOD, json!({}));
            s.expect_in_zone(&initiate, "hand");
            s.play(&initiate, json!({}));
            assert!(!shielded(&s));
            s.play(SPELL, json!({}));
            assert_eq!(s.stats(ID).attack, before + 3, "a new stay answers its first Spell");
            assert!(shielded(&s));
        }

        #[test]
        fn the_buff_tunes() {
            let mut s = ready(false, json!([SPELL, FILLER]));
            let before = s.stats(ID).attack;
            set_param(s.card_mut(ID), "attack", 1);
            s.play(SPELL, json!({}));
            assert_eq!(s.stats(ID).attack, before + 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn every_spell_you_play_gives_6_attack_and_divine_shield() {
            let mut s = ready(true, json!([SPELL, SPELL, FILLER]));
            let before = s.stats(ID).attack;
            s.play(SPELL, json!({}));
            assert_eq!(s.stats(ID).attack, before + 6);
            assert!(shielded(&s));
            s.play(SPELL, json!({}));
            assert_eq!(s.stats(ID).attack, before + 12);
        }

        #[test]
        fn a_spent_shield_comes_back_with_the_next_spell() {
            let mut s = ready(true, json!([SPELL, SPELL, FILLER]));
            s.play(SPELL, json!({}));
            let id = s.card(ID).id.clone();
            must(find_instance_mut(s.state_mut(), &id), "the Initiate").divine_shield_spent = Some(true);
            assert!(!shielded(&s));
            s.play(SPELL, json!({}));
            assert!(shielded(&s));
        }

        #[test]
        fn a_unit_play_gives_nothing() {
            let mut s = ready(true, json!([UNIT, FILLER]));
            let before = s.stats(ID).attack;
            s.play(UNIT, json!({}));
            assert_eq!(s.stats(ID).attack, before);
        }
    }
}
