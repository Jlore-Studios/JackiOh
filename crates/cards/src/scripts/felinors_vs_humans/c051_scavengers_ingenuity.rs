//! FvH #51 Scavenger's Ingenuity (SPEC §8.14 row 51, R5382015).
//! One random Felinor-tagged card of the caster's deck, any type (tags now, granted ones counted, R923),
//! picked with the match rng as the list reaches it (R60; a lone one taken without a draw; none, nothing,
//! R129). A real draw (`draw_from_library`): a full hand burns it (R4), cast on draw casts it (R58). Then
//! each Felinor this run drew, now in a hand or on the field, gets `buff` where it landed (R386). The pick
//! is the first part's memo and the buff reads the run's own draws, so a prompt the draw opens resumes over
//! the same card (R113, R136). One script: `param` reads `buff`.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-051";

fn felinor_in_deck(ctx: &mut EffectContext<'_>) -> Vec<String> {
    let felinors: Vec<String> = zone_cards(&*ctx.state, ctx.controller, OffFieldZone::Library)
        .into_iter()
        .filter(|card| tags_of(&*ctx.state, card).contains(&Tag::Felinor))
        .map(|card| card.id)
        .collect();
    if felinors.len() <= 1 {
        return felinors;
    }
    ctx.rng.pick(&felinors).cloned().into_iter().collect()
}

/// R136: each once.
fn drawn_felinors(ctx: &mut EffectContext<'_>) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for event in ctx.events.iter().skip(ctx.events_from) {
        let GameEvent::Drawn { player, instance_id, .. } = event else {
            continue;
        };
        if *player != ctx.controller || ids.contains(instance_id) {
            continue;
        }
        let Some(card) = find_instance(&*ctx.state, instance_id) else {
            continue;
        };
        let landed = matches!(card.zone.z(), ZoneName::Hand | ZoneName::Field);
        if landed && tags_of(&*ctx.state, card).contains(&Tag::Felinor) {
            ids.push(instance_id.clone());
        }
    }
    ids
}

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let amount = param(&*ctx, "buff");
            vec![
                for_each_card(ForEachCardArgs {
                    cards: Arc::new(felinor_in_deck),
                    each: Arc::new(|instance_id: &str| {
                        draw_from_library(json_as(json!({ "instanceId": instance_id })))
                    }),
                }),
                for_each_card(ForEachCardArgs {
                    cards: Arc::new(drawn_felinors),
                    each: Arc::new(move |instance_id: &str| {
                        buff(json_as(json!({
                            "target": { "of": "instance", "instanceId": instance_id },
                            "attack": amount,
                            "health": amount,
                        })))
                    }),
                }),
            ]
        })),
        ..Script::default()
    };
    // The same script: the Radiant face's +9/+9 is its declared `buff`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// Felinor Token: the deck's Felinor.
    const FELINOR: &str = "core-t-felinor";

    fn board(radiant: bool, library: Value) -> Scenario {
        scenario(json!({
            "seed": "scavengers-ingenuity",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": library },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }))
    }

    fn deck_felinor(s: &Scenario) -> String {
        let felinor = s.pile(P1, "library").into_iter().find(|card| card.def_id == FELINOR);
        must(felinor, "a Felinor in p1's deck").id
    }

    fn buffs_of(s: &Scenario, id: &str) -> (i32, i32) {
        let card = s.card(id);
        (card.buffs.attack, card.buffs.health)
    }

    /// R923: a deck Unit granted the Felinor tag is the one drawn, and it takes the buff.
    fn a_granted_felinor_tag_counts(radiant: bool, buff: i32) {
        let mut s = board(radiant, json!([FILLER, VANILLA, FILLER]));
        let granted = must(
            s.pile(P1, "library")
                .into_iter()
                .find(|card| card.def_id == VANILLA),
            "the Unit",
        )
        .id;
        s.card_mut(&granted).granted_tags = Some(vec![Tag::Felinor]);
        s.play(ID, json!({}));
        s.expect_in_zone(&granted, "hand");
        assert_eq!(buffs_of(&s, &granted), (buff, buff));
        assert_eq!(s.last_count("drawn"), 1, "one draw, the granted Felinor's");
    }

    #[test]
    fn r923_a_card_granted_the_felinor_tag_is_drawn_and_buffed() {
        a_granted_felinor_tag_counts(false, 3);
        a_granted_felinor_tag_counts(true, 9);
    }

    mod base {
        use super::*;

        #[test]
        fn draws_the_felinor_from_the_deck_and_gives_it_3_3() {
            let mut s = board(false, json!([FILLER, FELINOR, FILLER]));
            let felinor = deck_felinor(&s);
            s.play(ID, json!({}));
            s.expect_in_zone(&felinor, "hand");
            assert_eq!(buffs_of(&s, &felinor), (3, 3));
            assert_eq!(s.last_count("drawn"), 1, "one draw, the Felinor's");
            assert_eq!(s.pile(P1, "library").len(), 2, "the deck's other cards stay");
        }

        #[test]
        fn r60_of_several_felinors_it_draws_one() {
            let mut s = board(false, json!([FELINOR, FILLER, FELINOR]));
            s.play(ID, json!({}));
            let drawn: Vec<CardInstance> = s.hand(P1).into_iter().filter(|card| card.def_id == FELINOR).collect();
            assert_eq!(drawn.len(), 1, "one Felinor drawn");
            assert_eq!(buffs_of(&s, &drawn[0].id), (3, 3));
            let left = s.pile(P1, "library");
            let still: Vec<&CardInstance> = left.iter().filter(|card| card.def_id == FELINOR).collect();
            assert_eq!(still.len(), 1, "the other stays in the deck");
            assert_eq!(buffs_of(&s, &still[0].id), (0, 0), "unbuffed");
        }

        #[test]
        fn r129_a_deck_with_no_felinor_draws_nothing() {
            let mut s = board(false, json!([FILLER, FILLER]));
            s.play(ID, json!({}));
            assert_eq!(s.last_count("drawn"), 0);
            assert_eq!(s.last_count("buffed"), 0);
            assert_eq!(s.pile(P1, "library").len(), 2);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn draws_the_felinor_from_the_deck_and_gives_it_9_9() {
            let mut s = board(true, json!([FILLER, FELINOR, FILLER]));
            let felinor = deck_felinor(&s);
            s.play(ID, json!({}));
            s.expect_in_zone(&felinor, "hand");
            assert_eq!(buffs_of(&s, &felinor), (9, 9));
        }
    }
}
