//! Stinkyscape #78 Ozark (SPEC §8.10 row 78, R1872001, R1841002, R3869002, R1086, R77, R1751000, R469, R129, R1852001, R1852000).
//! `equip_picks`: a random pick from the Miners (`query::miners`; named by id through v0.6.2b): a
//! fresh copy fused straight into this, with no hand, play or Cry, its Activate with it. Radiant picks
//! twice, each on its Radiant face, the second from the Miners it does not hold yet. Off the field,
//! Immutable, or holding every Miner, nothing. No Starship Piece, and its Miners, each a piece, leave
//! it none (a Fuse keeps the keyword only from the card it keeps), so its death fuses nothing.

use jackioh_engine::effects::equip_picks;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-078";

/// Radiant picks twice.
const RADIANT_PICKS: i32 = 2;

/// R1872001: equip a random [Radiant] Miner into this[, twice].
fn prospect(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            let mut args = json!({ "query": crate::query::miners(), "pick": "random" });
            if radiant {
                args["times"] = json!(RADIANT_PICKS);
                args["radiant"] = json!(true);
            }
            vec![equip_picks(json_as(args))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: prospect(false),
        radiant: prospect(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weapon_board;
    use jackioh_engine::testkit::*;

    /// R3869002, R5680001, R5677000: the Miner pool, S #62 to S #66 and, since Stinkyscape++ ships, S++ #13
    /// to #18, pinned so a change to it is deliberate.
    const MINERS: [&str; 11] = [
        "stinkyscape-062",
        "stinkyscape-063",
        "stinkyscape-064",
        "stinkyscape-065",
        "stinkyscape-066",
        "stinkyscapeplusplus-013",
        "stinkyscapeplusplus-014",
        "stinkyscapeplusplus-015",
        "stinkyscapeplusplus-016",
        "stinkyscapeplusplus-017",
        "stinkyscapeplusplus-018",
    ];

    #[test]
    fn r3869002_r5677000_the_miner_pool_is_the_eleven_tagged_miners_in_catalog_order() {
        crate::register_all();
        let pool = with_pool_shift(0, || crate::query::pool_ids(&crate::query::miners()));
        assert_eq!(pool, MINERS.map(str::to_string).to_vec());
    }

    const P1: PlayerId = PlayerId::P1;

    const FILLER: &str = "core-005"; // Stockpile
    const HIT_JOB: &str = "core-016"; // Hit Job

    /// p1 plays the Ozark into lane 1; returns the scenario and its id.
    fn prospected(radiant: bool, seed: &str) -> (Scenario, String) {
        let mut s = weapon_board(seed, json!({ "hand": [{ "def": ID, "radiant": radiant }], "mana": 10 }), json!({}));
        s.play(ID, json!({ "zone": 1 }));
        let host = s.unit_at(P1, 1).id;
        (s, host)
    }

    fn miners_in(s: &Scenario, host: &str) -> Vec<String> {
        self_def_ids(Some(s.state()), &s.card(host).def_id)
            .into_iter()
            .filter(|id| MINERS.contains(&id.as_str()))
            .collect()
    }

    fn fusions(s: &Scenario) -> usize {
        s.last_events()
            .iter()
            .filter(|event| event.event_type() == GameEventType::Fused)
            .count()
    }

    #[test]
    fn r1872001_its_cry_equips_one_random_miner_with_its_activate_and_leaves_it_no_piece() {
        let (mut s, host) = prospected(false, "s078");
        assert!(s.state().pending.is_none(), "a random pick asks nothing");
        assert_eq!(fusions(&s), 1);
        let miners = miners_in(&s, &host);
        assert_eq!(miners.len(), 1, "{miners:?}");
        // R77: a plain host takes its Miner's base health.
        let gained = crate::card_def(&miners[0]).base.health.unwrap_or_default();
        s.expect_stats(host.as_str(), json!({ "attack": 4, "health": 4 + gained }));
        // R1852001: the Miner is a piece, the kept Ozark none.
        assert!(!unit_has(s.state(), s.card(host.as_str()), KeywordKind::StarshipPiece));
        s.activate(host.as_str(), json!({ "ability": "mine" }));
        assert_eq!(resources_in_hand_of(s.state(), P1).len(), 1);
        // R60: the pick replays from the seed.
        let (again, other) = prospected(false, "s078");
        assert_eq!(miners_in(&again, &other), miners);
    }

    /// Enough seeds that each of the eleven Miners comes up (24 did for five, before Stinkyscape++ shipped).
    const PICK_SEEDS: usize = 96;

    #[test]
    fn r1841002_the_pick_is_drawn_from_every_miner() {
        let mut seen: IndexSet<String> = IndexSet::new();
        for seed in 0..PICK_SEEDS {
            let (s, host) = prospected(false, &format!("s078-{seed}"));
            seen.extend(miners_in(&s, &host));
        }
        assert_eq!(seen.len(), MINERS.len(), "{seen:?}");
    }

    #[test]
    fn radiant_8_8_and_two_different_radiant_miners() {
        for seed in 0..8 {
            let (mut s, host) = prospected(true, &format!("s078-radiant-{seed}"));
            assert!(s.state().pending.is_none());
            assert_eq!(fusions(&s), 2);
            let miners = miners_in(&s, &host);
            assert_eq!(miners.len(), 2, "{miners:?}");
            assert_ne!(miners[0], miners[1]);
            let gained: i32 = miners
                .iter()
                .map(|id| crate::card_def(id).radiant.health.unwrap_or_default())
                .sum();
            s.expect_stats(host.as_str(), json!({ "attack": 8, "health": 8 + gained }));
            assert!(!unit_has(s.state(), s.card(host.as_str()), KeywordKind::StarshipPiece));
        }
    }

    #[test]
    fn its_death_fuses_nothing_it_is_no_starship_piece() {
        let mut s = crate::scenario(json!({
            "p1": { "hand": [HIT_JOB, FILLER], "field": [ID], "library": crate::filler(4) },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        let me = s.card(ID).clone();
        assert!(!unit_has(s.state(), &me, KeywordKind::StarshipPiece));
        s.play(HIT_JOB, json!({ "targets": pick::instance(&me) }));
        s.expect_in_zone(&me, "graveyard");
        assert!(dormant_starship_of(s.state(), P1).is_none(), "no Dormant Starship");
        assert!(!s.events().iter().any(|event| matches!(event, GameEvent::StarshipFused { .. })));
    }

    #[test]
    fn its_death_holding_a_miner_fuses_nothing() {
        // R1852001: the held Miner is a piece, the fusion keeps the Ozark, which is none.
        let mut s = weapon_board(
            "s078-death",
            json!({ "hand": [ID, HIT_JOB], "mana": 10 }),
            json!({}),
        );
        s.play(ID, json!({ "zone": 1 }));
        let host = s.unit_at(P1, 1);
        assert_eq!(miners_in(&s, &host.id).len(), 1);
        s.play(HIT_JOB, json!({ "targets": pick::instance(&host) }));
        s.expect_in_zone(&host, "graveyard");
        assert!(dormant_starship_of(s.state(), P1).is_none(), "no Dormant Starship");
    }
}
