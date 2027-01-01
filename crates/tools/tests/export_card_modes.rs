//! Writes `apps/web/src/game/cardModes.json`: every card's declared Choose one (#2646), the options of each
//! `mode` declaration on its base and Radiant faces, its Activates' included. The client's `modeText.test.ts`
//! reads it to hold `MODE_TEXT` to every short Choose one a card offers. The export fails when the file
//! differed from what the scripts make, having rewritten it: commit the result. Its `"//"` key says where
//! it comes from. R10803000: a card's `kept` lists what its kept scripts (`KEPT_SCRIPTS`) declare and today's
//! does not, since a past version of it still asks them.

use indexmap::IndexMap;
use jackioh_cards::KEPT_SCRIPTS;
use jackioh_engine::script::CardScripts;
use jackioh_engine::{PromptKind, Script};
use serde::Serialize;

const OUTPUT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../apps/web/src/game/cardModes.json"
);

const HEADER: &str = "Generated from the card scripts by crates/tools/tests/export_card_modes.rs (#2646). Do not edit: run cargo test -p jackioh-tools --test export_card_modes.";

#[derive(Default, Serialize)]
struct Faces {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    base: Vec<Vec<String>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    radiant: Vec<Vec<String>>,
}

#[derive(Default, Serialize)]
struct Card {
    #[serde(flatten)]
    now: Faces,
    #[serde(skip_serializing_if = "Faces::is_empty")]
    kept: Faces,
}

#[derive(Serialize)]
struct CardModes {
    #[serde(rename = "//")]
    header: &'static str,
    #[serde(flatten)]
    cards: IndexMap<String, Card>,
}

fn declared(script: &Script) -> Vec<Vec<String>> {
    script
        .modes
        .iter()
        .chain(
            script
                .activations
                .iter()
                .flat_map(|activation| activation.modes.iter()),
        )
        .filter(|decl| decl.kind == PromptKind::Mode)
        .map(|decl| decl.options.clone())
        .collect()
}

impl Faces {
    fn of(scripts: &CardScripts) -> Faces {
        Faces {
            base: declared(&scripts.base),
            radiant: declared(&scripts.radiant),
        }
    }

    fn is_empty(&self) -> bool {
        self.base.is_empty() && self.radiant.is_empty()
    }
}

/// Adds each of `lists` that neither `now` nor `kept` holds.
fn keep(kept: &mut Vec<Vec<String>>, now: &[Vec<String>], lists: Vec<Vec<String>>) {
    for list in lists {
        if !now.contains(&list) && !kept.contains(&list) {
            kept.push(list);
        }
    }
}

fn render() -> String {
    let mut cards: IndexMap<String, Card> = jackioh_cards::scripts_of()
        .into_iter()
        .map(|(id, scripts)| {
            let now = Faces::of(&scripts);
            (
                id,
                Card {
                    now,
                    ..Card::default()
                },
            )
        })
        .collect();
    for (id, _, script) in KEPT_SCRIPTS {
        let card = cards.entry((*id).to_string()).or_default();
        let past = Faces::of(&script());
        keep(&mut card.kept.base, &card.now.base, past.base);
        keep(&mut card.kept.radiant, &card.now.radiant, past.radiant);
    }
    cards.retain(|_, card| !card.now.is_empty() || !card.kept.is_empty());
    let file = CardModes {
        header: HEADER,
        cards,
    };
    let text = serde_json::to_string_pretty(&file).unwrap_or_else(|error| panic!("cardModes.json: {error}"));
    format!("{text}\n")
}

#[test]
fn export_card_modes() {
    let text = render();
    let current = std::fs::read_to_string(OUTPUT).unwrap_or_default();
    if current != text {
        std::fs::write(OUTPUT, &text).unwrap_or_else(|error| panic!("{OUTPUT}: {error}"));
    }
    assert!(
        current == text,
        "{OUTPUT} differed from what the card scripts declare; this run rewrote it: commit the result"
    );
}
