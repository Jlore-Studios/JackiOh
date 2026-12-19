//! FvH #61 Devolve (SPEC §8.14 row 61; R5238010, R3557004, R691, R1, R23, R4453000, R1839000, R1748003).
//! `transform_cost_step` over the enemy's Units with a negative step: each is replaced in place by a
//! non-token Unit at its price less 1 (Radiant 2), else the closest cheaper price, a (0) becoming a random (0)
//! (R5238010, the mirror of R3557004), keeping position and face, no Cry (R691, R1). Immutable stays
//! (R23), Spell-immune is passed by (R4453000), Dormant is not reached (R1839000). Costs are prices (R1748003).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-061";

const BASE_STEP: i32 = -1;
const RADIANT_STEP: i32 = -2;

fn devolve(step: i32) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![transform_cost_step(json_as(json!({
                "scope": { "side": "enemy", "zones": ["field"], "types": ["Unit"] },
                "step": step,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: devolve(BASE_STEP),
        radiant: devolve(RADIANT_STEP),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    /// 4-mana 7/7, p2's lane 2 on its Radiant face (Armor 7, Reborn); not Midrange Menace's, which is Immutable (R23).
    const RADIANT_FOE: &str = "core-025";

    fn printed(def_id: &str) -> i32 {
        jackioh_engine::catalog::query_cost(catalog::def_of(None, def_id))
    }

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "devolve",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "field": [MENACE], "library": filler(4) },
            "p2": { "hand": [FILLER], "field": [MENACE, card_spec(RADIANT_FOE, true)], "library": filler(4) },
        }))
    }

    /// p1 plays Devolve: each enemy Unit is replaced by one `less` cheaper, face kept.
    fn devolves_by(radiant: bool, less: i32) {
        let mut s = board(radiant);
        let mine = s.unit_at(P1, 1).id;
        let before: Vec<(String, i32, bool)> = [1, 2]
            .map(|lane| s.unit_at(P2, lane))
            .into_iter()
            .map(|unit| {
                let cost = printed(&unit.def_id);
                (unit.id, cost, unit.radiant)
            })
            .collect();
        s.play(ID, json!({}));
        for (lane, (old, cost, face)) in [1, 2].into_iter().zip(before) {
            let new = s.unit_at(P2, lane);
            assert_ne!(new.id, old, "replaced in place");
            assert_eq!(
                printed(&new.def_id),
                cost - less,
                "a Unit that costs ({less}) less"
            );
            assert_eq!(card_type_of(s.state(), &new), CardType::Unit);
            assert_eq!(new.radiant, face, "its face is kept");
        }
        assert_eq!(s.unit_at(P1, 1).id, mine, "the caster's own Unit is left alone");
    }

    #[test]
    fn r5238010_base_transforms_each_enemy_unit_into_one_that_costs_1_less() {
        devolves_by(false, 1);
    }

    #[test]
    fn r5238010_radiant_transforms_each_enemy_unit_into_one_that_costs_2_less() {
        devolves_by(true, 2);
    }

    /// p1 plays Devolve, face `radiant`, at p2's lone `enemy` (a scenario field entry): the Unit in its
    /// zone after.
    fn devolved(radiant: bool, enemy: Value) -> CardInstance {
        let mut s = scenario(json!({
            "seed": "devolve-one",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4) },
            "p2": { "hand": [FILLER], "field": [enemy], "library": filler(4) },
        }));
        let old = s.unit_at(P2, 1).id;
        s.play(ID, json!({}));
        let new = s.unit_at(P2, 1);
        assert_ne!(new.id, old, "radiant {radiant}: replaced in place");
        new
    }

    /// p1 plays Devolve, face `radiant`, at p2's lone `enemy`: the def its Transform made. Read off the
    /// event, not the zone, since the rolled Unit may not stand (an X-cost Unit arrives 0/0 at X = 0).
    fn transformed_into(radiant: bool, enemy: Value) -> String {
        let mut s = scenario(json!({
            "seed": "devolve-one",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4) },
            "p2": { "hand": [FILLER], "field": [enemy], "library": filler(4) },
        }));
        s.play(ID, json!({}));
        must(
            s.last_events().iter().find_map(|event| match event {
                GameEvent::Transformed { to_def_id, .. } => Some(to_def_id.clone()),
                _ => None,
            }),
            "the enemy Unit transformed",
        )
    }

    /// The dearest printed price of a shipped non-token Unit.
    fn dearest_unit() -> i32 {
        let units = crate::query::query(&json_as(json!({ "type": "Unit" })));
        must(
            units.into_iter().map(query_cost).max(),
            "a shipped Unit",
        )
    }

    #[test]
    fn r5238010_with_no_unit_at_the_asked_price_it_takes_the_closest_cheaper_one() {
        let dearest = dearest_unit();
        for radiant in [false, true] {
            let new = devolved(
                radiant,
                json!({ "def": format!("stand-in ({}) 1/1", dearest + 5) }),
            );
            assert_eq!(printed(&new.def_id), dearest, "radiant {radiant}: {}", new.def_id);
        }
    }

    #[test]
    fn r5238010_a_0_cost_unit_becomes_a_random_0_cost_unit() {
        for radiant in [false, true] {
            let new = transformed_into(radiant, json!("stand-in (0) 1/1"));
            assert_eq!(card_type_of_def(&new), CardType::Unit, "radiant {radiant}");
            assert_eq!(printed(&new), 0, "radiant {radiant}: {new}");
        }
    }

    /// p1 plays Devolve, face `radiant`, on `seed` at p2's lone Menace in Defense Position: the game after.
    fn devolved_from_defense(seed: &str, radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4) },
            "p2": { "hand": [FILLER], "field": [{ "def": MENACE, "position": "DEF" }], "library": filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    /// Whether a Unit stands in p2's lane 1 without Can't Defend, printed or from an Aura (a Unit that has it
    /// stands in Attack Position).
    fn can_defend(s: &Scenario) -> bool {
        s.unit(P2, 1).is_some_and(|new| {
            !s.stats(&new).keywords.iter().any(|keyword| keyword.kind() == KeywordKind::CantDefend)
        })
    }

    #[test]
    fn it_keeps_its_battle_position() {
        for radiant in [false, true] {
            // R380: the roll may land on a Unit that Can't Defend (Vainglorious' Mr. Wide, Armory, Brazen Billy,
            // R8144000), which stands in Attack Position, so this searches for a roll that can defend rather than
            // pin a seed's.
            let seed = seed_where("devolve-position", |seed| can_defend(&devolved_from_defense(seed, radiant)));
            let s = devolved_from_defense(&seed, radiant);
            let new = s.unit_at(P2, 1);
            assert_ne!(new.def_id, MENACE, "radiant {radiant}: replaced in place");
            assert_eq!(new.position, Some(Position::Def), "radiant {radiant}");
        }
    }

    fn card_type_of_def(def_id: &str) -> CardType {
        catalog::def_of(None, def_id).type_
    }

    #[test]
    fn r23_an_immutable_enemy_unit_stays() {
        let mut s = scenario(json!({
            "seed": "devolve-immutable",
            "p1": { "hand": [ID, FILLER], "library": filler(4) },
            "p2": { "hand": [FILLER], "field": [card_spec(MENACE, true)], "library": filler(4) },
        }));
        let immutable = s.unit_at(P2, 1);
        s.play(ID, json!({}));
        let after = s.unit_at(P2, 1);
        assert_eq!(
            (after.id, after.def_id),
            (immutable.id, immutable.def_id),
            "Radiant Menace is Immutable"
        );
    }
}
