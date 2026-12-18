//! SPEC §8.16 VG #209 Skill Based Match Making (R7771000, R7771001, R7771002).
//! A ranked Field Spell (`Script.ranks`): the rank system on while it stands, its controller's Units
//! BOOSTED `RANK_BOOST` (1, Radiant 3), and the fight by rank as a Unit attacks a Unit; the engine's
//! `ranks.rs` runs every rule. The helpers here are the five ranked Field Spells' (#209 to #213).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-209";

pub fn boosted(radiant: bool) -> RankText {
    RankText::boosting(radiant)
}

pub fn ranked(text: RankText) -> Script {
    Script {
        ranks: Some(text),
        ..Script::default()
    }
}

pub fn fights(text: RankText) -> RankText {
    RankText { fight: true, ..text }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: ranked(fights(boosted(false))),
        radiant: ranked(fights(boosted(true))),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::testing::*;

    pub(crate) const UNIT: &str = "stand-in (1) 3/6";

    pub(crate) fn standing(def: &str, radiant: bool) -> Value {
        json!({ "def": def, "faceUp": true, "radiant": radiant })
    }

    pub(crate) fn ranked_board(id: &str, radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": "ranked",
            "active": "p1",
            "p1": { "field": [UNIT, UNIT], "backrow": [standing(id, radiant)], "library": filler(4) },
            "p2": { "field": [UNIT, UNIT], "library": filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    pub(crate) fn set_rank(s: &mut Scenario, id: &str, rank: i32) {
        s.card_mut(id).rank = Some(rank);
    }

    pub(crate) fn rank(s: &Scenario, id: &str) -> Option<i32> {
        rank_of(s.state(), s.card(id))
    }

    pub(crate) fn zone_of(s: &Scenario, id: &str) -> ZoneName {
        s.card(id).zone.z()
    }

    #[test]
    fn declares_its_boost() {
        let def = crate::card_def(ID);
        assert_eq!(js(&def.params), json!([{ "key": "boost", "base": RANK_BOOST.base, "radiant": RANK_BOOST.radiant, "better": "up", "step": 1, "min": 1 }]));
    }

    #[test]
    fn r7771001_its_controllers_units_are_boosted_one_rank_and_three_radiant() {
        for (radiant, boost) in [(false, RANK_BOOST.base), (true, RANK_BOOST.radiant)] {
            let mut s = ranked_board(ID, radiant);
            let mine = s.unit_at(P1, 1).id;
            let theirs = s.unit_at(P2, 1).id;
            set_rank(&mut s, &mine, 4);
            set_rank(&mut s, &theirs, 4);
            assert_eq!(rank(&s, &mine), Some(4 + boost));
            assert_eq!(rank(&s, &theirs), Some(4), "the enemy's are not BOOSTED");
        }
    }

    #[test]
    fn r7771002_the_lower_ranked_unit_is_destroyed_before_combat() {
        let mut s = ranked_board(ID, false);
        let a = s.unit_at(P1, 1).id;
        let d = s.unit_at(P2, 1).id;
        set_rank(&mut s, &a, 2);
        set_rank(&mut s, &d, 5);
        s.attack(a.as_str(), d.as_str());
        assert_eq!(zone_of(&s, &a), ZoneName::Graveyard, "rank 3 against 5");
        assert_eq!(s.card(&d).damage, 0, "no combat");
    }

    #[test]
    fn r7771002_the_combat_forecast_reads_the_fight() {
        let mut s = ranked_board(ID, false);
        let a = s.unit_at(P1, 1).id;
        let d = s.unit_at(P2, 1).id;
        set_rank(&mut s, &a, 6);
        set_rank(&mut s, &d, 2);
        let forecast = jackioh_engine::query::combat_forecast(s.state(), P1);
        let entry = must(
            forecast.attacks.into_iter().find(|entry| entry.attacker_id == a && entry.target_id == d),
            "the attack's forecast",
        );
        assert!(entry.kills && entry.survives);
        assert_eq!((entry.dealt, entry.taken), (0, 0), "no combat");
        s.attack(a.as_str(), d.as_str());
        assert_eq!(zone_of(&s, &d), ZoneName::Graveyard);
        assert_eq!(s.card(&a).damage, 0);
    }

    #[test]
    fn r7771002_a_tie_is_won_by_its_controllers_unit() {
        let mut s = ranked_board(ID, false);
        let a = s.unit_at(P1, 1).id;
        let d = s.unit_at(P2, 1).id;
        set_rank(&mut s, &a, 4);
        set_rank(&mut s, &d, 5);
        s.attack(a.as_str(), d.as_str());
        assert_eq!(zone_of(&s, &d), ZoneName::Graveyard, "5 against 5: #209's side wins");
        assert_eq!(zone_of(&s, &a), ZoneName::Field);
    }
}
