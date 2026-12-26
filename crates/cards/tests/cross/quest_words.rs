//! R9022000: a quest's goal and reward words print the numbers its card declares from the card, as `{key}`,
//! never typed in, so a tuned card's quest asks for what its text asks.

use jackioh_cards::{CATALOG, card_def, scripts_of};
use jackioh_engine::script::staged_book;
use jackioh_engine::wire::param_placeholders;
use jackioh_engine::{CardDef, Script};

/// What is wrong with `words` on `def`: a declared number typed in, or a `{key}` it does not declare.
fn problems(def: &CardDef, words: &str) -> Vec<String> {
    let params = def.params.clone().unwrap_or_default();
    // What the card's Cry Overloads is no quest's number.
    let overloads = |key: &str| def.base.text.contains(&format!("Overload ({{{key}}})"));
    let mut out: Vec<String> = param_placeholders(words)
        .into_iter()
        .filter(|found| params.iter().all(|param| param.key != found.key))
        .map(|found| format!("{}: \"{words}\" names {{{}}}, which it does not declare", def.id, found.key))
        .collect();
    let typed: Vec<i32> =
        words.split(|c: char| !c.is_ascii_digit()).filter_map(|digits| digits.parse().ok()).collect();
    for param in params.iter().filter(|param| !overloads(&param.key)) {
        if typed.contains(&param.base) || typed.contains(&param.radiant) {
            out.push(format!("{}: \"{words}\" types in its {}", def.id, param.key));
        }
    }
    out
}

fn quest_words(script: &Script) -> Vec<String> {
    let staged = (!script.stages.is_empty()).then(|| staged_book(&script.stages));
    let books = script.quests.iter().chain(staged.iter());
    books
        .flat_map(|book| {
            let goals = book.quests.iter().map(|quest| quest.text.clone());
            goals.chain(book.rewards.iter().map(|reward| reward.text.clone()))
        })
        .collect()
}

#[test]
fn r9022000_no_quest_words_type_a_number_the_card_declares() {
    let scripts = scripts_of();
    let mut quests = 0;
    let mut wrong: Vec<String> = Vec::new();
    for def in CATALOG.values() {
        let Some(card) = scripts.get(&def.id) else {
            continue;
        };
        for script in [&card.base, &card.radiant] {
            let words = quest_words(script);
            quests += usize::from(!words.is_empty());
            wrong.extend(words.iter().flat_map(|words| problems(def, words)));
        }
    }
    assert!(quests > 0, "PREMISE: the catalog holds Quests");
    assert_eq!(wrong, Vec::<String>::new());

    let dance = card_def("vainglorious-199");
    assert_eq!(problems(&dance, "Crit 3 times in a row").len(), 1);
    assert_eq!(problems(&dance, "Crit {crits|time|times} in a row").len(), 1);
}
