//! SPEC §8.19 VG+ #22.2 Green Wurm (R9663000). Its Trample and the Radiant face's Frenzy are catalog data.

use jackioh_engine::prelude::*;

pub const ID: &str = "vaingloriousplus-022-2";

pub fn script() -> CardScripts {
    CardScripts::default()
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 0/3";

    fn tramples(radiant: bool, attack: i32) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "field": [{ "def": ID, "radiant": radiant }], "hand": [FILLER], "library": filler(4) },
            "p2": { "field": [BODY, BODY], "hand": [FILLER], "library": filler(4) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        let hero = s.state().players[P2].hero.health;
        let body = s.unit_at(P2, 1).id;
        s.attack(ID, body.as_str());
        assert_eq!(s.state().players[P2].hero.health, hero - (attack - 3));
        s
    }

    #[test]
    fn base_it_tramples_and_has_no_frenzy() {
        let s = tramples(false, 5);
        assert!(!has_keyword(&s.stats(ID).keywords, KeywordKind::Frenzy));
    }

    #[test]
    fn radiant_it_tramples_with_frenzy() {
        let s = tramples(true, 10);
        assert!(has_keyword(&s.stats(ID).keywords, KeywordKind::Frenzy));
    }
}
