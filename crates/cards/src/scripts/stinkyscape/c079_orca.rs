//! Stinkyscape #79 Orca (SPEC §8.10 row 79, R1420, R1086, R77, R1751000, R1175000, R469, R81, R1857001,
//! R1852001, R4285001, R1841002, R1852000, R5680001, R3869002, R5677000, R1872002, R767000, R5700001,
//! R6510000). The Miners by tag (`query::miners`, R5680001; by id before, R3869002): the pick is a
//! fresh copy fused straight into this, its Activate with it. Radiant asks twice, the second offer once the
//! first pick is in and without it. Embiggened, the offer is Radiant (R469), the Cry reading the play's stamp
//! (R81); its (6) is past `MAX_MANA`, so it is played so only with mana an effect gave (R1857001). No
//! Starship Piece, so a Miner equipped into it leaves it none and its death fuses nothing. The Miners print
//! no Equip, which the pick never read.

use jackioh_engine::effects::equip_picks;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-079";

/// One of 2 Miners.
const OFFER: i32 = 2;

/// Radiant asks twice.
const RADIANT_PICKS: i32 = 2;

/// R1872002: choose one of 2 Miners and equip it into this[, twice], Radiant ones Embiggened.
fn trawl(picks: i32) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut args = json!({ "query": crate::query::miners(), "options": OFFER, "times": param_or(&*ctx, "miners", picks) });
            if ctx.embiggened {
                args["radiant"] = json!(true);
            }
            vec![equip_picks(json_as(args))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: trawl(1),
        radiant: trawl(RADIANT_PICKS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::effects::EQUIP_PICK_STEP;
    use crate::testing::*;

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

    fn played(radiant: bool, embiggened: bool) -> (Scenario, String) {
        let mut s = weapon_board(
            "s079",
            json!({ "hand": [card_spec(ID, radiant)], "mana": 10 }),
            json!({}),
        );
        s.play(ID, json!({ "zone": 1, "embiggen": embiggened }));
        let host = s.unit_at(P1, 1).id;
        (s, host)
    }

    /// What the Miner's Activate gains: its declared `resources` (R10343009), else one.
    fn mined(miner: &str) -> usize {
        let params = crate::card_def(miner).params.unwrap_or_default();
        params.iter().find(|param| param.key == "resources").map_or(1, |param| param.base as usize)
    }

    fn answers(s: &mut Scenario, host: &str, picks: usize, radiant_offer: bool) -> Vec<String> {
        let mut held: Vec<String> = Vec::new();
        for _ in 0..picks {
            let pending = s.state().pending.as_ref().expect("a Discover is open");
            assert_eq!((pending.kind, pending.player_id), (PromptKind::Discover, P1));
            assert_eq!(pending.resume.step, EQUIP_PICK_STEP);
            let offer = s.prompt_modes();
            assert_eq!(offer.len(), OFFER as usize, "{offer:?}");
            assert!(offer.iter().all(|id| MINERS.contains(&id.as_str()) && !held.contains(id)), "{offer:?}");
            let before = s.stats(host).health;
            s.answer(json!(offer[0]));
            let def = crate::card_def(&offer[0]);
            let gained = if radiant_offer { def.radiant.health } else { def.base.health }.unwrap_or_default();
            assert_eq!(s.stats(host).health, before + gained, "{}", offer[0]);
            held.push(offer[0].clone());
        }
        assert_no_prompt(s);
        held
    }

    /// 4/4 base and 8/8 Radiant until a Miner is equipped, since issue #8341 (1/3 and 2/6 from issue #6510,
    /// 3/1 and 6/2 before).
    #[test]
    fn it_is_4_4_and_radiant_8_8_before_its_miner() {
        for (radiant, stats) in [(false, (4, 4)), (true, (8, 8))] {
            let (s, host) = played(radiant, false);
            assert!(s.state().pending.is_some(), "the offer is open: nothing is equipped yet");
            let first = s.stats(host.as_str());
            assert_eq!((first.attack, first.health), stats, "radiant {radiant}");
        }
    }

    #[test]
    fn r4285001_its_pick_still_fuses_and_prints_no_equip() {
        crate::register_all();
        for miner in MINERS {
            let def = crate::card_def(miner);
            for face in [&def.base, &def.radiant] {
                assert!(!face.keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Equip), "{miner}");
            }
        }
        let (mut s, host) = played(false, false);
        // `answers` holds the host to the pick's health gained; the fusion is reported onto the host.
        let held = answers(&mut s, &host, 1, false);
        assert!(s.events().iter().any(|event| matches!(
            event,
            GameEvent::Fused { result_instance_id, .. } if *result_instance_id == host
        )));
        s.activate(host.as_str(), json!({ "ability": "mine" }));
        assert_eq!(resources_in_hand_of(s.state(), P1).len(), mined(&held[0]));
    }

    #[test]
    fn r1872002_its_cry_offers_two_miners_and_equips_the_one_chosen() {
        let (mut s, host) = played(false, false);
        let held = answers(&mut s, &host, 1, false);
        // No Starship Piece, and a Miner equipped into it makes it none (R1852001).
        assert!(!unit_has(s.state(), s.card(host.as_str()), KeywordKind::StarshipPiece));
        s.activate(host.as_str(), json!({ "ability": "mine" }));
        assert_eq!(resources_in_hand_of(s.state(), P1).len(), mined(&held[0]));
    }

    #[test]
    fn r1872002_r1175000_r5700001_embiggened_at_6_the_miners_offered_are_radiant() {
        let (mut s, host) = played(false, true);
        assert_eq!(s.state().players[P1].mana.current, 10 - 6);
        answers(&mut s, &host, 1, true);
    }

    #[test]
    fn radiant_6_6_and_two_offers_in_turn_the_second_without_the_first_pick() {
        let (mut s, host) = played(true, false);
        // The Radiant host wears its Miners' Radiant faces (R77).
        answers(&mut s, &host, 2, true);
        // No Starship Piece, and a Miner equipped into it makes it none (R1852001).
        assert!(!unit_has(s.state(), s.card(host.as_str()), KeywordKind::StarshipPiece));
    }
}
