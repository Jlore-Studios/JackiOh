//! SPEC §8.16 VG #90 Armed and Dangerous (R5865704, R380, R1420, R3567001).
//! `items` random non-token backrow Items (R5865704), each into its caster's leftmost open backrow zone, a
//! Trap face-down; with none open a draw fizzles.

use jackioh_engine::effects::summon_random;
use jackioh_engine::prelude::*;

use crate::query::BACKROW_TYPES;

pub const ID: &str = "vainglorious-090";

/// R5865704: one random backrow Item for its controller, in `lane` of their backrow if named.
pub fn summon_item(lane: Option<i32>, radiant: bool) -> Effect {
    let mut args = json!({ "query": { "type": BACKROW_TYPES, "tags": [Tag::Item] }, "player": "self" });
    if let Some(lane) = lane {
        args["lane"] = json!(lane);
    }
    if radiant {
        args["radiant"] = json!(true);
    }
    summon_random(json_as(args))
}

fn armed(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            (0..param(&*ctx, "items"))
                .map(|_| summon_item(None, radiant))
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: armed(false),
        radiant: armed(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn backrow_of(s: &Scenario) -> Vec<CardInstance> {
        (1..=row_size(Row::Backrow))
            .filter_map(|lane| s.backrow(P1, lane))
            .collect()
    }

    fn summons(radiant: bool, setup: Value) -> Vec<CardInstance> {
        let _held = preview_sets(&[SetName::Vainglorious]);
        let mut s = scenario(json!({
            "p1": merged(json!({ "hand": [{ "def": ID, "radiant": radiant }, FILLER] }), setup),
            "p2": { "hand": [FILLER] },
        }));
        s.play(ID, json!({}));
        backrow_of(&s)
    }

    fn three_items(radiant: bool) {
        let items = summons(radiant, json!({}));
        assert_eq!(items.len(), 3);
        for item in nonempty(items, "a summoned Item") {
            let def = card_def(&item.def_id);
            assert!(def.tags.contains(&Tag::Item) && !def.token, "{}", item.def_id);
            assert_ne!(def.type_, CardType::Unit);
            assert_ne!(def.type_, CardType::Spell);
            assert_eq!(item.radiant, radiant);
        }
    }

    #[test]
    fn r5865704_it_summons_three_backrow_items() {
        three_items(false);
    }

    #[test]
    fn r5865704_radiant_summons_three_radiant_backrow_items() {
        three_items(true);
    }

    #[test]
    fn r5865704_a_full_backrow_takes_no_more() {
        let zones = row_size(Row::Backrow) as usize;
        let full = json!({ "backrow": vec!["stand-in (1) Trap"; zones] });
        let held = summons(false, full);
        assert_eq!(held.len(), zones);
        assert!(held.iter().all(|card| card.def_id == "stand-in (1) Trap"));
    }

    #[test]
    fn r5865704_an_item_that_is_a_trap_is_set_face_down() {
        use jackioh_engine::face_down::face_down_cards;
        let _held = preview_sets(&[SetName::Vainglorious]);
        let mut traps = 0;
        for seed in 0..120 {
            let mut s = scenario(json!({
                "seed": format!("armed-{seed}"),
                "p1": { "hand": [ID, FILLER] },
                "p2": { "hand": [FILLER] },
            }));
            s.play(ID, json!({}));
            let hidden = face_down_cards(s.state(), P1);
            for item in backrow_of(&s) {
                if matches!(card_def(&item.def_id).type_, CardType::Trap | CardType::FieldTrap) {
                    traps += 1;
                    assert!(hidden.iter().any(|card| card.id == item.id), "seed {seed}: {} face-up", item.def_id);
                }
            }
        }
        assert!(traps > 0, "no seed summoned a Trap Item");
    }
}
