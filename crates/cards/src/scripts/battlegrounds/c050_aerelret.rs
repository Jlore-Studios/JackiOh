//! SPEC §8.18 BG #50 Aerelret (R9249052, R9249053, R1849009, R1875002, R64).
//! S #174's chance to reveal, without its Warp Disruptor; the Paragons stand on their base face from either.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::enemy_attacks;

pub const ID: &str = "battlegrounds-050";

const PARAGON_MK1: &str = "stinkyscape-072";

/// The catalog's declared chance; the engine reads the card's own `chance` over it as it rolls (R386).
fn declared_chance(radiant: bool) -> i32 {
    let params = crate::card_def(ID)
        .params
        .iter()
        .flatten()
        .find(|entry| entry.key == "chance");
    match params {
        Some(param) if radiant => param.radiant,
        Some(param) => param.base,
        None => panic!("{ID} declares chance (catalog params)"),
    }
}

fn aerelret(radiant: bool) -> Script {
    let ambush = TriggerDef::new("aerelret", &[GameEventType::AttackDeclared], |ctx, _event| {
        (0..param(&*ctx, "paragons"))
            .map(|_| summon(json_as(json!({ "defId": PARAGON_MK1 }))))
            .collect()
    })
    .with_when(enemy_attacks);
    Script {
        static_flags: Some(StaticFlags {
            reveal_chance: Some(declared_chance(radiant)),
            ..StaticFlags::default()
        }),
        triggers: vec![ambush],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: aerelret(false),
        radiant: aerelret(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    const PARAGON: &str = "stinkyscape-072";
    const SEEDS: usize = 60;

    /// Over `SEEDS` attacks: how often it sprang, and how many Paragons each time.
    fn sprung(radiant: bool) -> (usize, usize) {
        let mut hits = 0;
        let mut each = 0;
        for seed in 0..SEEDS {
            let mut s = scenario(json!({
                "seed": format!("aerelret-{seed}"),
                "active": "p2",
                "p1": { "field": [WALL], "backrow": [card_spec(ID, radiant)], "library": crate::filler(4) },
                "p2": { "field": ["stand-in (1) 5/9"], "library": crate::filler(4) },
            }));
            strike(&mut s, 1, 1);
            assert_eq!(s.unit_at(P1, 1).damage, 5, "the attack goes on");
            let paragons = units_of(&s, P1)
                .iter()
                .filter(|unit| unit.def_id == PARAGON)
                .count();
            if springs(&s) == 1 {
                hits += 1;
                each = paragons;
            } else {
                assert_eq!(paragons, 0);
            }
        }
        (hits, each)
    }

    #[test]
    fn base_about_a_third_of_attacks_bring_2_paragons() {
        let (hits, each) = sprung(false);
        assert_eq!(each, 2);
        assert!((SEEDS / 6..SEEDS / 2).contains(&hits), "{hits} of {SEEDS}");
    }

    #[test]
    fn radiant_more_than_half_bring_4() {
        let (hits, each) = sprung(true);
        assert_eq!(each, 4);
        assert!(
            (SEEDS * 2 / 5..SEEDS * 4 / 5).contains(&hits),
            "{hits} of {SEEDS}"
        );
    }
}
