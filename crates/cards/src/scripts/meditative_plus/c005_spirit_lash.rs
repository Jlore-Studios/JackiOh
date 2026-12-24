//! Meditative+ #5 Spirit Lash (SPEC §8.9 row 5, §6.3, R81, R59, R1179000, R85, R346, R386, R767000, R8716002).
//! Flashback is the catalog keyword (§6.1, R783012). From the graveyard it is
//! offered once at both prices (R3138000), each at least (1) there (R4285000); either play spends the
//! Flashback (R783013, R3039001).
//! One `damage_all` over every Unit on both sides (no hero), all hits landing before the state check (R59,
//! R1179000). Embiggened it has the Pierce (R346) and Lifesteal (R85) keywords, as Core #56 has Equip
//! (R8716002); its hits carry both on the effect too, so a repeat with no card left keeps them. Radiant prints Echo 1
//! (`StaticFlags.echo`, §6.2); its repeat is Embiggened if the play was (R81). Damage read via `param` (R386).

use jackioh_engine::effects::damage_all;
use jackioh_engine::prelude::*;

pub const ID: &str = "meditativeplus-005";

/// Pierce and Lifesteal hold only on a card stamped Embiggened, as Core #56's Equip does (R8716002).
fn paid_keywords(args: HookArgs<'_>) -> Vec<Keyword> {
    if args.self_.embiggened == Some(true) { vec![Keyword::Pierce, Keyword::Lifesteal] } else { Vec::new() }
}

pub fn script() -> CardScripts {
    let base = Script {
        conditional_keywords: Some(read_hook(paid_keywords)),
        cry: Some(hook(|ctx| {
            let embiggened = ctx.embiggened;
            vec![damage_all(json_as(json!({
                "amount": param(&*ctx, "damage"),
                "side": "any",
                "lifesteal": embiggened,
                "ignoreArmor": embiggened,
            })))]
        })),
        ..Script::default()
    };

    // The Radiant face adds Echo 1 and keeps the base script (C+ #36.1's shape).
    let radiant = Script {
        static_flags: Some(StaticFlags {
            echo: Some(1),
            ..StaticFlags::default()
        }),
        ..base.clone()
    };

    CardScripts { base, radiant }
}

/// R767000: kept for replays before issue #8716, when the hits alone held Pierce and Lifesteal (R8716002).
pub fn script_before_8716() -> CardScripts {
    let plain = |face: Script| Script {
        conditional_keywords: None,
        ..face
    };
    let CardScripts { base, radiant } = script();
    CardScripts {
        base: plain(base),
        radiant: plain(radiant),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const LASH: &str = "meditativeplus-005";
    const ARMORED: &str = "stand-in (4) 7/7 Armor 7 R14/14 Armor 7, Reborn";
    const SHIELDED: &str = "core-056";
    const BODY: &str = "core-019";

    /// A graveyard play of `id` as `legal_actions` offers it, Embiggened when `embiggen`.
    fn graveyard_play(state: &GameState, id: &str, embiggen: bool, attempt: u32) -> (Option<String>, GameState) {
        let action = json_as::<Action>(json!({
            "type": "play",
            "playerId": "p1",
            "instanceId": id,
            "embiggen": embiggen,
            "nonce": format!("spirit-lash-flashback-{id}-{attempt}"),
        }));
        let result = reduce(state, &action);
        (result.error, result.state)
    }

    fn graveyard_prices(state: &GameState, id: &str) -> Vec<Option<bool>> {
        plays_in(state, P1, id)
            .iter()
            .filter_map(|action| match action {
                ActionBody::Play { embiggen, .. } => Some(*embiggen),
                _ => None,
            })
            .collect()
    }

    fn hits(s: &Scenario) -> Vec<i32> {
        collect_events!(s.events(), GameEvent::Damage { amount, .. } => *amount)
    }

    fn has_keyword(s: &Scenario, card: &str, kind: KeywordKind) -> bool {
        s.stats(card).keywords.iter().any(|keyword| keyword.kind() == kind)
    }

    mod base {
        use super::*;

    /// Both faces print Flashback: the card is played once more from the graveyard at (1) (R4285000),
    /// spending the Flashback (R783013, R3039001).
    #[test]
    fn issue_3138_r3039001_r4285000_it_is_played_from_the_graveyard_once_at_1_on_both_faces() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(LASH, radiant), FILLER], "field": [{ "def": BODY, "lane": 1 }] },
                "p2": { "hand": [FILLER], "field": [{ "def": BODY, "lane": 1 }] },
            }));
            let (own, enemy) = (s.unit(P1, 1).expect("own").id, s.unit(P2, 1).expect("enemy").id);
            s.play(LASH, json!({}));
            let grave = s.pile(P1, "graveyard").into_iter().find(|card| card.def_id == LASH).expect("played");
            assert!(has_keyword(&s, &grave.id, KeywordKind::Flashback), "radiant {radiant}: it prints Flashback");
            let per_play = if radiant { 2 } else { 1 };

            let state = s.state().clone();
            let mana = state.players.p1.mana.current;
            let (error, state) = graveyard_play(&state, &grave.id, false, 1);
            assert!(error.is_none(), "radiant {radiant}: {error:?}");
            assert_eq!(state.players.p1.mana.current, mana - 1, "radiant {radiant}: (1)");
            for id in [&own, &enemy] {
                let unit = find_instance(&state, id).expect("the 9/9");
                assert_eq!(unit.damage, per_play * 2, "radiant {radiant}");
            }
            let spent =
                state.players.p1.graveyard.iter().find(|card| card.id == grave.id).expect("back in the graveyard");
            assert!(!has_flashback(&state, spent), "radiant {radiant}: spent");
            assert_eq!(graveyard_prices(&state, &grave.id), Vec::<Option<bool>>::new(), "radiant {radiant}: no replay");
        }
    }

    /// R3138000: a Flashback play is offered at both prices, (1) (R4285000) and Embiggened (1); the
    /// Embiggened one has Lifesteal and Pierce and spends the Flashback (R783013).
    #[test]
    fn r3138000_a_flashback_of_an_embiggen_card_offers_both_prices_and_either_spends_it() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "health": 20,
                    "hand": [card_spec(LASH, radiant), FILLER],
                    "field": [{ "def": BODY, "lane": 1 }],
                },
                "p2": { "hand": [FILLER], "field": [{ "def": ARMORED, "lane": 1 }] },
            }));
            let armored = s.unit(P2, 1).expect("the Armored 7/7").id;
            s.play(LASH, json!({}));
            let grave = s.pile(P1, "graveyard").into_iter().find(|card| card.def_id == LASH).expect("played");
            let mut state = s.state().clone();
            assert_eq!(graveyard_prices(&state, &grave.id), vec![Some(false), Some(true)], "radiant {radiant}: both prices");
            let held = state.players.p1.graveyard.iter().find(|card| card.id == grave.id).expect("held");
            assert_eq!(embiggen_play_cost(&state, held), Some(1), "the Embiggened price, as a hand card's (the view's embiggenCost)");
            assert_eq!(find_instance(&state, &armored).expect("armored").damage, 0, "Armor 7 took the base hits");

            // Embiggened from the graveyard: (1), hits ignore Armor and heal the hero by the damage dealt.
            let mana = state.players.p1.mana.current;
            let (error, next) = graveyard_play(&state, &grave.id, true, 1);
            assert!(error.is_none(), "radiant {radiant}: {error:?}");
            state = next;
            let hits_each = if radiant { 2 } else { 1 };
            assert_eq!(state.players.p1.mana.current, mana - 1, "radiant {radiant}: (1)");
            assert_eq!(state.players.p1.hero.health, 20 + 2 * hits_each, "radiant {radiant}: Lifesteal, one heal a hit");
            assert_eq!(find_instance(&state, &armored).expect("armored").damage, hits_each, "radiant {radiant}: Pierce");

            assert_eq!(graveyard_prices(&state, &grave.id), Vec::<Option<bool>>::new(), "radiant {radiant}: spent");
        }
    }

    #[test]
    fn r4285000_r3138000_both_prices_are_at_least_1_from_the_graveyard_and_0_from_hand() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(LASH, radiant), FILLER], "graveyard": [card_spec(LASH, radiant)] },
                "p2": { "hand": [FILLER] },
            }));
            let state = s.state().clone();
            let held = state.players.p1.hand.iter().find(|card| card.def_id == LASH).expect("in hand");
            assert_eq!(play_cost(&state, held), 0, "radiant {radiant}: (0) from hand");
            assert_eq!(embiggen_play_cost(&state, held), Some(1), "radiant {radiant}");
            let grave = state.players.p1.graveyard.iter().find(|card| card.def_id == LASH).expect("in the graveyard");
            assert_eq!(play_cost(&state, grave), 1, "radiant {radiant}: (1) from the graveyard");
            assert_eq!(embiggen_play_cost(&state, grave), Some(1), "radiant {radiant}");

            let id = grave.id.clone();
            s.card_mut(id.as_str()).cost_mod = -1;
            let state = s.state().clone();
            let grave = find_instance(&state, &id).expect("in the graveyard");
            assert_eq!(play_cost(&state, grave), 1, "radiant {radiant}");
            assert_eq!(embiggen_play_cost(&state, grave), Some(1), "radiant {radiant}");
            let mut broke = state.clone();
            broke.players.p1.mana.current = 0;
            assert_eq!(graveyard_prices(&broke, &id), Vec::<Option<bool>>::new(), "radiant {radiant}: unaffordable");
        }
    }

    #[test]
    fn r1179000_one_hit_on_every_unit_of_both_sides_and_none_on_a_hero() {
        let mut s = scenario(json!({
            "p1": { "hand": [LASH, FILLER], "field": [{ "def": BODY, "lane": 2 }] },
            "p2": { "hand": [FILLER], "field": [{ "def": BODY, "lane": 1 }, { "def": BODY, "lane": 3 }] },
        }));
        s.play(LASH, json!({}));
        let own = unit_or_blank(&s, P1, 2);
        s.expect_stats(&own, json!({ "health": 8 }));
        for lane in [1, 3] {
            let enemy = unit_or_blank(&s, P2, lane);
            s.expect_stats(&enemy, json!({ "health": 8 }));
        }
        assert_eq!(hits(&s), vec![1, 1, 1]);
        s.expect_health(P1, 30).expect_health(P2, 30);
    }

    /// Pierce and Lifesteal are the Embiggened card's keywords, and no other version's.
    #[test]
    fn r8716002_only_the_embiggened_version_has_pierce_and_lifesteal() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(LASH, radiant), FILLER] },
                "p2": { "hand": [FILLER], "field": [BODY] },
            }));
            let id = s.hand(P1).into_iter().find(|card| card.def_id == LASH).expect("in hand").id;
            for (stamp, holds) in [(None, false), (Some(false), false), (Some(true), true)] {
                s.card_mut(id.as_str()).embiggened = stamp;
                for kind in [KeywordKind::Pierce, KeywordKind::Lifesteal] {
                    assert_eq!(has_keyword(&s, &id, kind), holds, "radiant {radiant}, {stamp:?}: {kind:?}");
                }
            }
        }
    }

    /// R767000: an older version's Spirit Lash has neither keyword, and heals through its hits.
    #[test]
    fn r8716002_the_kept_script_holds_no_keyword() {
        use crate::scripts::meditative_plus::c005_spirit_lash::{script, script_before_8716};

        let kept = script_before_8716();
        for face in [&kept.base, &kept.radiant] {
            assert!(face.conditional_keywords.is_none() && face.cry.is_some());
        }
        assert!(script().base.conditional_keywords.is_some());
    }

    #[test]
    fn a_divine_shield_is_popped() {
        let mut s = scenario(json!({
            "p1": { "hand": [LASH, FILLER] },
            "p2": { "hand": [FILLER], "field": [SHIELDED] },
        }));
        s.play(LASH, json!({}));
        let shielded = s.unit(P2, 1).expect("gone");
        s.expect_stats(&shielded, json!({ "health": 2 }));
        assert!(!has_keyword(&s, &shielded.id, KeywordKind::DivineShield));
    }

    #[test]
    fn the_normal_version_does_not_pierce_armor() {
        let mut s = scenario(json!({
            "p1": { "hand": [LASH, FILLER] },
            "p2": { "hand": [FILLER], "field": [ARMORED] },
        }));
        s.play(LASH, json!({}));
        let armored = unit_or_blank(&s, P2, 1);
        s.expect_stats(&armored, json!({ "health": 7 }));
    }

    #[test]
    fn r1179000_embiggened_each_hit_ignores_armor_and_heals_your_hero_by_the_damage_dealt() {
        let mut s = scenario(json!({
            "p1": { "health": 20, "hand": [LASH, FILLER], "field": [BODY] },
            "p2": { "hand": [FILLER], "field": [ARMORED] },
        }));
        s.play(LASH, json!({ "embiggen": true }));
        s.expect_mana(P1, 3);
        let armored = unit_or_blank(&s, P2, 1);
        s.expect_stats(&armored, json!({ "health": 6 }));
        let own = unit_or_blank(&s, P1, 1);
        s.expect_stats(&own, json!({ "health": 8 }));
        assert_eq!(hits(&s), vec![1, 1]);
        s.expect_health(P1, 22);
    }

    #[test]
    fn r386_damage_reads_through_param() {
        let mut s = scenario(json!({
            "p1": { "hand": [LASH, FILLER] },
            "p2": { "hand": [FILLER], "field": [BODY] },
        }));
        step_param(s.card_mut(LASH), "damage", 1);
        s.play(LASH, json!({}));
        let body = unit_or_blank(&s, P2, 1);
        s.expect_stats(&body, json!({ "health": 7 }));
    }
    }

    mod radiant {
        use super::*;

    #[test]
    fn radiant_echo_1_hits_every_unit_twice() {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(LASH, true), FILLER], "field": [BODY] },
            "p2": { "hand": [FILLER], "field": [BODY] },
        }));
        s.play(LASH, json!({}));
        let own = unit_or_blank(&s, P1, 1);
        s.expect_stats(&own, json!({ "health": 7 }));
        let enemy = unit_or_blank(&s, P2, 1);
        s.expect_stats(&enemy, json!({ "health": 7 }));
        assert_eq!(hits(&s), vec![1, 1, 1, 1]);
        s.expect_health(P1, 30).expect_health(P2, 30);
    }

    #[test]
    fn r1179000_radiant_an_embiggened_play_repeats_embiggened() {
        let mut s = scenario(json!({
            "p1": { "health": 20, "hand": [card_spec(LASH, true), FILLER], "field": [BODY] },
            "p2": { "hand": [FILLER], "field": [ARMORED] },
        }));
        s.play(LASH, json!({ "embiggen": true }));
        let armored = unit_or_blank(&s, P2, 1);
        s.expect_stats(&armored, json!({ "health": 5 }));
        assert_eq!(hits(&s), vec![1, 1, 1, 1]);
        s.expect_health(P1, 24);
    }
    }
}
