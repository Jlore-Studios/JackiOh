//! SPEC §8.18 BG #1 Plagiarized: Crash Test Dummy (R9249052, R9249053, R9249054).
//! A rewrite of FvH #120 for a board no hero stands on: its Death is one hit on a random enemy Unit still
//! standing (R59, E37).

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-001";

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(hook(|ctx| {
            let damage = param(&*ctx, "damage");
            vec![damage_split(json_as(json!({
                "amount": damage,
                "perHit": damage,
                "among": "enemyUnits",
            })))]
        })),
        ..Script::default()
    };
    // The same script: the Radiant face's 4 is its declared `damage`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// Destroyed beside two enemy 1/9s, it hits one of them for the whole `hit`.
    fn crashed(radiant: bool, hit: i32) {
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant)], "hand": [HIT_JOB], "mana": 10, "library": crate::filler(4) },
            "p2": { "field": ["stand-in (1) 1/9", "stand-in (1) 1/9"], "library": crate::filler(4) },
        }));
        let heroes = (s.state().players[P1].hero.health, s.state().players[P2].hero.health);
        let dummy = s.unit_at(P1, 1);
        assert!(has_keyword(&s.stats(&dummy).keywords, KeywordKind::Taunt));
        s.play(HIT_JOB, pick::targets(pick::instance(&dummy)));
        s.expect_in_zone(&dummy, "graveyard");
        let mut left: Vec<i32> = [1, 2].map(|lane| s.stats(s.unit_at(P2, lane)).health).to_vec();
        left.sort_unstable();
        assert_eq!(left, [9 - hit, 9], "one Unit takes the whole hit");
        s.expect_health(P1, heroes.0);
        s.expect_health(P2, heroes.1);
    }

    #[test]
    fn base_death_deals_2_to_one_enemy_unit() {
        crashed(false, 2);
    }

    #[test]
    fn radiant_death_deals_4_to_one_enemy_unit() {
        crashed(true, 4);
    }

    /// R9249053: the name alone is the card it rewrites; its id is itself.
    #[test]
    fn r9249053_a_shared_name_means_the_original() {
        let s = scenario(json!({ "p1": { "field": ["Plagiarized: Crash Test Dummy", ID] } }));
        let defs = [1, 2].map(|lane| s.card(s.unit_at(P1, lane)).def_id.clone());
        assert_eq!(defs, ["felinorsvshumans-120", ID]);
    }

    #[test]
    fn with_no_enemy_unit_its_death_hits_nobody() {
        let mut s = scenario(json!({
            "p1": { "field": [ID], "hand": [HIT_JOB], "mana": 10, "library": crate::filler(4) },
            "p2": { "library": crate::filler(4) },
        }));
        let health = s.state().players[P2].hero.health;
        let dummy = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&dummy)));
        s.expect_in_zone(&dummy, "graveyard");
        s.expect_health(P2, health);
    }
}
