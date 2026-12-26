//! SPEC §8.12 S+ #123 Oct (R1420, R3535000, R101, R3550004, R386, R767000, R5382005, R1860003, R3572002).
//! Tribute 2 is the script's `tribute` (R101); `script_before_5382` replays Tribute 3 (R767000). The pool is
//! E6's per-turn damage pool (`StaticFlags.damage_pool`, R3550004), read through the declared `pool` (R386),
//! after Armor, so it soaks a hit's whole damage.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-123";

const TRIBUTE: i32 = 1;
const TRIBUTE_BEFORE_9280: i32 = 2;
/// "Tribute 3", through v0.7.0.
const TRIBUTE_BEFORE_5382: i32 = 3;

const POOL: i32 = 5;
const RADIANT_POOL: i32 = 10;

/// What the pool has left this turn (R3550004), shown as "{left} left" (R3572002).
fn pool_preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let Some(left) = damage_pool_left(ctx.state, ctx.self_) else {
            return vec![];
        };
        let counted = count_preview(
            &format!("up to {} each turn", param_or(&ctx, "pool", POOL)),
            left,
        );
        // R3572002: the text's `{5 left}` reads what the pool has left, not a bare number.
        vec![PreviewValue {
            display: Some(format!("{left} left")),
            ..counted
        }]
    })
}

fn face(pool: i32, tribute: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute: Some(tribute),
            damage_pool: Some(pool),
            ..StaticFlags::default()
        }),
        preview: Some(pool_preview()),
        end_of_turn: Some(hook(|ctx| {
            let heal_amount = param(ctx, "heal");
            vec![
                heal(json_as(
                    json!({ "target": { "of": "selfHero" }, "amount": heal_amount }),
                )),
                for_each_card(ForEachCardArgs {
                    cards: Arc::new(|each: &mut EffectContext<'_>| {
                        cards_in_scope(each, &json_as(json!({ "side": "self" })))
                            .into_iter()
                            .map(|card| card.id)
                            .collect()
                    }),
                    each: Arc::new(move |instance_id: &str| {
                        heal(json_as(json!({
                            "target": { "of": "instance", "instanceId": instance_id },
                            "amount": heal_amount,
                        })))
                    }),
                }),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(POOL, TRIBUTE),
        radiant: face(RADIANT_POOL, TRIBUTE),
    }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: face(POOL, TRIBUTE_BEFORE_9280),
        radiant: face(RADIANT_POOL, TRIBUTE_BEFORE_9280),
    }
}

/// R767000: the scripts through v0.7.0 (Tribute 3).
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: face(POOL, TRIBUTE_BEFORE_5382),
        radiant: face(RADIANT_POOL, TRIBUTE_BEFORE_5382),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::play_choices::tribute_cost_of;
    use crate::testing::*;

    const FODDER: &str = "stand-in (0) 1/1";
    const RANGER: &str = "stinkyscape-068"; // Stratos: a 3-attack Ranged Unit

    fn on_field(radiant: bool) -> Scenario {
        weapon_board(
            "s123",
            json!({ "field": [card_spec(ID, radiant)] }),
            json!({ "field": [RANGER, RANGER] }),
        )
    }

    fn in_hand(radiant: bool) -> Scenario {
        weapon_board(
            "s123-tribute",
            json!({ "hand": [card_spec(ID, radiant)], "field": [FODDER, FODDER, FODDER], "library": filler(4) }),
            json!({}),
        )
    }

    #[test]
    fn r5382005_tribute_2_is_paid() {
        for radiant in [false, true] {
            let mut s = in_hand(radiant);
            assert_eq!(
                tribute_cost_of(s.state(), s.card(ID)),
                TRIBUTE,
                "radiant {radiant}"
            );
            let fodder: Vec<String> = (1..=TRIBUTE).map(|lane| s.unit_at(P1, lane).id).collect();
            s.play(ID, json!({ "zone": 1, "tributes": fodder }));
            assert_eq!(s.unit_at(P1, 1).def_id, ID, "radiant {radiant}");
        }
    }

    #[test]
    fn r3550004_the_first_5_damage_a_turn_is_nullified_after_armor() {
        for radiant in [false, true] {
            let pool = if radiant { 10 } else { 5 };
            let mut s = on_field(radiant);
            let oct = s.unit_at(P1, 1).id;
            assert_eq!(
                damage_pool_left(s.state(), s.card(ID)),
                Some(pool),
                "radiant {radiant}"
            );
            // Two Rangers hit the Oct for 3 each: the first 5 (10) is nullified.
            crate::next_turn_of(&mut s, P2);
            let first = s.unit_at(P2, 1).id;
            let second = s.unit_at(P2, 2).id;
            s.attack(first.as_str(), oct.as_str());
            let after_first = find_instance(s.state(), &oct)
                .map(|card| card.damage)
                .unwrap_or(-1);
            s.attack(second.as_str(), oct.as_str());
            let after_second = find_instance(s.state(), &oct)
                .map(|card| card.damage)
                .unwrap_or(-1);
            if radiant {
                assert_eq!(
                    (after_first, after_second),
                    (0, 0),
                    "radiant {radiant}: 3 + 3 within 10"
                );
            } else {
                assert_eq!(after_first, 0, "radiant {radiant}: first 3 within 5");
                assert_eq!(after_second, 1, "radiant {radiant}: 3 + 3 is 1 past 5");
            }
        }
    }

    #[test]
    fn r3550004_the_pool_refills_at_its_controllers_turn_start() {
        let mut s = on_field(false);
        let oct = s.unit_at(P1, 1).id;
        crate::next_turn_of(&mut s, P2);
        let first = s.unit_at(P2, 1).id;
        s.attack(first.as_str(), oct.as_str());
        assert_eq!(damage_pool_left(s.state(), s.card(ID)), Some(2));
        crate::next_turn_of(&mut s, P1);
        assert_eq!(damage_pool_left(s.state(), s.card(ID)), Some(5));
    }

    #[test]
    fn r1860003_end_of_turn_heals_all_allies() {
        for radiant in [false, true] {
            let heal = if radiant { 16 } else { 8 };
            let mut s = weapon_board(
                "s123-heal",
                json!({ "health": 20, "field": [card_spec(ID, radiant), { "def": VANILLA, "lane": 2, "damage": 3 }] }),
                json!({}),
            );
            s.end_turn();
            let ally = s.unit_at(P1, 2).id;
            assert_eq!(
                find_instance(s.state(), &ally)
                    .map(|card| card.damage)
                    .unwrap_or(-1),
                (3 - heal).max(0),
                "radiant {radiant}"
            );
            s.expect_health(P1, 20 + heal);
        }
    }

    #[test]
    fn end_of_turn_heals_no_enemy() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = weapon_board(
                "s123-no-enemy-heal",
                json!({ "field": [card_spec(ID, radiant)] }),
                json!({ "health": 20, "field": [{ "def": VANILLA, "damage": 3 }] }),
            );
            let enemy = s.unit_at(P2, 1).id;
            s.end_turn();
            assert_eq!(s.card(&enemy).damage, 3, "radiant {radiant}: not healed");
            s.expect_health(P2, 20);
        }
    }

    /// R3550004: the pool acts for its side, so a Ranger's 3 on an ally is soaked from it.
    #[test]
    fn r3550004_its_pool_soaks_an_allys_hit() {
        crate::register_all();
        for radiant in [false, true] {
            let pool = if radiant { RADIANT_POOL } else { POOL };
            let mut s = weapon_board(
                "s123-ally-soak",
                json!({ "field": [card_spec(ID, radiant), { "def": VANILLA, "lane": 2 }] }),
                json!({ "field": [RANGER] }),
            );
            let ally = s.unit_at(P1, 2).id;
            crate::next_turn_of(&mut s, P2);
            let ranger = s.unit_at(P2, 1).id;
            s.attack(ranger.as_str(), ally.as_str());
            assert_eq!(s.card(&ally).damage, 0, "radiant {radiant}: nullified");
            let left = damage_pool_left(s.state(), s.card(ID));
            assert_eq!(left, Some(pool - 3), "radiant {radiant}");
        }
    }

    /// R3550004: the pool guards its own side only; an ally's blow on an enemy lands whole and spends none.
    #[test]
    fn r3550004_its_pool_does_not_soak_an_enemys_hit() {
        crate::register_all();
        for radiant in [false, true] {
            let pool = if radiant { RADIANT_POOL } else { POOL };
            let mut s = weapon_board(
                "s123-enemy-soak",
                json!({ "field": [card_spec(ID, radiant), { "def": VANILLA, "lane": 2 }] }),
                json!({ "field": ["stand-in (1) 0/30"] }),
            );
            let ally = s.unit_at(P1, 2).id;
            let enemy = s.unit_at(P2, 1).id;
            s.attack(ally.as_str(), enemy.as_str());
            assert_eq!(s.card(&enemy).damage, 4, "radiant {radiant}: all 4");
            let left = damage_pool_left(s.state(), s.card(ID));
            assert_eq!(left, Some(pool), "radiant {radiant}: none spent");
        }
    }

    fn left_read(s: &Scenario) -> Vec<PreviewValue> {
        let oct = s.card(ID).clone();
        preview_of(s.state(), &oct, P1, ConditionZone::Field).expect("a previewed field card")
    }

    #[test]
    fn r3572002_oct_reads_what_its_pool_has_left() {
        for radiant in [false, true] {
            let pool = if radiant { 10 } else { 5 };
            let mut s = on_field(radiant);
            let oct = s.unit_at(P1, 1).id;
            let read = left_read(&s);
            assert_eq!(read.len(), 1, "radiant {radiant}");
            assert_eq!(read[0].label, format!("up to {pool} each turn"), "radiant {radiant}");
            assert_eq!(read[0].value, pool, "radiant {radiant}");
            assert_eq!(read[0].display, Some(format!("{pool} left")), "radiant {radiant}");
            // A Ranger's 3-attack hit is soaked by the pool, after armor, leaving that much less.
            crate::next_turn_of(&mut s, P2);
            let first = s.unit_at(P2, 1).id;
            s.attack(first.as_str(), oct.as_str());
            // Neither face prints Armor, so the pool soaks all 3.
            let left = pool - 3;
            let read = left_read(&s);
            assert_eq!(read[0].value, left, "radiant {radiant}");
            assert_eq!(read[0].display, Some(format!("{left} left")), "radiant {radiant}");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn no_armor_is_printed_since_issue_4292() {
            let s = on_field(true);
            assert_eq!(s.stats(ID).armor, 0);
        }
    }
}
