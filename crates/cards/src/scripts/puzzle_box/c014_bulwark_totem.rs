//! SPEC §8.17 PB #14 Bulwark Totem (R8363000, R1420, R2197001).
//! An aura (§10.4 layer 5) over its own zone's neighbors, as TG #21 Flame Tongue Totem's is.

use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-014";

fn guards_beside() -> AuraHook {
    aura_hook(|a| {
        let Some(slot) = slot_of(a.state, a.self_) else {
            return Vec::new();
        };
        let beside = adjacent(slot);
        let totem = a.self_;
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| {
                unit.id != totem.id
                    && slot_of(a.state, unit).is_some_and(|at| beside.contains(&at))
                    && in_units_row_or_standing(a.state, unit)
                    && is_adjacent_card(a.state, totem, unit)
            }),
            mod_: StatMod {
                keywords: Some(vec![Keyword::Taunt]),
                ..StatMod::default()
            },
        }]
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        aura: Some(guards_beside()),
        ..Script::default()
    };
    // The same script: the Radiant face adds stats and Armor, catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn row(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "field": [VANILLA, card_spec(ID, radiant), VANILLA, VANILLA],
                "hand": [FILLER],
                "library": crate::filler(2),
            },
            "p2": { "library": crate::filler(2) },
        }))
    }

    fn guards(s: &Scenario) -> Vec<i32> {
        (1..=4)
            .filter(|lane| has_keyword(&s.stats(s.unit_at(P1, *lane)).keywords, KeywordKind::Taunt))
            .collect()
    }

    #[test]
    fn base_the_totem_and_both_neighbors_have_taunt() {
        let s = row(false);
        assert_eq!(guards(&s), vec![1, 2, 3]);
    }

    #[test]
    fn radiant_lends_taunt_too_and_wears_armor() {
        let mut s = row(true);
        assert_eq!(guards(&s), vec![1, 2, 3]);
        let totem = s.unit_at(P1, 2);
        s.expect_stats(&totem, json!({ "attack": 0, "health": 6 }));
        assert!(has_keyword(&s.stats(&totem).keywords, KeywordKind::Armor));
    }
}
