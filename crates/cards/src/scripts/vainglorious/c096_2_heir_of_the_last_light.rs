//! SPEC §8.16 VG #96.2 Heir of the Last Light (R7760010, R7760011, R7781010, R4353020).
//! "Can't be Exiled" is `cantBeExiled` (R7781010). Its Disciple Cry (E5, R7760010): while its controller holds
//! or controls a Mighty VG #96.1 The Last Hero, a `fatigueImmune` modifier for good (S+ #79's, R4353020), the
//! Radiant face's Armor 5 on their hero too; else The Last Hero taken from wherever it is (R7760011; Radiant on
//! the Radiant face), then their deck exiled.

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
}
