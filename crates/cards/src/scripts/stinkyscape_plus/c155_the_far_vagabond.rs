//! S+ #155 The Far Vagabond (SPEC §8.12 row S+ #155; §6.3 Summon Starships; R3539000, R3539001, R5382013).
//! One Terminus Starship summoned holding its fixed loadout (`summon_starships`, R3539001), priced for its
//! launch by hand (R3539000); the Radiant face's Starship is Radiant, hull and Pieces (R5382013).
//! `script_before_5382` keeps the (3) price and plain Radiant Starship, `script_v0_6_4c` the older loadouts
//! (R767000). The prices are those `tests/cross/params.rs` r1748003 lists.

use jackioh_engine::prelude::*;

use crate::scripts::stinkyscape_plus::c080_the_last_voyage as voyage;

pub const ID: &str = "stinkyscapeplus-155";

const LAUNCH_PRICE: i32 = 2;
const LAUNCH_PRICE_BEFORE_5382: i32 = 3;
const RADIANT_LAUNCH_PRICE: i32 = 0;

fn vagabond(price: i32, blueprints: fn() -> Vec<StarshipBlueprint>, radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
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
        base: vagabond(LAUNCH_PRICE, voyage::blueprints, false),
        radiant: vagabond(RADIANT_LAUNCH_PRICE, voyage::blueprints, true),
    }
}

/// R767000: replays through v0.7.0 (a (3) launch, no Radiant Starship); `KEPT_SCRIPTS` folds them under it.
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: vagabond(LAUNCH_PRICE_BEFORE_5382, voyage::blueprints, false),
        radiant: vagabond(RADIANT_LAUNCH_PRICE, voyage::blueprints, false),
    }
}

/// R767000: replays through v0.6.4c (older loadouts); `KEPT_SCRIPTS` folds them under it.
pub fn script_v0_6_4c() -> CardScripts {
    CardScripts {
        base: vagabond(LAUNCH_PRICE_BEFORE_5382, voyage::blueprints_v0_6_4c, false),
        radiant: vagabond(RADIANT_LAUNCH_PRICE, voyage::blueprints_v0_6_4c, false),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, LAUNCH_PRICE, LAUNCH_PRICE_BEFORE_5382, RADIANT_LAUNCH_PRICE};
    use crate::{filler, scenario};
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;

    const VAGABOND: &str = ID;
    const FILLER: &str = "core-005"; // Stockpile: a Spell

    fn vagabonding(radiant: bool) -> Scenario {
        let hand = if radiant {
            json!([{ "def": VAGABOND, "radiant": true }])
        } else {
            json!([VAGABOND])
        };
        scenario(json!({
            "seed": "vagabond",
            "p1": { "hand": hand, "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }))
    }

    #[test]
    fn r3539000_r5382013_summons_a_terminus_starship_that_launches_for_2() {
        let mut s = vagabonding(false);
        s.play(VAGABOND, json!({}));
        let ship = dormant_starship_of(s.state(), P1)
            .cloned()
            .expect("a Terminus Starship");
        let decls = jackioh_engine::subsystems::activate::abilities_of(s.state(), &ship);
        assert_eq!(decls.len(), 1);
        assert_eq!(decls[0].label, format!("Launch ({LAUNCH_PRICE})"));
        let mana = s.state().players.p1.mana.current;
        s.activate(ship.id.as_str(), json!({ "ability": STARSHIP_LAUNCH_ABILITY }));
        assert_eq!(s.state().players.p1.mana.current, mana - LAUNCH_PRICE);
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

    /// R767000: the script kept for v0.7.0 and before launched for (3), its Radiant face's Starship plain.
    #[test]
    fn r767000_the_kept_script_launches_for_3_and_its_radiant_starship_is_plain() {
        crate::under_kept(ID, super::script_before_5382(), || {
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
