//! SPEC §8.16 VG #140 Scrappy Inventor (R8853000, R5865100, R5865704, R380, R385, R129).
//! Cry: one random non-token Utility-Item Field Spell or Trap (a "Utility-Item permanent"), summoned into its
//! controller's leftmost open backrow zone as R5865704's Items are, a Trap face-down; then it is given
//! its declared Brittle (R385), read off the summons this run made. With no zone open nothing lands (R129).

use jackioh_engine::effects::{give_brittle, summon_random};
use jackioh_engine::prelude::*;

use crate::query::BACKROW_TYPES;

pub const ID: &str = "vainglorious-140";

/// The number for a version whose catalog declares no `brittle` (R767000).
const BRITTLE: i32 = 2;

fn inventor() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let brittle = param_or(&*ctx, "brittle", BRITTLE);
            vec![
                summon_random(json_as(json!({
                    "query": { "type": BACKROW_TYPES, "tags": [Tag::UtilityItem] },
                    "player": "self",
                }))),
                for_each_card(ForEachCardArgs {
                    cards: Arc::new(|ctx| summoned_so_far(ctx)),
                    each: Arc::new(move |instance_id: &str| {
                        give_brittle(json_as(json!({ "instanceId": instance_id, "n": brittle })))
                    }),
                }),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // The same script: the Radiant face's stats and `brittle` are catalog data.
    CardScripts {
        base: inventor(),
        radiant: inventor(),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::brittle_count::active_brittle_count;

    fn invented(radiant: bool, backrow: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "backrow": backrow, "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    fn summoned(s: &Scenario) -> Vec<CardInstance> {
        (1..=row_size(Row::Backrow))
            .filter_map(|lane| s.backrow(P1, lane))
            .collect()
    }

    fn check_one_utility_item_with_brittle(s: &Scenario, brittle: i32) {
        let landed = summoned(s);
        assert_eq!(landed.len(), 1, "one Utility-Item permanent");
        let def = card_def(&landed[0].def_id);
        assert!(def.tags.contains(&Tag::UtilityItem), "{} is no Utility-Item", def.id);
        assert!(matches!(def.type_, CardType::FieldSpell | CardType::Trap | CardType::FieldTrap));
        assert_eq!(active_brittle_count(&landed[0]), Some(brittle));
    }

    #[test]
    fn r5865704_r385_base_summons_a_utility_item_permanent_with_brittle_2() {
        let s = invented(false, json!([]));
        check_one_utility_item_with_brittle(&s, 2);
    }

    #[test]
    fn r5865704_r385_radiant_summons_the_same_with_brittle_4() {
        let s = invented(true, json!([]));
        check_one_utility_item_with_brittle(&s, 4);
    }

    #[test]
    fn r129_with_no_backrow_zone_open_nothing_lands() {
        let full: Vec<Value> = (0..row_size(Row::Backrow)).map(|_| json!("stand-in (1) Trap")).collect();
        let s = invented(false, json!(full));
        assert!(summoned(&s).iter().all(|card| card.def_id == "stand-in (1) Trap"));
    }
}
