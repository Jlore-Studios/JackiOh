//! SPEC §8.16 VG #17 Krul (R5865100, R2285001).
//! IA #69's `after_attack` hook: after each of its combats it gains its declared `gain` Attack (§6.3), kept
//! while it stays (R78), if it stands where it attacked from (R2285001).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-017";

pub fn script() -> CardScripts {
    let base = Script {
        after_attack: Some(hook(|ctx| {
            vec![buff(json_as(
                json!({ "target": { "of": "self" }, "attack": param(&*ctx, "gain") }),
            ))]
        })),
        ..Script::default()
    };
    // The same script: the Radiant face's +2 is its declared `gain`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const WALL: &str = "stand-in (0) 0/30";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "field": [{ "def": ID, "radiant": radiant, "lane": 1 }], "hand": [FILLER], "library": filler(4) },
            "p2": { "field": [{ "def": WALL, "lane": 1 }], "hand": [FILLER], "library": filler(4) },
        }))
    }

    fn attacks_twice_gaining(radiant: bool, printed: i32, gain: i32) {
        let mut s = board(radiant);
        let krul = s.unit_at(P1, 1).id;
        let wall = s.unit_at(P2, 1).id;
        for kind in [KeywordKind::Rush, KeywordKind::Windfury, KeywordKind::Frenzy] {
            assert!(has_keyword(&s.stats(&krul).keywords, kind));
        }
        s.attack(&krul, &wall);
        assert_eq!(s.stats(&krul).attack, printed + gain);
        // Windfury: a second attack this turn, at the raised Attack.
        s.attack(&krul, &wall);
        assert_eq!(s.stats(&krul).attack, printed + 2 * gain);
        assert_eq!(s.stats(&wall).health, 30 - printed - (printed + gain));
    }

    #[test]
    fn base_after_each_attack_it_gains_1_attack() {
        attacks_twice_gaining(false, 1, 1);
    }

    #[test]
    fn radiant_after_each_attack_it_gains_2_attack() {
        attacks_twice_gaining(true, 2, 2);
    }
}
