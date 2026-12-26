//! SPEC §8.18 BG #23 Armory (R9249052, R9249053).
//! VG #185's Armor for its controller's other Units alone: no lane's ward, no Death and no hero to guard.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-023";

pub fn script() -> CardScripts {
    let base = Script {
        aura: Some(aura_hook(|args| {
            let armor = param(&args, "armor");
            vec![AuraEntry {
                applies: Box::new(move |unit: &CardInstance| {
                    unit.controller == args.self_.controller
                        && unit.id != args.self_.id
                        && in_units_row_or_standing(args.state, unit)
                }),
                mod_: StatMod {
                    keywords: Some(vec![Keyword::Armor { n: armor }]),
                    ..StatMod::default()
                },
            }]
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn armors(radiant: bool) -> Vec<i32> {
        let plated = "stand-in (1) 1/9 Armor 1";
        let s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant), plated, "stand-in (1) 1/9"] },
            "p2": { "field": ["stand-in (1) 1/9"] },
        }));
        let units = units_of(&s, P1).into_iter().chain(units_of(&s, P2));
        units
            .map(|unit| {
                let keywords = s.stats(&unit).keywords;
                keywords.iter().map(|keyword| if let Keyword::Armor { n } = keyword { *n } else { 0 }).sum()
            })
            .collect()
    }

    #[test]
    fn base_gives_its_other_units_armor_2() {
        assert_eq!(armors(false), [0, 3, 2, 0]);
    }

    #[test]
    fn radiant_gives_them_armor_4() {
        assert_eq!(armors(true), [0, 5, 4, 0]);
    }
}
