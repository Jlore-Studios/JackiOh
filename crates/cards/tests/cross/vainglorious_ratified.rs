//! R8435000: the owner ratified every reading `docs/vainglorious-set.md` VG4 lists, Healing Flask (VG #56)
//! casting Classic #3 Book of Heal for the list's "Book of Healing" (R5865659) among them. The card's own
//! tests prove how it plays (`c056_healing_flask.rs`); this one holds the ratified reading itself, on both faces.

use jackioh_cards::card_def;
use jackioh_engine::testkit::{json, pick};
use jackioh_engine::{PlayerId, query};

use super::scenario;

const FLASK: &str = "vainglorious-056";
const BOOK_OF_HEAL: &str = "classic-003";
const FILLER: &str = "core-005";

fn heal_of(radiant: bool) -> i32 {
    let def = card_def(BOOK_OF_HEAL);
    let param = def
        .params
        .as_ref()
        .and_then(|params| params.iter().find(|param| param.key == "heal"))
        .expect("Book of Heal prints a heal");
    if radiant { param.radiant } else { param.base }
}

#[test]
fn r8435000_healing_flask_casts_classic_3_book_of_heal_on_both_faces() {
    for radiant in [false, true] {
        let mut s = scenario(json!({
            "p1": {
                "hand": [FILLER],
                "backrow": [{ "def": FLASK, "radiant": radiant, "faceUp": true }],
                "library": [FILLER, FILLER, FILLER, FILLER, FILLER, FILLER],
            },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER, FILLER, FILLER, FILLER, FILLER] },
        }));
        s.state_mut().players.p1.hero.health = 1;
        s.activate(FLASK, json!({ "ability": "pour", "targets": pick::hero("p1") }));
        assert!(
            s.state().pending.is_none(),
            "radiant {radiant}: the declared target leaves the cast nothing to ask"
        );

        let cast: Vec<_> = s
            .events_of("cardPlayed")
            .into_iter()
            .filter_map(|event| serde_json::to_value(&event).ok())
            .filter(|event| event["defId"] == BOOK_OF_HEAL)
            .collect();
        assert_eq!(
            cast.len(),
            1,
            "radiant {radiant}: the Flask's Activate casts one Classic #3 Book of Heal"
        );
        assert_eq!(
            query::hero_of(s.state(), PlayerId::P1).health,
            1 + heal_of(radiant),
            "radiant {radiant}: the hero is healed by the Book's own heal, its face matching the Flask's"
        );
    }
}
