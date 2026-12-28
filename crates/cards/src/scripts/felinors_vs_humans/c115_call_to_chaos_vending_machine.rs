//! FvH #115 Chaos Vending Machine (SPEC §8.14 row 115, §2.5, R8854001, R384, R5236000, R5236001, R5236002, R5236003,
//! R5236004, R3869001, R656, R28, R1748003, R5700051, R767000, R3044000).
//! One Activate once a turn (R384), `cost.mana` 5 on both faces (2 before #9686, `script_before_9686`).
//! Durability is the engine's keyword (R5236000-R5236004). The run: `cast_random` of one card from
//! `call_to_chaos_editions()`, its base face, the Radiant face's its Radiant one (R5700051), every choice
//! random (R656), a link of the chain (R28). No edition casts it (no Call to Chaos tag). Its 5 is
//! `chaosPrice` (R386). Before #5700 the Radiant face paid nothing for a base edition (`script_before_5700`).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-115";

const USES: i32 = 1;
const PRICE: i32 = 5;
const PRICE_BEFORE_9686: i32 = 2;
const CASTS: i32 = 1;

fn face(radiant: bool, now: bool, price: i32) -> Script {
    let vend = ActivationDecl {
        id: "vend".to_string(),
        label: match (radiant, now) {
            (true, true) => "Pay to cast a random Radiant Call to Chaos",
            (true, false) => "Cast a random Call to Chaos",
            (false, _) => "Pay to cast a random Call to Chaos",
        }
        .to_string(),
        uses: ActivationUses::Count(USES),
        cost: (!radiant || now).then(|| ActivationCost {
            mana: Some(price),
            mana_param: Some("chaosPrice"),
            ..ActivationCost::default()
        }),
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |_ctx| {
            vec![cast_random(CastRandomArgs {
                query: crate::query::call_to_chaos_editions().into(),
                count: Some(CastRandomCount::Fixed(CASTS)),
                radiant: Some(radiant && now),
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
        base: face(false, true, PRICE),
        radiant: face(true, true, PRICE),
    }
}

pub fn script_before_9686() -> CardScripts {
    CardScripts {
        base: face(false, true, PRICE_BEFORE_9686),
        radiant: face(true, true, PRICE_BEFORE_9686),
    }
}

pub fn script_before_5700() -> CardScripts {
    CardScripts {
        base: face(false, false, PRICE_BEFORE_9686),
        radiant: face(true, false, PRICE_BEFORE_9686),
    }
}

// FvH #115 — SPEC §8.14 row 115 (R384, R3869001, R656, R5236000). Each test reads the step that cast the edition.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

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

    /// p1's mana once the use is paid, before the edition is cast: the last report of it before the cast, or
    /// the `held` it started with.
    fn mana_after_paying(s: &Scenario, held: i32) -> i32 {
        s.last_events()
            .iter()
            .take_while(|event| !matches!(event, GameEvent::CardPlayed { .. }))
            .filter_map(|event| match event {
                GameEvent::ManaChanged { player, current, .. } if *player == P1 => Some(*current),
                _ => None,
            })
            .last()
            .unwrap_or(held)
    }

    /// One use on `seed` paid `paid` of the `mana` held, cast one edition of the pool, Radiant when
    /// `cast_radiant`, and spent 1 Durability: the edition cast.
    fn vends_one_edition(seed: &str, radiant: bool, mana: i32, paid: i32, cast_radiant: bool) -> String {
        crate::register_all();
        let pool = editions();
        assert!(!pool.iter().any(|id| id == ID), "it prints no Call to Chaos tag");
        let mut s = machine(seed, radiant, mana);
        let card = s.card(ID).id.clone();
        s.activate(&card, json!({}));
        assert_eq!(mana_after_paying(&s, mana), mana - paid, "{seed}: the price");
        let (instance_id, def_id) = first_cast(&s).unwrap_or_else(|| panic!("{seed}: nothing was cast"));
        assert!(pool.contains(&def_id), "{seed}: {def_id} is no Call to Chaos");
        assert_eq!(s.card(instance_id.as_str()).radiant, cast_radiant, "{seed}: the edition's face");
        assert_eq!(durability_reported(&s, &card), Some(DURABILITY - 1), "{seed}");
        def_id
    }

    /// Over `SEEDS` seeds, the editions `vend` cast are not all one: the pick is random.
    fn vends_at_random(vend: impl Fn(usize) -> String) {
        let mut cast: Vec<String> = (0..SEEDS).map(vend).collect();
        cast.sort();
        cast.dedup();
        assert!(cast.len() > 1, "the edition changes with the seed: {cast:?}");
    }

    /// R384: one use a turn; a second, with the mana for it, is refused.
    fn once_a_turn(radiant: bool) {
        let mut s = machine(&format!("fvh-115-twice-{radiant}"), radiant, 2 * PRICE);
        let card = s.card(ID).id.clone();
        s.activate(&card, json!({}));
        assert!(first_cast(&s).is_some(), "the first use cast an edition");
        s.state_mut().players.p1.mana.current = 2 * PRICE;
        s.expect_refused(|s| s.activate(&card, json!({})));
        assert_eq!(
            durability_left(s.state(), s.card(&card)),
            Some(DURABILITY - 1),
            "one use spent"
        );
    }

    #[test]
    fn r8854001_declares_its_price() {
        crate::register_all();
        crate::declares(ID, &[("chaosPrice", 5, 5)]);
    }

    /// R767000.
    #[test]
    fn r8854001_a_game_before_9686_pays_2() {
        for radiant in [false, true] {
            crate::under_kept_as(ID, script_before_9686(), crate::undeclared(&["chaosPrice"]), || {
                vends_one_edition("fvh-115-before", radiant, PRICE_BEFORE_9686, PRICE_BEFORE_9686, radiant);
            });
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r3869001_r5236000_it_pays_5_and_casts_a_random_call_to_chaos_spending_1_durability() {
            vends_at_random(|n| vends_one_edition(&format!("fvh-115-base-{n}"), false, PRICE, PRICE, false));
        }

        #[test]
        fn r384_it_activates_once_a_turn() {
            once_a_turn(false);
        }

        #[test]
        fn r384_with_less_than_5_mana_it_is_refused() {
            let mut s = machine("fvh-115-poor", false, PRICE - 1);
            s.expect_refused(|s| s.activate(ID, json!({})));
            assert_eq!(durability_left(s.state(), s.card(ID)), Some(DURABILITY));
            assert!(first_cast(&s).is_none());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5700051_it_pays_5_and_casts_a_random_call_to_chaos_on_its_radiant_face() {
            vends_at_random(|n| vends_one_edition(&format!("fvh-115-radiant-{n}"), true, PRICE, PRICE, true));
        }

        #[test]
        fn r384_it_activates_once_a_turn() {
            once_a_turn(true);
        }

        #[test]
        fn r5700051_with_less_than_5_mana_it_is_refused() {
            let mut s = machine("fvh-115-radiant-poor", true, PRICE - 1);
            s.expect_refused(|s| s.activate(ID, json!({})));
            assert!(first_cast(&s).is_none());
        }

        #[test]
        fn r767000_r5700051_the_script_kept_from_before_issue_5700_casts_a_base_edition_for_nothing() {
            crate::under_kept(ID, script_before_5700(), || {
                vends_at_random(|n| {
                    vends_one_edition(&format!("fvh-115-radiant-kept-{n}"), true, 0, 0, false)
                });
            });
        }
    }
}
