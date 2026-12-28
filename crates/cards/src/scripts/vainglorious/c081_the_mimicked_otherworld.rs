//! SPEC §8.16 VG #81 The Mimicked Otherworld (R5865100, R60, R81, R4, R767000, R8688001,
//! R9652008).
//! Base: one of the five Mimicked Field Spells (#81.1, #81.3, #81.4, #81.5, #97.2) at random (R60) to hand. Radiant:
//! "Choose one" of the five, declared with the play (R81), added Radiant, each mode drawn as its Field Spell
//! (`mode_cards`, R8688001). A full hand burns it (R4).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-081";

/// The five Field Spells, in the order printed.
pub(crate) const FIELDS: [&str; 5] = [
    "vainglorious-081-1",
    "vainglorious-081-3",
    "vainglorious-081-4",
    "vainglorious-081-5",
    "vainglorious-097-2",
];

/// R767000: how many of `FIELDS` it offered before issue #9652, the first ones.
const FIELDS_BEFORE_9652: usize = 4;

/// The Radiant face's modes, one per Field Spell, in `FIELDS`' order.
const MODES: [&str; 5] = [
    "Mimicked Frost Lich",
    "Mimicked Shadowreaper",
    "Mimicked The Hollow",
    "Mimicked Bloodreaver",
    "Mimicked Deathstalker",
];

/// R8566003: the Cry also gives its hero the declared `armor`, last; kept without (R767000).
pub(crate) fn with_hero_armor(mut script: Script) -> Script {
    let inner = script.cry.take();
    script.cry = Some(hook(move |ctx| {
        let mut effects = inner.as_ref().map(|cry| cry(ctx)).unwrap_or_default();
        effects.push(gain_hero_armor(json_as(json!({ "amount": param(&*ctx, "armor") }))));
        effects
    }));
    script
}

/// R8566003: the hero Armor `def_id`'s Cry gives (`kept`: the pre-#8566 script).
#[cfg(test)]
pub(crate) fn armor_from_cry(def_id: &str, radiant: bool, kept: Option<CardScripts>) -> i32 {
    use crate::testing::*;
    let run = || {
        let mut s = crate::scenario(json!({
            "seed": "mimicked-armor",
            "p1": { "hand": [card_spec(def_id, radiant), FILLER], "library": crate::filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        s.state_mut().players.p1.auto_end_turn = Some(false);
        let before = jackioh_engine::damage::hero_armor_of(s.state(), P1);
        let id = s.card(def_id).id.clone();
        s.play(id.as_str(), json!({}));
        jackioh_engine::damage::hero_armor_of(s.state(), P1) - before
    };
    match kept {
        Some(scripts) => crate::under_kept(def_id, scripts, run),
        None => run(),
    }
}

fn base(offered: usize) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let Some(def_id) = ctx.rng.pick(&FIELDS[..offered]).copied() else {
                return vec![];
            };
            vec![add_to_hand(json_as(json!({ "defId": def_id })))]
        })),
        ..Script::default()
    }
}

fn radiant(offered: usize) -> Script {
    Script {
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: MODES[..offered].iter().map(|mode| (*mode).to_string()).collect(),
        }],
        mode_cards: MODES[..offered].iter().zip(FIELDS).map(|(mode, field)| ModeCard::new(mode, field)).collect(),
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
        base: base(FIELDS.len()),
        radiant: radiant(FIELDS.len()),
    }
}

/// R767000: without Mimicked Deathstalker.
pub fn script_before_9652() -> CardScripts {
    CardScripts {
        base: base(FIELDS_BEFORE_9652),
        radiant: radiant(FIELDS_BEFORE_9652),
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
        fn r9652008_it_adds_one_of_the_five_field_spells_and_seeds_reach_each() {
            assert_eq!(reached().len(), FIELDS.len(), "every Field Spell can come");
        }

        #[test]
        fn r767000_the_kept_script_offers_the_four_before_9652() {
            let seen = crate::under_kept(ID, script_before_9652(), reached);
            assert_eq!(seen.len(), FIELDS_BEFORE_9652);
            assert!(!seen.contains(&"vainglorious-097-2".to_string()));
        }

        fn reached() -> Vec<String> {
            let mut seen: Vec<String> = Vec::new();
            for seed in 0..60 {
                let mut s = board(false, &format!("vg-081-{seed}"));
                s.play(ID, json!({}));
                let cards = added(&s);
                assert_eq!(cards.len(), 1);
                assert!(!cards[0].radiant);
                if !seen.contains(&cards[0].def_id) {
                    seen.push(cards[0].def_id.clone());
                }
            }
            seen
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
