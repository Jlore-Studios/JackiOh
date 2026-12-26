//! SPEC §8.18 BG #22 Keymaster Keenus (R9252000, R9249052, R9249053).
//! Its entry's Cry gives the keywords in the shop, to it or to the Unit it joins, so no script draws any.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-022";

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
    fn r9252000_a_combat_draws_it_no_keyword() {
        for (radiant, stats) in [(false, (2, 2)), (true, (4, 4))] {
            let s = scenario(json!({ "p1": { "field": [card_spec(ID, radiant)] } }));
            let unit = s.unit_at(P1, 1);
            let view = s.stats(&unit);
            assert_eq!((view.attack, view.health), stats);
            assert!(view.keywords.iter().all(|keyword| keyword.kind() == KeywordKind::Equip));
        }
    }
}
