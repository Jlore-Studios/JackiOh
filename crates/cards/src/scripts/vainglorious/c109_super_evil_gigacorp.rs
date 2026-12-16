//! SPEC §8.16 VG #109 Super Evil GIGAcorp (R5865100, R7775004, R387, R129).
//! Activate, once a turn: three `summon_random` draws from the Vainglorious Units (`query::vainglorious_units`,
//! R7775004), itself left out (R387), each into R64's leftmost free zone (R129: none fits, none is summoned);
//! the Radiant face's are Radiant.

use jackioh_engine::prelude::*;

use crate::query::vainglorious_units;

pub const ID: &str = "vainglorious-109";

/// "Summon 3".
const SUMMONS: usize = 3;

fn gigacorp(radiant: bool) -> Script {
    let label = if radiant {
        "Activate: Summon 3 random Radiant Vainglorious Units"
    } else {
        "Activate: Summon 3 random Vainglorious Units"
    };
    Script {
        activations: vec![ActivationDecl {
            id: "summon".to_string(),
            label: label.to_string(),
            uses: ActivationUses::Count(1),
            cost: None,
            targets: vec![],
            modes: vec![],
            can_activate: None,
            has: None,
            run: hook(move |_ctx| {
                let query = CatalogQueryArgs {
                    exclude_def_id: Some(OneOrMany::One(ID.to_string())),
                    ..vainglorious_units()
                };
                (0..SUMMONS)
                    .map(|_| {
                        summon_random(SummonRandomArgs {
                            query: Some(query.clone()),
                            radiant: radiant.then_some(true),
                            ..SummonRandomArgs::default()
                        })
                    })
                    .collect()
            }),
        }],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: gigacorp(false),
        radiant: gigacorp(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn summons_three_vainglorious_units(radiant: bool) {
        for seed in 0..6 {
            let mut s = scenario(json!({
                "seed": format!("gigacorp-{seed}"),
                "p1": { "hand": [FILLER], "field": [card_spec(ID, radiant)], "library": crate::filler(3) },
                "p2": { "hand": [FILLER], "library": crate::filler(3) },
            }));
            let gigacorp = s.card(ID).id.clone();
            s.activate(ID, json!({}));
            // GIGA (R3546000): it fills lanes 1 and 2, and a GIGA Unit drawn fills two of the three left.
            let mut summoned: Vec<CardInstance> = (1..=jackioh_engine::config::UNIT_ZONES)
                .filter_map(|lane| s.unit(P1, lane))
                .filter(|unit| unit.id != gigacorp)
                .collect();
            summoned.dedup_by(|a, b| a.id == b.id);
            let giga = summoned.iter().any(|unit| has_keyword(&card_def(&unit.def_id).base.keywords, KeywordKind::Giga));
            let expected = if giga { 2 } else { 3 };
            assert_eq!(summoned.len(), expected, "seed {seed}: {:?}", def_ids(&summoned));
            for unit in &summoned {
                let def = card_def(&unit.def_id);
                assert_eq!(def.set, SetName::Vainglorious, "{}", unit.def_id);
                assert_eq!(def.type_, CardType::Unit, "{}", unit.def_id);
                assert!(!def.token, "{}", unit.def_id);
                assert_ne!(unit.def_id, ID);
                assert_eq!(unit.radiant, radiant, "{}", unit.def_id);
            }
            assert!(s.activations_of(ID).is_empty(), "seed {seed}: once a turn");
        }
    }

    #[test]
    fn r7775004_base_activate_summons_3_random_vainglorious_units() {
        summons_three_vainglorious_units(false);
    }

    #[test]
    fn r7775004_radiant_activate_summons_3_random_radiant_vainglorious_units() {
        summons_three_vainglorious_units(true);
    }
}
