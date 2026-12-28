//! SPEC §8.16 VG #97.2 Mimicked Deathstalker (R5865100, R7758000, R7782005, R9652008; §6.3, R59, R77, R352, R380, R387,
//! R5238000, R346).
//! A Field Spell token of #81. Cry: the declared `damage` to each enemy Unit, with Pierce (`damage_all`).
//! Activate, once a turn: two chained Discovers of non-token Humans at or under the declared `humanCost` (R65)
//! (Radiant: going in Radiant, R469), fused into one hand card at (0) (R352's free price) with Temporary 1
//! (`fuse_cards`' `temporaryCount`, R7782005).
//! Until issue #9652 this id was build-a-companion, the Activate alone (`script_before_9652`, R767000).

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
        "radiant": radiant,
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
    let mut args = json!({ "defIds": picks, "toHand": "self", "temporaryCount": param_or(&*ctx, "temporary", TEMPORARY) });
    if radiant {
        args["radiantIngredients"] = json!(true);
        args["radiant"] = json!(true);
    }
    vec![fuse_cards(json_as(args))]
}

fn companion(radiant: bool) -> Script {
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

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(|ctx| {
            vec![damage_all(json_as(json!({
                "amount": param(&*ctx, "damage"),
                "side": "enemy",
                "heroes": false,
                "ignoreArmor": true,
            })))]
        })),
        ..companion(radiant)
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

/// R767000: build-a-companion.
pub fn script_before_9652() -> CardScripts {
    CardScripts {
        base: companion(false),
        radiant: companion(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ID, TEMPORARY};

    fn built(radiant: bool) -> (Scenario, CardInstance) {
        let mut s = scenario(json!({
            "p1": { "backrow": [{ "def": ID, "radiant": radiant }], "mana": 10, "library": filler(4) },
            "p2": { "library": filler(4) },
        }));
        // A fused Unit with nothing to Tribute leaves no play, which would end the turn (R380).
        s.state_mut().players.p1.auto_end_turn = Some(false);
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

    /// An Armor 3 Unit takes it whole; its caster's own Units and the enemy hero take none.
    fn hits_every_enemy_unit(radiant: bool, amount: i32) {
        const ARMORED: &str = "stand-in (1) 0/9 Armor 3";
        const PLAIN: &str = "stand-in (1) 0/8";
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "field": [PLAIN], "mana": 10, "library": filler(4) },
            "p2": { "field": [ARMORED, PLAIN], "library": filler(4) },
        }));
        let health = s.state().players.p2.hero.health;
        s.play(ID, json!({}));
        assert_eq!((s.unit_at(P2, 1).damage, s.unit_at(P2, 2).damage), (amount, amount));
        assert_eq!(s.unit_at(P1, 1).damage, 0);
        assert_eq!(s.state().players.p2.hero.health, health);
    }

    mod base {
        use super::*;

        #[test]
        fn r9652008_its_cry_deals_2_with_pierce_to_each_enemy_unit() {
            hits_every_enemy_unit(false, 2);
        }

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
        fn r9652008_its_cry_deals_4() {
            hits_every_enemy_unit(true, 4);
        }

        #[test]
        fn r7782005_radiant_fuses_two_humans_at_0_with_temporary_1() {
            fuses_two_humans_at_0_with_temporary_1(true);
        }
    }
}
