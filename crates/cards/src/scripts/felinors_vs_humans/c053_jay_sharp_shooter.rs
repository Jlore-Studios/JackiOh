//! FvH #53 Jay Sharpshooter (SPEC §8.14 row 53; R384, R81, R346, R5382015, R386).
//! Activate once a turn (R384) with an `ActivationCost` of (1): one target, Unit or hero on either side
//! (R81), `damage` with `ignore_armor`, the effect's own Pierce (R346); no summoning sickness (§6.2).
//! Radiant differs only in data, so it runs the same script.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-053";

/// Once a turn (R384).
const USES: i32 = 1;
/// The Activate's mana price.
const PRICE: i32 = 1;

fn face() -> Script {
    let shoot = ActivationDecl {
        id: "shoot".to_string(),
        label: "Pay to deal Pierce damage".to_string(),
        uses: ActivationUses::Count(USES),
        cost: Some(ActivationCost {
            mana: Some(PRICE),
            mana_param: Some("shotPrice"),
            ..ActivationCost::default()
        }),
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit", "hero"] }))],
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(|ctx| {
            vec![damage(json_as(json!({
                "to": { "of": "chosen" },
                "amount": param(&*ctx, "damage"),
                "ignoreArmor": true,
            })))]
        }),
    };
    Script {
        activations: vec![shoot],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = face();
    // Same script on both faces.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// FvH #53 Jay Sharpshooter — SPEC §8.14 row 53 (R384, R81, R346).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    /// A textless Spell each seat can always play (§2.5).
    const SPELL: &str = "stand-in (0) Spell";
    const ARMORED: &str = "stand-in (4) 7/7 Armor 7";
    const FRIEND: &str = "stand-in (1) 4/4";
    /// Hero health before any hit (§2.1).
    const HERO: i32 = 30;
    /// Its printed `damage`.
    const DAMAGE: i32 = 3;
    const RADIANT_DAMAGE: i32 = 6;
    const COST: i32 = 1;
    /// p1's mana: Jay's (1) and the Activate's (1).
    const MANA: i32 = COST + PRICE;

    /// p1 holds Jay in hand with 2 mana; p2 an armored 7/7.
    fn shooter(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [card_spec(ID, radiant), SPELL],
                "field": [FRIEND],
                "mana": MANA,
                "library": filler(6),
            },
            "p2": { "hand": [SPELL], "field": [ARMORED], "library": filler(6) },
        }))
    }

    /// Jay played into lane 2 this turn.
    fn played(radiant: bool) -> Scenario {
        let mut s = shooter(radiant);
        s.play(ID, json!({ "zone": 2 }));
        s
    }

    mod base {
        use super::*;

        #[test]
        fn r384_played_this_turn_it_pays_1_and_deals_3_to_the_chosen_hero_once_a_turn() {
            let mut s = played(false);
            s.activate(ID, json!({ "targets": pick::hero(P2) }));
            s.expect_health(P2, HERO - DAMAGE);
            s.expect_mana(P1, MANA - COST - PRICE);
            s.expect_refused(|s| s.activate(ID, json!({ "targets": pick::hero(P2) })));
        }

        #[test]
        fn r346_its_damage_pierces_armor() {
            let mut s = played(false);
            let armored = s.card(ARMORED).clone();
            s.activate(ID, json!({ "targets": pick::instance(&armored) }));
            s.expect_stats(&armored, json!({ "health": 7 - DAMAGE }));
        }

        #[test]
        fn r81_any_unit_or_hero_its_own_sides_included() {
            let mut s = played(false);
            let friend = s.card(FRIEND).clone();
            s.activate(ID, json!({ "targets": pick::instance(&friend) }));
            s.expect_stats(&friend, json!({ "health": 4 - DAMAGE }));
        }

        #[test]
        fn r384_with_no_mana_left_for_its_price_it_is_refused() {
            let mut s = played(false);
            s.state_mut().players[P1].mana.current = 0;
            s.expect_refused(|s| s.activate(ID, json!({ "targets": pick::hero(P2) })));
            s.expect_health(P2, HERO);
        }

        #[test]
        fn r386_its_damage_reads_through_param() {
            let mut s = played(false);
            let jay = s.card(ID).id.clone();
            set_param(s.card_mut(&jay), "damage", DAMAGE + 1);
            s.activate(&jay, json!({ "targets": pick::hero(P2) }));
            s.expect_health(P2, HERO - DAMAGE - 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r346_it_pays_1_and_deals_6_pierce_damage() {
            let mut s = played(true);
            let armored = s.card(ARMORED).clone();
            s.activate(ID, json!({ "targets": pick::instance(&armored) }));
            s.expect_stats(&armored, json!({ "health": 7 - RADIANT_DAMAGE }));
            s.expect_mana(P1, MANA - COST - PRICE);
        }

        #[test]
        fn r384_r81_once_a_turn_at_any_unit_its_own_sides_included() {
            let mut s = played(true);
            let friend = s.card(FRIEND).clone();
            s.state_mut().players[P1].mana.current = PRICE * 2;
            s.activate(ID, json!({ "targets": pick::instance(&friend) }));
            s.expect_in_zone(&friend, "graveyard");
            s.expect_refused(|s| s.activate(ID, json!({ "targets": pick::hero(P2) })));
            s.expect_health(P2, HERO);
            s.expect_mana(P1, PRICE);
        }
    }
}
