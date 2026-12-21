//! R6823000 (issue #6823): a card's AI competence (`ai_competence`), read off its complexity level
//! (R5558000) and the shadow-ban sweep's verdict (R186, R390). R8631000: a watch pass 2 cleared everywhere
//! takes `AI_COMPETENCE.watched_cleared`.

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
            AI_COMPETENCE.full - level_penalty(level) - card_sweep_penalty(&def.id, verdict),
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
    // R8631000: a row pass 2 did not clear everywhere, which keeps the full watch points.
    let (id, _) = SHADOW_WATCH
        .iter()
        .find(|(id, reason)| {
            !SHADOW_UNBANNED.contains(id)
                && !SHADOW_BAN_IDS.contains(id)
                && !pass_2_cleared_everywhere(reason)
        })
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

/// The `SHADOW_WATCH` reason of `id`, which must be watched and neither banned nor lifted.
fn watch_reason(id: &str) -> &'static str {
    assert_eq!(sweep_standing(id), SweepStanding::Watched, "{id}");
    SHADOW_WATCH
        .iter()
        .find(|(watched, _)| *watched == id)
        .map(|(_, reason)| *reason)
        .unwrap_or_else(|| panic!("{id} is watched"))
}

/// R8631000: Jackiestan Auctioneer's watch row reads pass 2 clearing its one at-risk tier (114 plays over 410
/// games), so it takes the cleared points, not the full watch.
#[test]
fn r8631000_a_watch_pass_2_cleared_takes_the_cleared_points() {
    register_cards();
    let id = "classic-038";
    assert!(pass_2_cleared_everywhere(watch_reason(id)), "{id}");
    let competence = ai_competence(id).expect("a figure");
    assert_eq!(competence.sweep, SweepStanding::Watched, "{id}");
    assert_eq!(competence.sweep_penalty, AI_COMPETENCE.watched_cleared, "{id}");
    assert_eq!(
        competence.percent,
        AI_COMPETENCE.full - level_penalty(competence.level) - AI_COMPETENCE.watched_cleared,
        "{id}"
    );
    assert_eq!(
        card_sweep_penalty(id, SweepStanding::Watched),
        AI_COMPETENCE.watched_cleared
    );
    assert_eq!(
        AI_COMPETENCE.watched_cleared, 10,
        "the cleared watch's points (R8631000)"
    );
}

/// R8631000: a watch row with pass 1's numbers alone (Nose Hunter's, written before #6771), one with a tier
/// pass 2 cleared beside one it did not, and one flagged by name keep the full watch points.
#[test]
fn r8631000_a_watch_pass_2_did_not_clear_takes_the_full_points() {
    register_cards();
    let pass_1_alone = "classic-015";
    assert!(!watch_reason(pass_1_alone).contains(PASS2_CLEARED));
    let mixed = SHADOW_WATCH
        .iter()
        .find(|(id, reason)| {
            reason.contains(PASS2_CLEARED)
                && !pass_2_cleared_everywhere(reason)
                && sweep_standing(id) == SweepStanding::Watched
        })
        .map(|(id, _)| *id)
        .expect("a watch row pass 2 cleared on one face or tier and not another");
    let by_name = SHADOW_WATCH
        .iter()
        .find(|(id, reason)| !reason.starts_with("at risk: ") && sweep_standing(id) == SweepStanding::Watched)
        .map(|(id, _)| *id)
        .expect("a watch row flagged by name");
    for id in [pass_1_alone, mixed, by_name] {
        assert!(!pass_2_cleared_everywhere(watch_reason(id)), "{id}");
        let competence = ai_competence(id).expect("a figure");
        assert_eq!(competence.sweep_penalty, AI_COMPETENCE.watched, "{id}");
        assert_eq!(
            card_sweep_penalty(id, SweepStanding::Watched),
            AI_COMPETENCE.watched,
            "{id}"
        );
    }
}

/// R8631000: the clause reading itself, on reasons in `sweep_verdict`'s shape: every face and tier must be
/// cleared, a pass-2 clause at risk is not, and only an `at risk:` row counts.
#[test]
fn r8631000_every_face_and_tier_must_be_cleared() {
    let one = "pass 1 affordable on 6 turns and playable on 6 over 8 games, never played";
    let cleared = |label: &str| format!("{label}: {one}; {PASS2_CLEARED}: 3 plays over 24 games");
    let at_risk_2 = "hard (Radiant): pass 2 affordable on 7 turns and playable on 7 over 24 games, never played, no play had odds 0.52 at its base face's 13 play(s) on 441 playable turns, above 0.05";
    let reason = |clauses: &[String]| format!("at risk: {}", clauses.join("; "));

    assert!(pass_2_cleared_everywhere(&reason(&[cleared("easy")])));
    assert!(pass_2_cleared_everywhere(&reason(&[
        cleared("easy (Radiant)"),
        cleared("hard")
    ])));
    assert!(!pass_2_cleared_everywhere(&reason(&[
        cleared("easy"),
        format!("hard: {one}")
    ])));
    assert!(!pass_2_cleared_everywhere(&reason(&[
        format!("hard: {one}"),
        cleared("easy")
    ])));
    assert!(!pass_2_cleared_everywhere(&reason(&[
        cleared("easy"),
        at_risk_2.to_string()
    ])));
    assert!(!pass_2_cleared_everywhere(&reason(&[format!(
        "easy: {one}; pass 2 affordable on 5 turns and playable on 5 over 24 games, played 1 time(s)"
    )])));
    assert!(!pass_2_cleared_everywhere("at risk: "));
    // No face or tier named: nothing was cleared.
    assert!(!pass_2_cleared_everywhere(&format!(
        "at risk: {PASS2_CLEARED}: 3 plays over 24 games"
    )));
    assert!(!pass_2_cleared_everywhere(&cleared("easy")));
    assert!(!pass_2_cleared_everywhere(&format!(
        "timeout: {}",
        cleared("easy")
    )));
    // A clear, lifted or banned card takes its verdict's points whatever the watch list says.
    assert_eq!(card_sweep_penalty("no-such-card", SweepStanding::Clear), 0);
    assert_eq!(
        card_sweep_penalty("classic-038", SweepStanding::Banned),
        AI_COMPETENCE.banned
    );
    assert_eq!(
        card_sweep_penalty("classic-038", SweepStanding::Lifted),
        AI_COMPETENCE.lifted
    );
}
