//! SPEC §8.16 VG #210 Unit Mastery (R7771000, R7771001, R7771003).
//! A ranked Field Spell (#209's helpers): its controller's Units BOOSTED, and every Unit on the field has its
//! rank's bonus effect (`RANK_BONUSES`) while it stands; the engine's `ranks.rs` runs every rule.

use jackioh_engine::prelude::*;

use crate::scripts::vainglorious::c209_skill_based_match_making::{boosted, ranked};

pub const ID: &str = "vainglorious-210";

pub fn bonuses(text: RankText) -> RankText {
    RankText { bonus: true, ..text }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: ranked(bonuses(boosted(false))),
        radiant: ranked(bonuses(boosted(true))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scripts::vainglorious::c209_skill_based_match_making::tests::{ranked_board, set_rank};
    use crate::testing::*;
    use jackioh_engine::layers::unit_has;

    #[test]
    fn r7771003_every_unit_has_its_ranks_bonus_effect() {
        let mut s = ranked_board(ID, false);
        let mine = s.unit_at(P1, 1).id;
        let theirs = s.unit_at(P2, 1).id;
        set_rank(&mut s, &mine, 1);
        set_rank(&mut s, &theirs, 2);
        assert!(unit_has(s.state(), s.card(&mine), KeywordKind::Rush), "rank 1 BOOSTED to 2: Getting There's Rush");
        assert!(unit_has(s.state(), s.card(&theirs), KeywordKind::Rush), "the enemy's rank 2 too");
    }

    #[test]
    fn r7771001_radiant_boosts_three_ranks() {
        let mut s = ranked_board(ID, true);
        let mine = s.unit_at(P1, 1).id;
        set_rank(&mut s, &mine, 0);
        assert_eq!(rank_of(s.state(), s.card(&mine)), Some(RANK_BOOST.radiant));
        assert!(unit_has(s.state(), s.card(&mine), KeywordKind::Armor), "rank 3: Rock Solid's Armor");
    }

    #[test]
    fn r7771001_a_buffed_boost_gives_the_ranks_it_reads() {
        let mut s = ranked_board(ID, false);
        let mine = s.unit_at(P1, 1).id;
        set_rank(&mut s, &mine, 2);
        assert!(!unit_has(s.state(), s.card(&mine), KeywordKind::Frenzy), "PREMISE: rank 3 has no Frenzy");
        step_param(s.card_mut(ID), "boost", 2);
        let boost = RANK_BOOST.base + 2;
        let read = params_view(s.state(), s.card(ID)).and_then(|numbers| numbers.get("boost").copied());
        assert_eq!(read, Some(boost), "the number the card reads");
        assert_eq!(rank_of(s.state(), s.card(&mine)), Some(2 + boost));
        assert!(unit_has(s.state(), s.card(&mine), KeywordKind::Frenzy), "rank 5: Got Swagger's Frenzy");
    }
}
