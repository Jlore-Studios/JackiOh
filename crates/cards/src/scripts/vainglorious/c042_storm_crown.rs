//! SPEC §8.16 VG #42 Storm Crown (R5865100, R5865217, R5865850). Aura: the first attack its controller
//! declares each turn deals `bonus` (5, Radiant 10) more, and the attacker has Pierce and First Strike
//! (Radiant also Trample) for the turn (`StaticFlags.first_attack_rider`, no crit).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-042";

/// The faces' printed `bonus`.
const BONUS: i32 = 5;
const RADIANT_BONUS: i32 = 10;

fn crown(radiant: bool) -> Script {
    let mut keywords = vec![Keyword::Pierce, Keyword::FirstStrike];
    if radiant {
        keywords.push(Keyword::Trample);
    }
    Script {
        static_flags: Some(StaticFlags {
            first_attack_rider: Some(FirstAttackRider {
                damage: Some(if radiant { RADIANT_BONUS } else { BONUS }),
                keywords,
                ..FirstAttackRider::default()
            }),
            ..StaticFlags::default()
        }),
        preview: Some(crate::live_counts::first_attack()),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: crown(false),
        radiant: crown(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const TRAP: &str = crate::scripts::felinors_vs_humans::c124_false_positive::ID;

    fn board(radiant: bool) -> Scenario {
        let unit = json!({ "def": VANILLA, "position": "ATK" });
        let mut s = crate::scenario(json!({
            "seed": "storm-crown",
            "p1": { "field": [unit.clone(), unit], "backrow": [{ "def": ID, "radiant": radiant }],
                    "hand": [FILLER], "library": crate::filler(4) },
            "p2": { "hand": [FILLER, TRAP], "library": crate::filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn dealt(s: &mut Scenario, lane: i32) -> i32 {
        let attacker = s.unit_at(P1, lane).id;
        let before = s.state().players[P2].hero.health;
        s.attack(attacker.as_str(), "hero");
        before - s.state().players[P2].hero.health
    }

    fn has(s: &Scenario, lane: i32, kind: KeywordKind) -> bool {
        let unit = s.unit_at(P1, lane);
        has_keyword(
            &jackioh_engine::layers::unit_view(s.state(), &unit).keywords,
            kind,
        )
    }

    #[test]
    fn base_the_first_attack_deals_five_more_with_pierce_and_first_strike() {
        let mut s = board(false);
        assert_eq!(dealt(&mut s, 1), 4 + 5);
        assert!(has(&s, 1, KeywordKind::Pierce));
        assert!(has(&s, 1, KeywordKind::FirstStrike));
        assert!(!has(&s, 1, KeywordKind::Trample));
        assert_eq!(dealt(&mut s, 2), 4);
        assert!(!has(&s, 2, KeywordKind::Pierce));
    }

    #[test]
    fn radiant_the_first_attack_deals_ten_more_and_also_tramples() {
        let mut s = board(true);
        assert_eq!(dealt(&mut s, 1), 4 + 10);
        assert!(has(&s, 1, KeywordKind::Pierce));
        assert!(has(&s, 1, KeywordKind::Trample));
        assert!(has(&s, 1, KeywordKind::FirstStrike));
        assert_eq!(dealt(&mut s, 2), 4);
    }

    /// The bonus is the main hit's: it empties Force Projector's pool, so the Cleave beside lands whole.
    #[test]
    fn r5865217_the_forecast_spends_the_pool_on_the_bonus_before_the_cleave() {
        const WALL: &str = "stand-in (1) 0/99";
        const PROJECTOR: &str = "stinkyscapeplus-042";
        let mut s = crate::scenario(json!({
            "seed": "storm-crown-pool",
            "p1": { "field": [{ "def": "core-t-rush", "radiant": true, "position": "ATK" }], "backrow": [{ "def": ID }],
                    "hand": [FILLER], "library": crate::filler(4) },
            "p2": { "field": [WALL, WALL], "backrow": [{ "def": PROJECTOR, "radiant": true }],
                    "hand": [FILLER], "library": crate::filler(4) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        let (rush, struck, beside) = (s.unit_at(P1, 1), s.unit_at(P2, 1), s.unit_at(P2, 2));
        let read = jackioh_engine::query::combat_forecast(s.state(), P1).attacks;
        let read = read.iter().find(|entry| entry.target_id == struck.id).expect("listed").clone();
        s.attack(&rush, &struck);
        assert_eq!((read.dealt, read.splash[0].dealt), (6 + 5 - 10, 6));
        assert_eq!((s.card(&struck).damage, s.card(&beside).damage), (6 + 5 - 10, 6));
    }

    #[test]
    fn r5865217_a_first_attack_false_positive_cancels_leaves_no_bonus() {
        let mut s = board(false);
        s.end_turn();
        s.state_mut().players[P2].mana.current = 10;
        s.play(TRAP, json!({}));
        s.end_turn();
        assert_eq!(dealt(&mut s, 1), 0, "False Positive cancels it");
        // The Freeze False Positive also gives, so the Unit can attack next turn.
        let canceled = s.unit_at(P1, 1).id;
        s.card_mut(canceled.as_str()).frozen = None;
        assert_eq!(dealt(&mut s, 2), 4, "the turn's first attack is spent");
        s.end_turn().end_turn();
        assert_eq!(dealt(&mut s, 2), 4 + 5);
        assert_eq!(dealt(&mut s, 1), 4);
    }
}
