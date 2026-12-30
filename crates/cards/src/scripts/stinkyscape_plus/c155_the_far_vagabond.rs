//! S+ #155 The Far Vagabond (SPEC §8.12 row S+ #155; §6.3 Summon Starships; R3539000, R3539001, R5382013, R1,
//! R1748003). One Terminus Starship summoned holding its fixed loadout (`summon_starships`, R3539001), priced
//! for its launch by hand (R3539000) on the Radiant face alone since #9686 (`script_before_9686`), the base
//! face's at the usual launch cost (R9652000); the Radiant face's Starship is Radiant, hull and Pieces
//! (R5382013). It draws from the twenty since #6216 (R6216004), each on (6) to (8) mana of pieces
//! since #10343 (R10343002; `script_before_10343` (6) each, R9994000). `script_before_7203` keeps their loadouts of
//! before #7203 (R7203020), `script_before_7368` Cold Sun's (6) (R7368001), `script_before_6216` the ten of
//! before #6216, `script_before_5382` the (3) price and plain Radiant Starship, `script_v0_6_4c` the older
//! loadouts (R767000). The prices are those `tests/cross/params.rs` r1748003 lists.

use jackioh_engine::catalog::standard_launch_cost;
use jackioh_engine::prelude::*;

use crate::scripts::stinkyscape_plus::c080_the_last_voyage as voyage;

pub const ID: &str = "stinkyscapeplus-155";

const LAUNCH_PRICE: i32 = 2;
const LAUNCH_PRICE_BEFORE_5382: i32 = 3;
const RADIANT_LAUNCH_PRICE: i32 = 0;

/// A Terminus Starship has no launch by hand but its maker's (R3539000): `None` is the usual cost (R9652000).
fn vagabond(price: Option<i32>, blueprints: fn() -> Vec<StarshipBlueprint>, radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let price = match price {
                Some(price) => param_or(&*ctx, "setCost", price),
                None => standard_launch_cost(),
            };
            let mut args = json!({ "blueprints": blueprints(), "count": 1, "price": price });
            if radiant {
                args["radiant"] = json!(true);
            }
            vec![summon_starships(json_as(args))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: vagabond(None, voyage::blueprints, false),
        radiant: vagabond(Some(RADIANT_LAUNCH_PRICE), voyage::blueprints, true),
    }
}

/// R767000: until issue #10343, (6) mana of pieces each (R10343002).
pub fn script_before_10343() -> CardScripts {
    CardScripts {
        base: vagabond(None, voyage::blueprints_before_10343, false),
        radiant: vagabond(Some(RADIANT_LAUNCH_PRICE), voyage::blueprints_before_10343, true),
    }
}

/// R767000: until issue #9994, the loadouts of (5) to (8) (R9994000).
pub fn script_before_9994() -> CardScripts {
    CardScripts {
        base: vagabond(None, voyage::blueprints_before_9994, false),
        radiant: vagabond(Some(RADIANT_LAUNCH_PRICE), voyage::blueprints_before_9994, true),
    }
}

pub fn script_before_9686() -> CardScripts {
    CardScripts {
        base: vagabond(Some(LAUNCH_PRICE), voyage::blueprints_before_9994, false),
        radiant: vagabond(Some(RADIANT_LAUNCH_PRICE), voyage::blueprints_before_9994, true),
    }
}

/// R767000: until issue #7203, the twenty's loadouts of then (R7203020).
pub fn script_before_7203() -> CardScripts {
    CardScripts {
        base: vagabond(Some(LAUNCH_PRICE), voyage::blueprints_before_7203, false),
        radiant: vagabond(Some(RADIANT_LAUNCH_PRICE), voyage::blueprints_before_7203, true),
    }
}

/// R767000: until issue #7368, Cold Sun holding (6) (R7368001).
pub fn script_before_7368() -> CardScripts {
    CardScripts {
        base: vagabond(Some(LAUNCH_PRICE), voyage::blueprints_before_7368, false),
        radiant: vagabond(Some(RADIANT_LAUNCH_PRICE), voyage::blueprints_before_7368, true),
    }
}

/// R767000: replays before #6216, which drew from the ten of then.
pub fn script_before_6216() -> CardScripts {
    CardScripts {
        base: vagabond(Some(LAUNCH_PRICE), voyage::blueprints_before_6216, false),
        radiant: vagabond(Some(RADIANT_LAUNCH_PRICE), voyage::blueprints_before_6216, true),
    }
}

/// R767000: replays through v0.7.0 (a (3) launch, no Radiant Starship).
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: vagabond(Some(LAUNCH_PRICE_BEFORE_5382), voyage::blueprints_before_6216, false),
        radiant: vagabond(Some(RADIANT_LAUNCH_PRICE), voyage::blueprints_before_6216, false),
    }
}

/// R767000: replays through v0.6.4c (older loadouts).
pub fn script_v0_6_4c() -> CardScripts {
    CardScripts {
        base: vagabond(Some(LAUNCH_PRICE_BEFORE_5382), voyage::blueprints_v0_6_4c, false),
        radiant: vagabond(Some(RADIANT_LAUNCH_PRICE), voyage::blueprints_v0_6_4c, false),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, LAUNCH_PRICE, LAUNCH_PRICE_BEFORE_5382, RADIANT_LAUNCH_PRICE};
    use crate::scripts::stinkyscape_plus::c080_the_last_voyage as voyage;
    use crate::testing::*;

    const VAGABOND: &str = ID;

    fn vagabonding(radiant: bool) -> Scenario {
        let hand = if radiant {
            json!([card_spec(VAGABOND, true)])
        } else {
            json!([VAGABOND])
        };
        scenario(json!({
            "seed": "vagabond",
            "p1": { "hand": hand, "library": filler(4), "mana": 10 },
            "p2": idle(),
        }))
    }

    #[test]
    fn r3539000_r9652000_summons_a_terminus_starship_that_launches_for_the_usual_cost() {
        launches_for(jackioh_engine::config::STARSHIP_LAUNCH_COST);
    }

    #[test]
    fn r5382013_an_older_games_starship_launches_for_2() {
        crate::under_kept_as(
            ID,
            super::script_before_9686(),
            crate::undeclared(&["setCost"]),
            || launches_for(LAUNCH_PRICE),
        );
    }

    fn launches_for(price: i32) {
        let mut s = vagabonding(false);
        s.play(VAGABOND, json!({}));
        let ship = dormant_starship_of(s.state(), P1)
            .cloned()
            .expect("a Terminus Starship");
        let decls = jackioh_engine::subsystems::activate::abilities_of(s.state(), &ship);
        assert_eq!(decls.len(), 1);
        assert_eq!(decls[0].label, format!("Launch ({price})"));
        let mana = s.state().players.p1.mana.current;
        s.activate(ship.id.as_str(), json!({ "ability": STARSHIP_LAUNCH_ABILITY }));
        assert_eq!(s.state().players.p1.mana.current, mana - price);
        assert!(is_launched_starship(s.card(&ship.id)));
    }

    #[test]
    fn radiant_its_starship_launches_for_0() {
        let mut s = vagabonding(true);
        s.play(VAGABOND, json!({}));
        let ship = dormant_starship_of(s.state(), P1)
            .cloned()
            .expect("a Terminus Starship");
        let decls = jackioh_engine::subsystems::activate::abilities_of(s.state(), &ship);
        assert_eq!(decls.len(), 1);
        assert_eq!(decls[0].label, format!("Launch ({RADIANT_LAUNCH_PRICE})"));
        let mana = s.state().players.p1.mana.current;
        s.activate(ship.id.as_str(), json!({ "ability": STARSHIP_LAUNCH_ABILITY }));
        assert_eq!(s.state().players.p1.mana.current, mana - RADIANT_LAUNCH_PRICE);
        assert!(is_launched_starship(s.card(&ship.id)));
    }

    /// R5382013: the Radiant face's Starship is Radiant, and so is every Starship Piece of its loadout.
    #[test]
    fn r5382013_radiant_its_starship_and_every_piece_are_radiant() {
        let mut s = vagabonding(true);
        s.play(VAGABOND, json!({}));
        let ship = dormant_starship_of(s.state(), P1).cloned().expect("a Terminus Starship");
        assert!(ship.radiant, "the hull");
        let pieces = ship.starship.as_ref().map(|memory| memory.pieces.clone()).unwrap_or_default();
        let pieces = nonempty(pieces, "the loadout's pieces");
        assert!(pieces.iter().all(|piece| piece.radiant == Some(true)), "{pieces:?}");
    }

    /// R5382013: the base face's Starship is plain, hull and every Starship Piece of its loadout.
    #[test]
    fn r5382013_the_base_face_s_starship_and_its_pieces_are_not_radiant() {
        crate::register_all();
        let mut s = vagabonding(false);
        s.play(VAGABOND, json!({}));
        let ship = dormant_starship_of(s.state(), P1).cloned().expect("a Terminus Starship");
        assert!(!ship.radiant, "the hull");
        let pieces = ship.starship.as_ref().map(|memory| memory.pieces.clone()).unwrap_or_default();
        let pieces = nonempty(pieces, "the loadout's pieces");
        assert!(pieces.iter().all(|piece| piece.radiant != Some(true)), "{pieces:?}");
    }

    /// The hulls of the Starships `casts` casts summon, each from a fresh game seeded by its index.
    fn hulls_summoned(casts: usize) -> Vec<String> {
        let mut hulls: Vec<String> = (0..casts)
            .map(|at| {
                let mut s = scenario(json!({
                    "seed": format!("vagabond-{at}"),
                    "p1": { "hand": [VAGABOND], "library": filler(4), "mana": 10 },
                    "p2": idle(),
                }));
                s.play(VAGABOND, json!({}));
                let ship = dormant_starship_of(s.state(), P1).cloned().expect("a Terminus Starship");
                hull_def_of(s.state(), &ship.def_id)
            })
            .collect();
        hulls.sort();
        hulls.dedup();
        hulls
    }

    /// R6216004: it draws from the twenty Terminus Starships; the script kept before #6216 from the ten of then.
    #[test]
    fn r6216004_it_draws_from_the_twenty_and_the_kept_script_from_the_ten() {
        const CASTS: usize = 80;
        let twenty: Vec<String> = voyage::blueprints().into_iter().map(|blueprint| blueprint.def_id).collect();
        let ten: Vec<String> = voyage::blueprints_before_6216().into_iter().map(|blueprint| blueprint.def_id).collect();
        let now = hulls_summoned(CASTS);
        assert!(now.iter().all(|hull| twenty.contains(hull)), "{now:?}");
        assert!(now.iter().any(|hull| !ten.contains(hull)), "a new hull among {now:?}");
        crate::under_kept(ID, super::script_before_6216(), || {
            let then = hulls_summoned(CASTS);
            assert!(then.iter().all(|hull| ten.contains(hull)), "{then:?}");
        });
    }

    /// R767000, R7203020, R9994000: each script summons its Starship holding that hull's loadout of then.
    #[test]
    fn r10343002_r9994000_r7203020_it_summons_the_loadout_of_its_time() {
        fn holds_one_of(starships: &[(&str, &[&str])]) {
            let mut s = vagabonding(false);
            s.play(VAGABOND, json!({}));
            let ship = dormant_starship_of(s.state(), P1).cloned().expect("a Terminus Starship");
            let hull = hull_def_of(s.state(), &ship.def_id);
            let (_, pieces) = starships.iter().find(|(id, _)| *id == hull).expect("a hull of then");
            let held: Vec<String> = starship_pieces_of(&ship).iter().map(|record| record.def_id.clone()).collect();
            assert_eq!(held, *pieces, "{hull}");
        }
        holds_one_of(&voyage::TERMINUS_STARSHIPS);
        crate::under_kept(ID, super::script_before_10343(), || {
            holds_one_of(&voyage::TERMINUS_STARSHIPS_BEFORE_10343);
        });
        crate::under_kept(ID, super::script_before_9994(), || {
            holds_one_of(&voyage::TERMINUS_STARSHIPS_BEFORE_9994);
        });
        crate::under_kept(ID, super::script_before_7203(), || {
            holds_one_of(&voyage::TERMINUS_STARSHIPS_BEFORE_7203);
        });
    }

    /// R767000: the script kept for v0.7.0 and before launched for (3), its Radiant face's Starship plain.
    #[test]
    fn r767000_the_kept_script_launches_for_3_and_its_radiant_starship_is_plain() {
        crate::under_kept_as(ID, super::script_before_5382(), crate::undeclared(&["setCost"]), || {
            let mut s = vagabonding(false);
            s.play(VAGABOND, json!({}));
            let ship = dormant_starship_of(s.state(), P1).cloned().expect("a Terminus Starship");
            let decls = jackioh_engine::subsystems::activate::abilities_of(s.state(), &ship);
            assert_eq!(decls[0].label, format!("Launch ({LAUNCH_PRICE_BEFORE_5382})"));
            let mut s = vagabonding(true);
            s.play(VAGABOND, json!({}));
            let ship = dormant_starship_of(s.state(), P1).cloned().expect("a Terminus Starship");
            assert!(!ship.radiant);
        });
    }
}
