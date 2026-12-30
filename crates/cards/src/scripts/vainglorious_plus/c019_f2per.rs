//! SPEC §8.19 VG+ #19 F2Per (R9663092, R452, R380, R387, R453, R65).
//! Cry and Death each cast one random non-token card that costs `cost` (0) from the sets that ship, never this
//! card, with random targets and choices (`cast_random`, R452). A card that is no Spell comes into play as its own
//! kind, and an X Cost card counts as (0), as in every pool (R65). F2Per itself costs (1), so it never casts another.

use jackioh_engine::effects::{CastRandomArgs, CastRandomCount, cast_random};
use jackioh_engine::prelude::*;

pub const ID: &str = "vaingloriousplus-019";

const CASTS: i32 = 1;

fn cast_free(ctx: &EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    let cost = param(ctx, "cost");
    vec![cast_random(CastRandomArgs {
        query: CatalogQueryArgs { cost: Some(cost), ..CatalogQueryArgs::default() }.into(),
        count: Some(CastRandomCount::Fixed(CASTS)),
        radiant: Some(radiant),
        target_enemies: None,
        afterward: None,
    })]
}

fn face(radiant: bool) -> Script {
    let cast = hook(move |ctx| cast_free(ctx, radiant));
    Script {
        cry: Some(cast.clone()),
        death: Some(cast),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const SEEDS: usize = 40;

    fn board(seed: &str, radiant: bool) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "field": [WALL], "mana": 5, "library": filler(10) },
            "p2": { "hand": filler(2), "field": [WALL], "library": filler(10) },
        }))
    }

    const WALL: &str = "stand-in (1) 0/30";
    /// Its own Cry makes it Radiant, whichever face cast it.
    const BLAZING_BATTLEMAGE: &str = "felinorsvshumans-047";

    /// The first card the last action announced after F2Per's own play, as (id, Radiant).
    fn first_cast(s: &Scenario) -> Option<(String, bool)> {
        s.last_events().iter().find_map(|event| match event {
            GameEvent::CardAnnounced { def_id, instance_id, .. } if def_id != ID => {
                let radiant = find_instance(s.state(), instance_id).is_some_and(|card| card.radiant);
                Some((def_id.clone(), radiant))
            }
            _ => None,
        })
    }

    #[test]
    fn r9663092_its_cry_casts_one_random_card_that_costs_0() {
        for radiant in [false, true] {
            let mut cast = Vec::new();
            for at in 0..SEEDS {
                let mut s = board(&format!("f2per-{at}"), radiant);
                s.play(ID, json!({}));
                let (def_id, _) = first_cast(&s).expect("it cast a card");
                let def = crate::card_def(&def_id);
                assert_eq!(query_cost(&def), 0, "{def_id}");
                assert!(!def.token, "{def_id}");
                if !cast.contains(&def_id) {
                    cast.push(def_id);
                }
            }
            assert!(cast.len() > 1, "at random");
        }
    }

    #[test]
    fn its_radiant_face_casts_radiant_cards() {
        let is_radiant = |seed: &str, radiant: bool| {
            let mut s = board(seed, radiant);
            s.play(ID, json!({}));
            first_cast(&s).is_some_and(|(def_id, radiant)| radiant && def_id != BLAZING_BATTLEMAGE)
        };
        seed_where("f2per-radiant", |seed| is_radiant(seed, true));
        assert!((0..SEEDS).all(|at| !is_radiant(&format!("f2per-{at}"), false)));
    }

    #[test]
    fn its_death_casts_one_too() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "seed": "f2per-death",
                "p1": { "field": [{ "def": ID, "radiant": radiant, "lane": 1 }], "hand": [FILLER], "library": filler(10) },
                "p2": { "hand": filler(2), "field": [{ "def": "stand-in (1) 9/9", "lane": 1 }], "library": filler(10) },
            }));
            let (mine, theirs) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id);
            s.attack(mine.as_str(), theirs.as_str());
            assert!(first_cast(&s).is_some());
        }
    }

    /// R387, R65: F2Per costs (1), so it is outside its own pool and starts no chain.
    #[test]
    fn it_never_casts_itself() {
        crate::register_all();
        assert_eq!(query_cost(&crate::card_def(ID)), 1);
    }
}
