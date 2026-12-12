//! R6823000 (issue #6823): a card's AI competence (`ai_competence`), read off its complexity level
//! (R5558000) and the shadow-ban sweep's verdict (R186, R390).

use jackioh_ai::*;
use jackioh_engine::{CatalogQueryArgs, Complexity, complexity_of, query};

use super::support::register_cards;

#[test]
fn r6823000_a_vanilla_unit_is_full_competence() {
    register_cards();
    for id in ["core-008", "felinorsvshumans-013"] {
        let competence = ai_competence(id).unwrap_or_else(|| panic!("{id} has a figure"));
        assert_eq!(competence.level, Complexity::Simple, "{id}");
        assert_eq!(competence.sweep, SweepStanding::Clear, "{id}");
        assert_eq!(competence.percent, AI_COMPETENCE.full, "{id}");
    }
}

#[test]
fn r6823000_every_card_is_full_less_its_level_and_its_worst_verdict() {
    register_cards();
    let defs = query(&CatalogQueryArgs::default());
    assert!(defs.len() > 1000, "the catalog has {} cards", defs.len());
    let floor = AI_COMPETENCE.full - AI_COMPETENCE.busted - AI_COMPETENCE.banned;
    for def in defs {
        let competence = ai_competence(&def.id).unwrap_or_else(|| panic!("{} has a figure", def.id));
        let level = complexity_of(&def.id).expect("a level");
        let verdict = sweep_standing(&def.id);
        assert_eq!(competence.level, level, "{}", def.id);
        assert_eq!(competence.sweep, verdict, "{}", def.id);
        assert_eq!(
            competence.percent,
            AI_COMPETENCE.full - level_penalty(level) - sweep_penalty(verdict),
            "{}",
            def.id
        );
        assert!(
            (floor..=AI_COMPETENCE.full).contains(&competence.percent),
            "{}",
            def.id
        );
    }
}

#[test]
fn r6823000_a_longer_script_scores_lower() {
    let levels = Complexity::ALL;
    for pair in levels.windows(2) {
        assert!(
            level_penalty(pair[0]) < level_penalty(pair[1]),
            "{} vs {}",
            pair[0],
            pair[1]
        );
    }
    assert_eq!(level_penalty(Complexity::Simple), 0);
    assert_eq!(level_penalty(Complexity::Standard), AI_COMPETENCE.standard);
    assert_eq!(level_penalty(Complexity::Involved), AI_COMPETENCE.involved);
    assert_eq!(level_penalty(Complexity::Complicated), AI_COMPETENCE.complicated);
    assert_eq!(level_penalty(Complexity::Busted), AI_COMPETENCE.busted);
    assert_eq!(sweep_penalty(SweepStanding::Clear), 0);
    assert_eq!(sweep_penalty(SweepStanding::Watched), AI_COMPETENCE.watched);
    assert_eq!(sweep_penalty(SweepStanding::Lifted), AI_COMPETENCE.lifted);
    assert_eq!(sweep_penalty(SweepStanding::Banned), AI_COMPETENCE.banned);
    assert_eq!(
        (
            AI_COMPETENCE.full,
            AI_COMPETENCE.standard,
            AI_COMPETENCE.busted,
            AI_COMPETENCE.watched
        ),
        (100, 10, 40, 20),
        "the figure's scale (R6823000)"
    );
}

#[test]
fn r6823000_a_card_the_sweep_watched_loses_the_watch_points() {
    register_cards();
    let (id, _) = SHADOW_WATCH
        .iter()
        .find(|(id, _)| !SHADOW_UNBANNED.contains(id) && !SHADOW_BAN_IDS.contains(id))
        .expect("a watched card");
    let competence = ai_competence(id).expect("a figure");
    assert_eq!(competence.sweep, SweepStanding::Watched, "{id}");
    assert_eq!(competence.sweep_penalty, AI_COMPETENCE.watched, "{id}");
    assert_eq!(
        competence.percent,
        AI_COMPETENCE.full - level_penalty(competence.level) - AI_COMPETENCE.watched,
        "{id}"
    );
}

#[test]
fn r6823000_the_worst_verdict_counts_alone() {
    register_cards();
    // A lifted ban the latest sweep also watched takes the lifted points, never both.
    for id in SHADOW_UNBANNED {
        assert_eq!(sweep_standing(id), SweepStanding::Lifted, "{id}");
        let competence = ai_competence(id).expect("a figure");
        assert_eq!(competence.sweep_penalty, AI_COMPETENCE.lifted, "{id}");
    }
    for (id, _) in SHADOW_BAN {
        assert_eq!(sweep_standing(id), SweepStanding::Banned, "{id}");
    }
    assert!(SweepStanding::Clear < SweepStanding::Watched);
    assert!(SweepStanding::Watched < SweepStanding::Lifted);
    assert!(SweepStanding::Lifted < SweepStanding::Banned);
}

#[test]
fn r6823000_an_unlisted_definition_has_no_figure() {
    register_cards();
    assert_eq!(ai_competence("no-such-card"), None);
}
