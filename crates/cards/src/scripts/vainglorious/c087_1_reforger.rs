//! SPEC §8.16 VG #87.1 Reforger (R81, R5865307, R5865930).
//! One declared card of its caster's hand (R81), never this one. Base: a `transform` of it into one card
//! drawn by the match rng (R3563000) from `query::shares_a_tag_query`'s pool (R5865307): any one of its
//! tags as it stands, never its own definition, so a card with no tag gets nothing. Radiant: a Discover of
//! three from the same pool (§6.3), the pick transforming it. Either way the new card keeps the old one's
//! face, Radiant or not, and its place in the hand; a card that has left the hand by then is passed by
//! (R5865930).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-087-1";

const REFORGED: &str = "reforger-pick";
/// The resume data's key: the hand card being reforged.
const CARD: &str = "instanceId";

fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl::hand(1, 1, json!({ "of": ["hand"], "excludeSelf": true }))]
}

/// R5865930: the chosen card while it is still in its owner's hand.
fn chosen_in_hand(ctx: &EffectContext<'_>) -> Option<CardInstance> {
    let card = instance_of(ctx, &TargetSpec::Chosen { index: None })?;
    matches!(card.zone, Zone::Hand { .. }).then_some(card)
}

fn reforge(card: &CardInstance, def_id: &str) -> Effect {
    transform(json_as(json!({ "instanceId": card.id, "defId": def_id, "radiant": card.radiant })))
}

fn base() -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(|ctx| {
            let Some(card) = chosen_in_hand(ctx) else {
                return vec![];
            };
            let Some(args) = shares_a_tag_query(ctx.state, &card) else {
                return vec![];
            };
            let pool = crate::query::query_whole(&args);
            let Some(pick) = pick_unique(&mut *ctx.sink.rng, &pool, &mut ctx.draw_tally) else {
                return vec![];
            };
            vec![reforge(&card, &pick.id)]
        })),
        ..Script::default()
    }
}

fn radiant() -> Script {
    let mut resume: IndexMap<&'static str, Hook> = IndexMap::new();
    resume.insert(
        REFORGED,
        hook(|ctx| {
            let Some(picked) = discovered_card(ctx) else {
                return vec![];
            };
            let Some(id) = ctx.data.get(CARD).and_then(Value::as_str) else {
                return vec![];
            };
            let Some(card) = find_instance(ctx.state, id).filter(|card| matches!(card.zone, Zone::Hand { .. })) else {
                return vec![];
            };
            vec![reforge(card, &picked)]
        }),
    );
    Script {
        targets: targets(),
        cry: Some(hook(|ctx| {
            let Some(card) = chosen_in_hand(ctx) else {
                return vec![];
            };
            let Some(args) = shares_a_tag_query(ctx.state, &card) else {
                return vec![];
            };
            vec![discover_from_catalog(json_as(json!({
                "step": REFORGED,
                "query": args,
                "prompt": "Discover a card to reforge it into",
                "data": { CARD: card.id },
            })))]
        })),
        resume,
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: base(),
        radiant: radiant(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SPELL: &str = "stand-in (1) Spell";
    /// VG #31 VG Flare: Item, Consumable-Item.
    const FLARE: &str = "vainglorious-031";

    fn reforger(radiant: bool, kept: Value, seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, kept], "library": filler(6) },
            "p2": { "hand": [SPELL], "library": filler(6) },
        }))
    }

    fn the_other(s: &Scenario) -> CardInstance {
        s.hand(P1).into_iter().find(|card| card.def_id != ID).expect("the reforged card")
    }

    fn shares_a_tag(before: &str, after: &str) -> bool {
        let tags = &crate::card_def(before).tags;
        crate::card_def(after).tags.iter().any(|tag| tags.contains(tag))
    }

    #[test]
    fn declares_no_tuned_numbers() {
        assert!(crate::card_def(ID).params.is_none());
    }

    #[test]
    fn r5865930_base_transforms_the_chosen_card_into_one_that_shares_a_tag_keeping_its_face_and_place() {
        let _open = preview_sets(&[SetName::Vainglorious]);
        for (seed, radiant_card) in [("reforge-a", false), ("reforge-b", true)] {
            let mut s = reforger(false, json!({ "def": FLARE, "radiant": radiant_card }), seed);
            let before = the_other(&s);
            let targets = pick::targets(pick::card(&s, FLARE));
            s.play(ID, targets);
            let hand = s.hand(P1);
            assert_eq!(hand.len(), 1, "the Reforger is spent, the card stays");
            let after = &hand[0];
            assert_ne!(after.def_id, FLARE, "never its own definition");
            assert_ne!(after.id, before.id, "a new card");
            assert!(shares_a_tag(FLARE, &after.def_id), "{} shares a tag with VG Flare", after.def_id);
            assert_eq!(after.radiant, radiant_card, "it keeps its face");
        }
    }

    #[test]
    fn r5865307_a_card_with_no_tag_gets_nothing() {
        let mut s = reforger(false, json!(SPELL), "reforge-none");
        assert!(crate::card_def(SPELL).tags.is_empty());
        let targets = pick::targets(pick::card(&s, SPELL));
        s.play(ID, targets);
        assert_eq!(the_other(&s).def_id, SPELL);
    }

    #[test]
    fn r81_it_cannot_choose_itself() {
        let s = reforger(false, json!(SPELL), "reforge-self");
        let me = s.card(ID).id.clone();
        assert!(s.play_targets(ID).iter().all(|selection| !pick::instance_ids(std::slice::from_ref(selection)).contains(&me)));
    }

    #[test]
    fn r5865307_radiant_discovers_one_that_shares_a_tag_and_transforms_the_card_into_the_pick() {
        let _open = preview_sets(&[SetName::Vainglorious]);
        let mut s = reforger(true, json!({ "def": FLARE, "radiant": true }), "reforge-radiant");
        let targets = pick::targets(pick::card(&s, FLARE));
        s.play(ID, targets);
        let pending = must(s.state().pending.clone(), "an open Discover");
        assert_eq!(pending.kind, PromptKind::Discover);
        let options = pending.options.clone();
        assert!(!options.is_empty() && options.len() <= 3);
        let first = options[0].clone();
        s.answer(pick::mode(&first.key));
        let after = the_other(&s);
        assert_ne!(after.def_id, FLARE);
        assert!(shares_a_tag(FLARE, &after.def_id), "{} shares a tag with VG Flare", after.def_id);
        assert!(after.radiant, "it keeps its Radiant face");
    }
}
