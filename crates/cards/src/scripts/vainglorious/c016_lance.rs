//! SPEC §8.16 VG #16 Lance (R5865100, R963, R5865600).
//! When the opponent plays (a Cast included, R70; not a cast on draw, R2179002) a Power-Item or
//! Crystal-Item, this is Allured for them (R5865600): stolen at their next turn start, destroyed with no open
//! zone (R963).

use jackioh_engine::catalog::def_of;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-016";

/// R5865600: the opponent played a Power-Item or a Crystal-Item.
fn enemy_item_played(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    let GameEvent::CardPlayed { player, def_id, .. } = event else {
        return false;
    };
    *player != ctx.controller
        && !cast_on_draw_event(event)
        && def_of(Some(&*ctx.state), def_id)
            .tags
            .iter()
            .any(|tag| matches!(tag, Tag::PowerItem | Tag::CrystalItem))
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![
            TriggerDef::new("lance", &[GameEventType::CardPlayed], |_ctx, _event| vec![allured_by_enemy()])
                .with_when(enemy_item_played),
        ],
        ..Script::default()
    };
    // The Radiant face adds Rush and doubles the stats: catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// VG #27 Lucky Strike: a Power-Item Field Spell.
    const POWER_ITEM: &str = "vainglorious-027";
    /// VG #55 Shatterglass: a Crystal-Item Field Spell.
    const CRYSTAL_ITEM: &str = "vainglorious-055";
    /// VG #15 Sprint Boots: a Utility-Item.
    const UTILITY_ITEM: &str = "vainglorious-015";
    const SPELL: &str = "stand-in (0) Spell";

    fn board(radiant: bool, p2_hand: Value) -> Scenario {
        scenario(json!({
            "p1": {
                "field": [{ "def": ID, "radiant": radiant, "lane": 1 }],
                "hand": [FILLER],
                "library": filler(6),
            },
            "p2": { "hand": p2_hand, "library": filler(6), "mana": 10 },
        }))
    }

    #[test]
    fn pierce_and_armor_3_on_either_face() {
        for (radiant, attack) in [(false, 9), (true, 18)] {
            let mut s = scenario(json!({
                "p1": { "field": [{ "def": ID, "radiant": radiant, "lane": 1 }], "hand": [FILLER], "library": filler(6) },
                "p2": { "field": [{ "def": "stand-in (1) 5/40 Armor 9", "lane": 1 }], "hand": [FILLER], "library": filler(6) },
            }));
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            assert_eq!(s.card(wall.as_str()).damage, attack, "Pierce passes its Armor");
            assert_eq!(s.card(ID).damage, 5 - 3, "Armor 3 soaks its strike back");
        }
    }

    fn lance_controller(s: &Scenario) -> PlayerId {
        s.card(ID).controller
    }

    fn r5865600_check(radiant: bool, item: &str) {
        let mut s = board(radiant, json!([item, FILLER]));
        s.end_turn();
        s.play(item, json!({}));
        assert_eq!(lance_controller(&s), P1, "Allured, not yet taken");
        s.end_turn();
        s.end_turn();
        assert_eq!(lance_controller(&s), P2, "taken at the start of the opponent's next turn");
    }

    #[test]
    fn r5865600_its_own_controllers_power_item_leaves_it_alone() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "field": [{ "def": ID, "radiant": radiant, "lane": 1 }],
                    "hand": [POWER_ITEM, FILLER],
                    "library": filler(6),
                    "mana": 10,
                },
                "p2": { "hand": [FILLER], "library": filler(6) },
            }));
            s.play(POWER_ITEM, json!({}));
            s.end_turn();
            s.end_turn();
            assert_eq!(lance_controller(&s), P1);
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r5865600_an_enemy_power_item_allures_it_for_the_opponent() {
            r5865600_check(false, POWER_ITEM);
        }

        /// C+ #37 Wardrum: at its controller's end of turn it casts a copy of a non-Unit they played (R70).
        const WARDRUM: &str = "classicplus-037";

        /// The Allures waiting on Lance (R963): one delayed steal each.
        fn allures_on(s: &Scenario, lance: &str) -> usize {
            s.state()
                .delayed
                .iter()
                .filter(|entry| entry.resume.hook == jackioh_engine::effects::DELAYED_ALLURE_HOOK && entry.watch.as_deref() == Some(lance))
                .count()
        }

        #[test]
        fn r5865600_an_enemy_cast_of_a_power_item_allures_it_too() {
            let mut s = scenario(json!({
                "p1": { "field": [{ "def": ID, "lane": 1 }], "hand": [FILLER], "library": filler(6) },
                "p2": {
                    "field": [{ "def": WARDRUM, "lane": 1 }],
                    "hand": [POWER_ITEM, FILLER],
                    "library": filler(6),
                    "mana": 10,
                },
            }));
            let lance = s.card(ID).id.clone();
            s.end_turn();
            s.play(POWER_ITEM, json!({}));
            assert_eq!(allures_on(&s, &lance), 1, "the play");
            s.end_turn();
            let cast = s.events_of(GameEventType::CardPlayed).len();
            assert!(cast >= 2, "Wardrum cast the Power-Item's copy");
            assert_eq!(allures_on(&s, &lance), 2, "R70: the Cast Allures it again");
        }

        #[test]
        fn r5865600_an_enemy_crystal_item_allures_it_for_the_opponent() {
            let mut s = board(false, json!([CRYSTAL_ITEM, FILLER]));
            s.end_turn();
            s.play(CRYSTAL_ITEM, json!({}));
            assert_eq!(lance_controller(&s), P1, "Allured, not yet taken");
            s.end_turn();
            s.end_turn();
            assert_eq!(lance_controller(&s), P2);
        }

        #[test]
        fn r5865600_once_stolen_its_first_controllers_power_item_allures_it_back() {
            let mut s = scenario(json!({
                "p1": {
                    "field": [{ "def": ID, "lane": 1 }],
                    "hand": [POWER_ITEM, FILLER],
                    "library": filler(8),
                    "mana": 10,
                },
                "p2": { "hand": [POWER_ITEM, FILLER], "library": filler(8), "mana": 10 },
            }));
            s.end_turn();
            s.play(POWER_ITEM, json!({}));
            s.end_turn();
            s.end_turn();
            assert_eq!(lance_controller(&s), P2, "taken by the opponent");
            s.end_turn();
            s.play(POWER_ITEM, json!({}));
            s.end_turn();
            s.end_turn();
            assert_eq!(lance_controller(&s), P1, "Allured back by its first controller");
        }

        #[test]
        fn r5865600_an_enemy_utility_item_or_spell_leaves_it_alone() {
            let mut s = board(false, json!([UTILITY_ITEM, SPELL, FILLER]));
            s.end_turn();
            s.play(UTILITY_ITEM, json!({}));
            s.play(SPELL, json!({}));
            s.end_turn();
            s.end_turn();
            assert_eq!(lance_controller(&s), P1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865600_an_enemy_power_item_allures_the_radiant_face_too() {
            r5865600_check(true, POWER_ITEM);
        }

        #[test]
        fn r5865600_an_enemy_crystal_item_allures_the_radiant_face_too() {
            r5865600_check(true, CRYSTAL_ITEM);
        }

        #[test]
        fn it_prints_rush() {
            let s = board(true, json!([FILLER]));
            assert!(has_keyword(&s.stats(ID).keywords, KeywordKind::Rush));
        }
    }
}
