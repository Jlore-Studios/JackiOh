//! SPEC §8.16 VG #96.2 Heir of the Last Light (R7760010, R7760011, R7781010, R9131021, R4353020, R7867007, R4353000).
//! `cantBeExiled`; the Disciple branch reads `heroic_mighty`. A slash Bounces it rather than strand it in the
//! void, and a token Bounced ceases (R7867007, R11).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-096-2";
const THE_LAST_HERO: &str = "vainglorious-096-1";

fn face(radiant: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            cant_be_exiled: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |ctx| {
            if heroic_mighty(&*ctx.state, ctx.controller, THE_LAST_HERO) {
                let mut effects = vec![add_player_modifier(json_as(json!({
                    "mod": { "expiry": { "until": "never" }, "kind": "fatigueImmune" },
                })))];
                if radiant {
                    effects.push(gain_hero_armor(json_as(
                        json!({ "amount": param(&*ctx, "armor") }),
                    )));
                }
                return effects;
            }
            vec![
                add_wherever(AddWhereverArgs {
                    def_id: THE_LAST_HERO.to_string(),
                    radiant: Some(radiant),
                }),
                exile_matching(json_as(json!({ "zones": ["library"] }))),
            ]
        })),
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
    use crate::testing::*;

    fn heir(radiant: bool, library: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": library, "mana": 10 },
            "p2": { "library": filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    #[test]
    fn r7760011_base_it_takes_the_last_hero_from_the_deck_then_exiles_the_deck() {
        let s = heir(false, json!([FILLER, THE_LAST_HERO, FILLER]));
        let hero = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == THE_LAST_HERO)
            .expect("The Last Hero");
        assert!(!hero.radiant);
        assert!(s.pile(P1, "library").is_empty(), "the deck exiled");
        assert_eq!(def_ids(&s.pile(P1, "exile")), vec![FILLER, FILLER]);
    }

    #[test]
    fn r7760011_radiant_with_none_anywhere_it_makes_a_radiant_one() {
        let s = heir(true, json!(filler(2)));
        let hero = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == THE_LAST_HERO)
            .expect("made");
        assert!(hero.radiant);
    }

    fn heir_beside_a_mighty_hero(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, THE_LAST_HERO, FILLER], "library": [], "mana": 10 },
            "p2": { "library": filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    #[test]
    fn r7760010_base_with_the_last_hero_mighty_it_is_immune_to_fatigue_instead() {
        let s = heir_beside_a_mighty_hero(false);
        assert!(jackioh_engine::draw::fatigue_immune(s.state(), P1));
        assert_eq!(
            s.hand(P1)
                .iter()
                .filter(|card| card.def_id == THE_LAST_HERO)
                .count(),
            1,
            "none added"
        );
        assert_eq!(s.state().players[P1].hero.armor, 0);
    }

    #[test]
    fn r7760010_radiant_its_hero_gains_armor_5_too() {
        let s = heir_beside_a_mighty_hero(true);
        assert!(jackioh_engine::draw::fatigue_immune(s.state(), P1));
        assert_eq!(s.state().players[P1].hero.armor, 5);
    }

    #[test]
    fn r7781010_an_exile_of_it_leaves_it_where_it_is() {
        let mut s = heir(false, json!(filler(2)));
        let me = s.card(ID).id.clone();
        run_as(
            &mut s,
            exile_all_piles(json_as(json!({ "side": "self", "rows": ["units"] }))),
            P1,
        );
        assert_eq!(s.card(me.as_str()).zone.z(), ZoneName::Field);
        run_as(&mut s, exile_hand(json_as(json!({}))), P1);
        assert!(s.hand(P1).is_empty(), "the rest of the hand is exiled");
    }

    fn capped(s: &Scenario) -> bool {
        s.events()
            .iter()
            .any(|event| matches!(event, GameEvent::LoopCapped { .. }))
    }

    /// Handicapped fuzz seed 4963: S #115's aura reached it at every state check, so the check never ended.
    #[test]
    fn r9131021_an_exile_aura_passes_it_by_and_the_state_check_ends() {
        const SCORNBOI: &str = "stinkyscape-115";
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "field": [SCORNBOI], "library": filler(4), "mana": 10 },
                "p2": { "field": [{ "def": ID, "radiant": radiant }, MENACE], "library": filler(4) },
            }));
            let heir = s.unit_at(P2, 1).id;
            s.end_turn();
            assert_eq!(s.unit_at(P2, 1).id, heir, "radiant {radiant}: it stands");
            assert_eq!(def_ids(&s.pile(P2, "exile")), vec![MENACE], "radiant {radiant}: the rest go");
            assert!(!capped(&s), "radiant {radiant}: the check ended");
        }
    }

    /// S+ #77: neither swallowed, drawn in nor counted.
    #[test]
    fn r9131021_an_open_black_hole_leaves_it_standing_and_counts_the_others() {
        const HOLE: &str = "stinkyscapeplus-077";
        for lane in [2, 3] {
            let mut s = scenario(json!({
                "p1": { "hand": [HOLE, FILLER], "field": [{ "def": VANILLA, "lane": 3 }], "library": filler(4), "mana": 10 },
                "p2": { "field": [{ "def": ID, "lane": lane }], "library": filler(4) },
            }));
            let heir = s.unit_at(P2, lane).id;
            s.play(HOLE, json!({}));
            s.end_turn();
            assert_eq!(s.unit_at(P2, lane).id, heir, "lane {lane}: it stands");
            let hole = s.state().black_hole.expect("the hole is open");
            assert_eq!(hole.swallowed_count(), 1, "lane {lane}: the Vanilla alone");
            assert_eq!(
                jackioh_engine::testkit::invariants::hole_standing_findings(s.state()),
                Vec::<String>::new()
            );
            assert!(!capped(&s), "lane {lane}: the check ended");
        }
    }

    /// S+ #78 Slashed Dream Cries in Red: its base face slashes lane 3.
    const SLASH: &str = "stinkyscapeplus-078";

    #[test]
    fn r7867007_r11_the_slash_bounces_it_a_token_that_ceases_and_exiles_the_rest_of_the_lane() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [SLASH, FILLER], "field": [{ "def": VANILLA, "lane": 3 }], "library": filler(4), "mana": 10 },
                "p2": { "field": [{ "def": ID, "lane": 3, "radiant": radiant }], "library": filler(4) },
            }));
            let beside = s.unit_at(P1, 3).id;
            let heir = s.unit_at(P2, 3).id;
            s.play(SLASH, json!({}));
            s.answer(json!("3"));
            assert!(s.unit(P2, 3).is_none(), "radiant {radiant}: nothing stands in the void");
            assert!(
                s.events()
                    .iter()
                    .any(|event| matches!(event, GameEvent::Bounced { instance_id, .. } if *instance_id == heir)),
                "radiant {radiant}: Bounced"
            );
            for pile in ["hand", "exile", "graveyard"] {
                assert!(
                    !s.pile(P2, pile).iter().any(|card| card.id == heir),
                    "radiant {radiant}: a token ceases, in no {pile} (R11)"
                );
            }
            s.expect_in_zone(beside.as_str(), "exile");
        }
    }
}
