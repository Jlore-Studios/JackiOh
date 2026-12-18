//! Meditative #39.6 Cosmic Jade (SPEC §7, §8.8 row 39.6; R8190006, R8190007, R8190008, MD-C3).
//! A hidden token (R8190008) only an Auspicious Rock's rare roll adds (R8190006). ME-JADE `add_jade` of its
//! declared `jade`, 100 (Radiant 200): from below 100 it crosses every threshold in one add, the summon at 5,
//! the ascension at 10, then at 100 its player becomes a Jade Beauty (R8190007).

use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-039-6";

fn cosmic_jade() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            vec![add_jade(json_as(json!({ "amount": param(&*ctx, "jade") })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // The same script: the Radiant face's 200 is its declared `jade`.
    let base = cosmic_jade();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// Meditative #39.6 Cosmic Jade — SPEC §8.8 row 39.6 (R8190006, R8190007).
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::effects::is_jade_beauty;

    const JADE_BEAUTY: &str = "meditative-039-5";
    const VANILLA: &str = "stand-in (1) 1/1";
    const FILLER: &str = "stand-in (0) Spell";

    fn played(radiant: bool, jade: i32) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(6) },
            "p2": { "hand": [VANILLA, FILLER], "library": filler(6) },
        }));
        if jade > 0 {
            s.state_mut().players.p1.jade = Some(jade);
        }
        s.play(ID, json!({}));
        s
    }

    fn beauties(s: &Scenario) -> Vec<CardInstance> {
        (1..=5)
            .filter_map(|lane| s.unit(P1, lane))
            .filter(|card| card.def_id == JADE_BEAUTY)
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r8190007_from_0_it_adds_100_crossing_5_10_and_100_and_its_player_becomes_a_jade_beauty() {
            let s = played(false, 0);
            assert_eq!(s.state().players[P1].jade, Some(100));
            assert!(is_jade_beauty(s.state(), P1), "p1 became a Jade Beauty");
            assert_eq!(s.view(P2).opponent.jade_beauty, Some(true), "public");
            let row = beauties(&s);
            assert_eq!(row.len(), 5, "the 5's Beauty and the fill: {row:?}");
            assert!(row.iter().all(|card| card.radiant), "every Beauty Radiant");
        }

        #[test]
        fn r8190007_an_enemy_unit_played_afterwards_is_allured_and_taken_at_her_next_turn() {
            let mut s = played(false, 0);
            s.end_turn();
            s.play(VANILLA, json!({}));
            let prey = (1..=5).find_map(|lane| s.unit(P2, lane)).expect("p2 played a Unit").id;
            assert!(
                s.state().delayed.iter().any(|entry| entry.watch.as_deref() == Some(prey.as_str())),
                "Allured as it arrived"
            );
            s.end_turn();
            // p1's row is full of Beauties, so the Allured Unit dies of heartbreak (R963).
            assert!((1..=5).all(|lane| s.unit(P2, lane).is_none_or(|unit| unit.id != prey)));
        }

        #[test]
        fn r8190007_reaching_100_twice_does_nothing_more() {
            let s = played(false, 120);
            assert_eq!(s.state().players[P1].jade, Some(220));
            assert!(!is_jade_beauty(s.state(), P1), "the threshold was passed before");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r8190006_adds_200() {
            let s = played(true, 0);
            assert_eq!(s.state().players[P1].jade, Some(200));
            assert!(is_jade_beauty(s.state(), P1));
        }
    }

    #[test]
    fn r8190008_cosmic_jade_and_the_warhero_token_tag_are_in_no_pool_but_found_by_id() {
        crate::register_all();
        let tag = "stinkyscapeplus-t-warhero-token-tag";
        let every_token: Vec<String> = jackioh_engine::catalog::query(&json_as(json!({ "token": true })))
            .iter()
            .map(|def| def.id.clone())
            .collect();
        assert!(!every_token.is_empty());
        for hidden in [ID, tag] {
            assert!(!every_token.contains(&hidden.to_string()), "{hidden} is in no pool");
            assert!(jackioh_engine::RULE_MADE_DEF_IDS.contains(&hidden), "{hidden} is rule-made");
            let named = jackioh_engine::catalog::query(&json_as(json!({ "defId": hidden })));
            assert_eq!(named.len(), 1, "{hidden} is found by its id");
        }
    }
}
