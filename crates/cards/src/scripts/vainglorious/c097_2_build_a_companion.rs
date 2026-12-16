//! SPEC §8.16 VG #97.2 build-a-companion (R5865100, R7758000, R7782005; §6.3, R77, R352, R380, R387, R5238000).
//! Activate, once a turn: two chained Discovers of non-token Humans at or under the declared `humanCost` (R65)
//! (Radiant: going in Radiant, R469), fused into one hand card at (0) (R352's free price) with Temporary 1
//! (`fuse_cards`' `temporaryCount`, R7782005).

use jackioh_engine::effects::{chosen_options, discover_from_catalog, fuse_cards};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-097-2";

const PICKS: usize = 2;
const PICKED: &str = "picked";
const PICKS_KEY: &str = "picks";
/// "Temporary 1".
const TEMPORARY: i32 = 1;

fn discover(ctx: &EffectContext<'_>, radiant: bool, picks: &[String]) -> Effect {
    discover_from_catalog(json_as(json!({
        "step": PICKED,
        "query": { "tags": ["Human"], "type": "Unit", "costRange": { "max": param(ctx, "humanCost") } },
        "prompt": if radiant { "Discover a Radiant Human Unit" } else { "Discover a Human Unit" },
        "data": { PICKS_KEY: picks },
    })))
}

fn picked(ctx: &mut EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    let Some(pick) = chosen_options(ctx).into_iter().next() else {
        return vec![];
    };
    let mut picks: Vec<String> = ctx
        .data
        .get(PICKS_KEY)
        .and_then(Value::as_array)
        .map(|stored| stored.iter().filter_map(|id| id.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    picks.push(pick);
    if picks.len() < PICKS {
        return vec![discover(ctx, radiant, &picks)];
    }
    let mut args = json!({ "defIds": picks, "toHand": "self", "temporaryCount": TEMPORARY });
    if radiant {
        args["radiantIngredients"] = json!(true);
        args["radiant"] = json!(true);
    }
    vec![fuse_cards(json_as(args))]
}

fn face(radiant: bool) -> Script {
    Script {
        activations: vec![ActivationDecl {
            id: "buildACompanion".to_string(),
            label: if radiant { "Discover two Radiant Humans and fuse them" } else { "Discover two Humans and fuse them" }
                .to_string(),
            uses: ActivationUses::Count(1),
            cost: None,
            targets: vec![],
            modes: vec![],
            can_activate: None,
            has: None,
            run: hook(move |ctx| vec![discover(ctx, radiant, &[])]),
        }],
        resume: IndexMap::from([(PICKED, hook(move |ctx| picked(ctx, radiant)))]),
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
    use crate::testing::*;

    use super::{ID, TEMPORARY};

    fn built(radiant: bool) -> (Scenario, CardInstance) {
        let _preview = preview_sets(&[SetName::Vainglorious]);
        let mut s = scenario(json!({
            "p1": { "backrow": [{ "def": ID, "radiant": radiant }], "mana": 10, "library": filler(4) },
            "p2": { "library": filler(4) },
        }));
        s.activate(ID, json!({ "ability": "buildACompanion" }));
        for _ in 0..2 {
            let offered = s.prompt_modes();
            let first = nonempty(offered, "a Human offered").remove(0);
            let def = card_def(&first);
            assert!(def.tags.contains(&Tag::Human) && def.type_ == CardType::Unit && crate::query::query_cost(&def) <= 1, "{first}");
            s.answer(pick::mode(&first));
        }
        let hand = s.hand(P1);
        assert_eq!(hand.len(), 1, "one fused card");
        let fused = hand[0].clone();
        (s, fused)
    }

    fn fuses_two_humans_at_0_with_temporary_1(radiant: bool) {
        let (s, fused) = built(radiant);
        assert_eq!(jackioh_engine::mana::effective_cost(s.state(), &fused, Default::default()), 0);
        assert_eq!(fused.temporary, Some(TEMPORARY));
        assert!(fused.granted_keywords.contains(&Keyword::Temporary { n: Some(TEMPORARY) }));
        assert_eq!(fused.radiant, radiant);
    }

    mod base {
        use super::*;

        /// R7782005: two Discovered Humans, fused, at (0), with Temporary 1.
        #[test]
        fn r7782005_activate_fuses_two_discovered_humans_at_0_with_temporary_1() {
            fuses_two_humans_at_0_with_temporary_1(false);
        }

        #[test]
        fn r7782005_once_a_turn() {
            let (s, _) = built(false);
            let card = s.card(ID).id.clone();
            assert!(s.activations_of(&card).is_empty(), "spent this turn");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7782005_radiant_fuses_two_humans_at_0_with_temporary_1() {
            fuses_two_humans_at_0_with_temporary_1(true);
        }
    }
}
