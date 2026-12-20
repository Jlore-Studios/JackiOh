//! R7998000: VG #105 and #119 were banned for R7985001's panic; facing a Hoarder and a hidden card, the AI
//! spends either with no panic.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, is_legal, register_cards, scenario};

const HIGH_ROLLING: &str = "vainglorious-105";
const SOULFIRE: &str = "vainglorious-119";
const CRYSTAL_HOARDER: &str = "vainglorious-103";
const SHEEPISH: &str = "core-041";
const VANILLA: &str = "core-008";

fn facing_a_hoarder(seed: &str, card: &str, radiant: bool, mana: i32) -> GameState {
    register_cards();
    let library = json!([VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA]);
    scenario(json!({
        "seed": seed,
        "p1": { "hand": [{ "def": card, "radiant": radiant }], "mana": mana, "library": library },
        "p2": {
            "hand": [VANILLA],
            "field": [{ "def": CRYSTAL_HOARDER, "lane": 3 }],
            "backrow": [SHEEPISH],
            "library": library,
        },
    }))
    .state()
    .clone()
}

fn spends_it_cleanly(card: &str, mana: i32) {
    for radiant in [false, true] {
        let seed = format!("r7998000-{card}-{radiant}");
        let state = facing_a_hoarder(&seed, card, radiant, mana);
        let id = state.players[AI].hand[0].id.clone();
        let decision = decide(&state, AI, &mut AiOptions::new(create_rng(&seed, 0))).expect("the AI acts");
        assert_eq!(decision.first_sim_panic, None, "{card}, radiant {radiant}");
        assert_eq!(decision.stats.sim_panics, 0, "{card}, radiant {radiant}");
        assert!(is_legal(&state, AI, &decision.action));
        // Radiant Soulfire may be Disenchanted first, for its Flashback.
        assert!(
            matches!(&decision.action, ActionBody::Play { instance_id, .. } | ActionBody::Disenchant { instance_id }
                if *instance_id == id),
            "{card} spent, radiant {radiant}: {:?}",
            decision.action
        );
    }
}

#[test]
fn r7998000_the_ai_plays_high_rolling_initiate_facing_a_hoarder_and_a_hidden_card_with_no_panic() {
    spends_it_cleanly(HIGH_ROLLING, 3);
}

#[test]
fn r7998000_the_ai_spends_soulfire_facing_a_hoarder_and_a_hidden_card_with_no_panic() {
    spends_it_cleanly(SOULFIRE, 1);
}
