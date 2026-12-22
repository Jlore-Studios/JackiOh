//! SPEC §8.16 VG #81 The Mimicked Otherworld (R5865100, R60, R81, R4, R8688001).
//! Base: one of the four Mimicked Field Spells (#81.1, #81.3, #81.4, #81.5) at random (R60) to hand. Radiant:
//! "Choose one" of the four, declared with the play (R81), added Radiant, each mode drawn as its Field Spell
//! (`mode_cards`, R8688001). A full hand burns it (R4).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-081";

/// The four Field Spells, in the order printed.
pub(crate) const FIELDS: [&str; 4] = [
    "vainglorious-081-1",
    "vainglorious-081-3",
    "vainglorious-081-4",
    "vainglorious-081-5",
];

/// The Radiant face's modes, one per Field Spell, in `FIELDS`' order.
const MODES: [&str; 4] = [
    "Mimicked Frost Lich",
    "Mimicked Shadowreaper",
    "Mimicked The Hollow",
    "Mimicked Bloodreaver",
];

fn base() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let Some(def_id) = ctx.rng.pick(&FIELDS).copied() else {
                return vec![];
            };
            vec![add_to_hand(json_as(json!({ "defId": def_id })))]
        })),
        ..Script::default()
    }
}

fn radiant() -> Script {
    Script {
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: MODES.iter().map(|mode| (*mode).to_string()).collect(),
        }],
        mode_cards: MODES.iter().zip(FIELDS).map(|(mode, field)| ModeCard::new(mode, field)).collect(),
        cry: Some(hook(|ctx| {
            let chosen = ctx.modes.first().cloned().unwrap_or_default();
            let Some(index) = MODES.iter().position(|mode| *mode == chosen) else {
                return vec![];
            };
            vec![add_to_hand(json_as(json!({ "defId": FIELDS[index], "radiant": true })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: base(),
        radiant: radiant(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    fn board(radiant: bool, seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "mana": 10 },
            "p2": { "hand": [FILLER] },
        }))
    }

    fn added(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1)
            .into_iter()
            .filter(|card| FIELDS.contains(&card.def_id.as_str()))
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn it_adds_one_of_the_four_field_spells_and_seeds_reach_each() {
            let mut seen: Vec<String> = Vec::new();
            for seed in 0..40 {
                let mut s = board(false, &format!("vg-081-{seed}"));
                s.play(ID, json!({}));
                let cards = added(&s);
                assert_eq!(cards.len(), 1);
                assert!(!cards[0].radiant);
                if !seen.contains(&cards[0].def_id) {
                    seen.push(cards[0].def_id.clone());
                }
            }
            assert_eq!(seen.len(), FIELDS.len(), "every Field Spell can come");
        }
    }

    mod radiant {
        use super::*;

        /// R8688001: its holder sees each mode as the Field Spell it adds.
        #[test]
        fn r8688001_each_mode_is_drawn_as_its_field_spell() {
            let s = board(true, "vg-081-modes");
            let view = serde_json::to_value(s.view(P1)).expect("a view serializes");
            let held = view["you"]["hand"]
                .as_array()
                .and_then(|hand| hand.iter().find(|card| card["defId"] == ID))
                .cloned()
                .expect("the card in hand");
            let expected: serde_json::Map<String, Value> =
                MODES.iter().zip(FIELDS).map(|(mode, id)| ((*mode).to_string(), json!({ "defId": id, "radiant": true }))).collect();
            assert_eq!(held["modeCards"], Value::Object(expected));
        }

        #[test]
        fn it_adds_the_chosen_field_spell_radiant() {
            for (index, mode) in MODES.iter().enumerate() {
                let mut s = board(true, "vg-081-radiant");
                s.play(ID, json!({ "modes": [mode] }));
                let cards = added(&s);
                assert_eq!(cards.len(), 1);
                assert_eq!(cards[0].def_id, FIELDS[index]);
                assert!(cards[0].radiant);
            }
        }
    }
}
