//! FvH #115 Call to Chaos Vending Machine (SPEC §8.14 row 115, §2.5, R384, R5236000, R5236001, R5236002, R5236003, R5236004, R3869001, R656, R28, R1748003).
//! One Activate once a turn (R384), `cost.mana` 2 on the base face, none on the Radiant. Durability is the
//! engine's keyword (R5236000-R5236004). The run: `cast_random` of one card from `call_to_chaos_editions()`,
//! its base face on both faces, every choice random (R656), a link of the chain (R28). No edition casts it
//! (no Call to Chaos tag). Its 2 and 3 are fixed (R1748003).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-115";

const USES: i32 = 1;
const PRICE: i32 = 2;
const CASTS: i32 = 1;

fn face(radiant: bool) -> Script {
    let vend = ActivationDecl {
        id: "vend".to_string(),
        label: if radiant {
            "Cast a random Call to Chaos".to_string()
        } else {
            "Pay (2) to cast a random Call to Chaos".to_string()
        },
        uses: ActivationUses::Count(USES),
        cost: (!radiant).then(|| ActivationCost {
            mana: Some(PRICE),
            ..ActivationCost::default()
        }),
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(|_ctx| {
            vec![cast_random(CastRandomArgs {
                query: crate::query::call_to_chaos_editions().into(),
                count: Some(CastRandomCount::Fixed(CASTS)),
                // The base face of the edition on either face: the Radiant text says no Radiant.
                radiant: Some(false),
                target_enemies: None,
                afterward: None,
            })]
        }),
    };
    Script {
        activations: vec![vend],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

// FvH #115 — SPEC §8.14 row 115 (R384, R3869001, R656, R5236000). Each test reads the step that cast the edition.
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::*;

    use crate::{filler, scenario};

    /// A textless Spell each seat can always play (§2.5).
    const SPELL: &str = "stand-in (0) Spell";
    const DURABILITY: i32 = 3;
    const SEEDS: usize = 5;

    fn machine(seed: &str, radiant: bool, mana: i32) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [SPELL],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "mana": mana,
                "library": filler(6),
            },
            "p2": { "hand": [SPELL], "library": filler(6) },
        }))
    }

    fn editions() -> Vec<String> {
        crate::query::query(&crate::query::call_to_chaos_editions())
            .into_iter()
            .map(|def| def.id.clone())
            .collect()
    }

    fn first_cast(s: &Scenario) -> Option<(String, String)> {
        s.last_events().iter().find_map(|event| match event {
            GameEvent::CardPlayed { instance_id, def_id, .. } => Some((instance_id.clone(), def_id.clone())),
            _ => None,
        })
    }

    fn durability_reported(s: &Scenario, machine: &str) -> Option<i32> {
        s.last_events().iter().find_map(|event| match event {
            GameEvent::CounterChanged { instance_id, counter: CounterKind::Durability, value, .. }
                if instance_id == machine =>
            {
                Some(*value)
            }
            _ => None,
        })
    }

    /// One use on `seed` cast one edition of the pool, on its base face, and spent 1 Durability.
    fn vends_one_edition(seed: &str, radiant: bool, mana: i32) {
        let pool = editions();
        assert!(!pool.iter().any(|id| id == ID), "it prints no Call to Chaos tag");
        let mut s = machine(seed, radiant, mana);
        let card = s.card(ID).id.clone();
        s.activate(&card, json!({}));
        let (instance_id, def_id) = first_cast(&s).unwrap_or_else(|| panic!("{seed}: nothing was cast"));
        assert!(pool.contains(&def_id), "{seed}: {def_id} is no Call to Chaos");
        assert!(!s.card(instance_id.as_str()).radiant, "{seed}: the edition's base face");
        assert_eq!(durability_reported(&s, &card), Some(DURABILITY - 1), "{seed}");
    }

    #[test]
    fn declares_no_tuned_numbers() {
        assert!(crate::card_def(ID).params.is_none());
    }

    mod base {
        use super::*;

        #[test]
        fn r3869001_r5236000_it_pays_2_and_casts_a_random_call_to_chaos_spending_1_durability() {
            for n in 0..SEEDS {
                vends_one_edition(&format!("fvh-115-base-{n}"), false, PRICE);
            }
        }

        #[test]
        fn r384_with_less_than_2_mana_it_is_refused() {
            let mut s = machine("fvh-115-poor", false, PRICE - 1);
            s.expect_refused(|s| s.activate(ID, json!({})));
            assert_eq!(durability_left(s.state(), s.card(ID)), Some(DURABILITY));
            assert!(first_cast(&s).is_none());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3869001_r5236000_with_no_mana_it_casts_a_random_call_to_chaos_on_its_base_face() {
            for n in 0..SEEDS {
                vends_one_edition(&format!("fvh-115-radiant-{n}"), true, 0);
            }
        }
    }
}
