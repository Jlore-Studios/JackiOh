//! SPEC §8.18 BG #21 4-mana 7/7 (R9249052, R9249053).
//! Core #25 without its Armor 7, which no Unit of the early rounds gets through. Catalog data.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-021";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    #[test]
    fn no_armor_on_either_face_and_reborn_on_the_radiant_one() {
        for (radiant, stats) in [(false, (7, 7)), (true, (14, 14))] {
            let s = scenario(json!({ "p1": { "field": [card_spec(ID, radiant)] } }));
            let unit = s.unit_at(P1, 1);
            let view = s.stats(&unit);
            assert_eq!((view.attack, view.health), stats);
            assert!(!has_keyword(&view.keywords, KeywordKind::Armor));
            assert_eq!(has_keyword(&view.keywords, KeywordKind::Reborn), radiant);
        }
    }
}
