//! Stinkyscape #80 Galaxy (SPEC §8.10 row 80, §6.3, R101, R767000, R366, R1872003, R1841002, R3869002, R469, R1086, R77, R1751000, R1852001, R1852000).
//! Tribute 3 is the play validator's, read off `staticFlags.tribute` (R366); `script_v0_6_9n` keeps
//! Tribute 2 for replays (R767000). `equip_picks` from the Miners (`query::miners`; named by id through
//! v0.6.2b), each pick a fresh Radiant-face copy fused straight into this, its Activate with it: two
//! Discovers of three in turn, the second without the first; Radiant fuses every Miner in catalog order,
//! mk1 first, asking nothing (five until Stinkyscape++ shipped, eleven since, R5677000). No Starship
//! Piece, and its Miners, each a piece, leave it none, so its death fuses nothing.

use jackioh_engine::effects::equip_picks;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-080";

/// Tribute 3 (R101).
const TRIBUTE: i32 = 3;
/// Tribute 2, through v0.6.9n.
const TRIBUTE_V0_6_9G: i32 = 2;

/// Discover 2.
const PICKS: i32 = 2;

fn tribute(units: i32) -> Option<StaticFlags> {
    Some(StaticFlags {
        tribute: Some(units),
        ..StaticFlags::default()
    })
}

pub fn script() -> CardScripts {
    galaxy(TRIBUTE)
}

/// R767000: through v0.6.9n it was Tribute 2; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_6_9n() -> CardScripts {
    galaxy(TRIBUTE_V0_6_9G)
}

/// Both faces, played for `units` Units.
fn galaxy(units: i32) -> CardScripts {
    let base = Script {
        static_flags: tribute(units),
        cry: Some(hook(|_ctx| {
            vec![equip_picks(json_as(json!({
                "query": crate::query::miners(),
                "times": PICKS,
                "radiant": true,
            })))]
        })),
        ..Script::default()
    };
    // R1872003: a Radiant copy of every Miner, one by one, mk1 to v5.
    let radiant = Script {
        static_flags: tribute(units),
        cry: Some(hook(|_ctx| {
            crate::query::pool_ids(&crate::query::miners())
                .iter()
                .map(|miner| {
                    equip_picks(json_as(json!({
                        "query": { "defId": miner },
                        "pick": "random",
                        "radiant": true,
                    })))
                })
                .collect()
        })),
        ..Script::default()
    };
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weapon_board;
    use jackioh_engine::effects::EQUIP_PICK_STEP;
    use jackioh_engine::play_choices::tribute_cost_of;
    use jackioh_engine::testkit::*;

    /// R5680001, R5677000: the Miner pool, S #62 to S #66 and, since Stinkyscape++ ships, S++ #13 to #18, pinned
    /// so a change to it is deliberate.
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

    const P1: PlayerId = PlayerId::P1;

    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const FILLER: &str = "core-005"; // Stockpile
    const HIT_JOB: &str = "core-016"; // Hit Job

    /// `MINERS[..ONE_RESOURCE_MINERS]`, S #62 to #66, are the Miners whose Activate gains one Resource
    /// (R1872000): S++ #15 and #16 gain several and S++ #13 and #14 Discover one.
    const ONE_RESOURCE_MINERS: usize = 5;

    /// p1 plays the Galaxy into lane 4, its three Vanillas the Tribute.
    fn played(radiant: bool) -> (Scenario, String) {
        played_on("s080", radiant)
    }

    /// `played` on `seed`.
    fn played_on(seed: &str, radiant: bool) -> (Scenario, String) {
        let mut s = weapon_board(
            seed,
            json!({ "hand": [{ "def": ID, "radiant": radiant }], "field": [VANILLA, VANILLA, VANILLA], "mana": 10 }),
            json!({}),
        );
        let tributes = [1, 2, 3].map(|lane| s.unit_at(P1, lane).id);
        s.play(ID, json!({ "zone": 4, "tributes": tributes }));
        let host = s.unit_at(P1, 4).id;
        (s, host)
    }

    fn radiant_health(id: &str) -> i32 {
        crate::card_def(id).radiant.health.unwrap_or_default()
    }

    /// #3142: 2/2 base and 4/4 Radiant: the base face before any Miner is fused in (its Discover is
    /// open), the Radiant one as printed (it fuses every Miner at once).
    #[test]
    fn it_is_2_2_and_radiant_4_4() {
        let (s, host) = played(false);
        assert!(s.state().pending.is_some(), "the Discover is open: nothing is fused yet");
        let first = s.stats(host.as_str());
        assert_eq!((first.attack, first.health), (2, 2));
        let printed = crate::card_def(ID);
        assert_eq!((printed.radiant.attack, printed.radiant.health), (Some(4), Some(4)));
    }

    /// Tribute 3: two Units no longer pay it.
    #[test]
    fn r101_it_needs_tribute_3() {
        let mut s = weapon_board(
            "s080-tribute",
            json!({ "hand": [ID], "field": [VANILLA, VANILLA, VANILLA] }),
            json!({}),
        );
        assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE);
        let [first, second, third] = [1, 2, 3].map(|lane| s.unit_at(P1, lane).id);
        s.expect_refused(|s| s.play(ID, json!({ "zone": 4 })));
        s.expect_refused(|s| s.play(ID, json!({ "zone": 4, "tributes": [first.as_str()] })));
        s.expect_refused(|s| s.play(ID, json!({ "zone": 4, "tributes": [first.as_str(), second.as_str()] })));
        s.play(ID, json!({ "zone": 4, "tributes": [first.as_str(), second.as_str(), third.as_str()] }));
        s.expect_in_zone(ID, "field");
    }

    /// R767000: through v0.6.9n two Units paid it.
    #[test]
    fn r767000_the_script_kept_for_v0_6_9n_needs_tribute_2() {
        crate::under_kept(ID, script_v0_6_9n(), || {
            let mut s = weapon_board(
                "s080-kept",
                json!({ "hand": [ID], "field": [VANILLA, VANILLA, VANILLA] }),
                json!({}),
            );
            assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE_V0_6_9G);
            let [first, second] = [1, 2].map(|lane| s.unit_at(P1, lane).id);
            s.play(ID, json!({ "zone": 4, "tributes": [first.as_str(), second.as_str()] }));
            s.expect_in_zone(ID, "field");
            assert!(s.unit(P1, 3).is_some(), "the third Unit stays");
        });
    }

    #[test]
    fn r1872003_its_cry_discovers_two_radiant_miners_in_turn_and_equips_each() {
        // The Miners offered are the roll's (R380), and `"mine"` is the first fused Miner's Activate
        // (`activation_decls`), so the seed is one whose picks below each gain one Resource.
        let one_resource = &MINERS[..ONE_RESOURCE_MINERS];
        let seed = seed_where("s080", |seed| {
            let (mut s, _) = played_on(seed, false);
            (0..PICKS).all(|_| {
                let Some(first) = s.prompt_modes().first().cloned() else {
                    return false;
                };
                if !one_resource.contains(&first.as_str()) {
                    return false;
                }
                s.answer(json!(first));
                true
            })
        });
        let (mut s, host) = played_on(&seed, false);
        let mut held: Vec<String> = Vec::new();
        for _ in 0..PICKS {
            let pending = s.state().pending.clone().expect("a Discover is open");
            assert_eq!((pending.kind, pending.player_id), (PromptKind::Discover, P1));
            assert_eq!(pending.resume.step, EQUIP_PICK_STEP);
            let offered = s.prompt_modes();
            assert_eq!(offered.len(), DISCOVER_OPTIONS as usize, "{offered:?}");
            assert!(offered.iter().all(|id| MINERS.contains(&id.as_str()) && !held.contains(id)), "{offered:?}");
            let before = s.stats(host.as_str()).health;
            s.answer(json!(offered[0]));
            // R469: a Radiant pick lends its Radiant face to the plain host.
            assert_eq!(s.stats(host.as_str()).health, before + radiant_health(&offered[0]));
            held.push(offered[0].clone());
        }
        assert!(s.state().pending.is_none());
        // R1852001: each Miner is a piece, the kept Galaxy none.
        assert!(!unit_has(s.state(), s.card(host.as_str()), KeywordKind::StarshipPiece));
        s.activate(host.as_str(), json!({ "ability": "mine" }));
        assert_eq!(resources_in_hand_of(s.state(), P1).len(), 1);
    }

    #[test]
    fn r1872003_radiant_4_4_and_every_radiant_miner_fused_in_catalog_order_asking_nothing() {
        // The Radiant face rolls nothing: it fuses the whole Miner pool in order (R3869002).
        let (mut s, host) = with_pool_shift(0, || played(true));
        assert!(s.state().pending.is_none());
        let fusions = s
            .last_events()
            .iter()
            .filter(|event| event.event_type() == GameEventType::Fused)
            .count();
        assert_eq!(fusions, MINERS.len());
        let gained: i32 = MINERS.iter().map(|id| radiant_health(id)).sum();
        s.expect_stats(host.as_str(), json!({ "attack": 4, "health": 4 + gained }));
        let mut held: Vec<String> = self_def_ids(Some(s.state()), &s.card(host.as_str()).def_id)
            .into_iter()
            .filter(|id| MINERS.contains(&id.as_str()))
            .collect();
        held.sort();
        assert_eq!(held, MINERS.map(String::from).to_vec(), "one of each");
        let mut order: Vec<String> = Vec::new();
        for event in s.last_events() {
            if let GameEvent::Fused { def_id, .. } = event {
                let added: Vec<String> = self_def_ids(Some(s.state()), def_id)
                    .into_iter()
                    .filter(|id| MINERS.contains(&id.as_str()) && !order.contains(id))
                    .collect();
                assert_eq!(added.len(), 1, "{added:?}");
                order.extend(added);
            }
        }
        assert_eq!(order, MINERS.map(String::from).to_vec());
        assert!(!unit_has(s.state(), s.card(host.as_str()), KeywordKind::StarshipPiece));
    }

    /// `radiant`'s Galaxy in p1's lane 1 (no Cry: set up there), destroyed by a Hit Job.
    fn destroyed(radiant: bool) -> Scenario {
        let mut s = crate::scenario(json!({
            "p1": {
                "hand": [HIT_JOB, FILLER],
                "field": [{ "def": ID, "radiant": radiant }],
                "library": crate::filler(4),
            },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        let me = s.card(ID).clone();
        assert!(!unit_has(s.state(), &me, KeywordKind::StarshipPiece));
        s.play(HIT_JOB, json!({ "targets": pick::instance(&me) }));
        s.expect_in_zone(&me, "graveyard");
        s
    }

    #[test]
    fn its_death_fuses_nothing_it_is_no_starship_piece() {
        let s = destroyed(false);
        assert!(dormant_starship_of(s.state(), P1).is_none(), "no Dormant Starship");
        assert!(!s.events().iter().any(|event| matches!(event, GameEvent::StarshipFused { .. })));
    }

    #[test]
    fn radiant_its_death_fuses_nothing() {
        let s = destroyed(true);
        assert!(dormant_starship_of(s.state(), P1).is_none(), "no Dormant Starship");
    }
}
