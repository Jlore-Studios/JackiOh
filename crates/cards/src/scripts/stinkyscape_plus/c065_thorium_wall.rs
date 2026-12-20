//! SPEC §8.12 S+ #65 Thorium Wall (R1420, R3535000; R3555001, R1878001, R3546002, R3935000, R115, R767000, §10.4).
//! An embiggened Wall is GIGA at five times its printed face since issue #8341 (Stinkyscape++ Balance Changes VI,
//! R8341000; four times before, which `script_before_balance_vi` keeps, R767000) (R3555001): `conditional_keywords` lends
//! GIGA to the card stamped embiggened (R1878001, R3546002), and `set_stat` adds three times the
//! printed face, four times before #8341 (§10.4 layer 2, read off the definition, never `face_of` or `unit_view`, or the layers
//! recurse), none once a Set stats replaced the stat line (R3935000): a set stands at its stats, a
//! Buff or Nerf counts once, at layer 1. A Vanilla restores the printed stats (R115), the size stays
//! (R3546002), and Thorium's Armor five times too (R5700008).
//! `script_v0_6_5c` (R767000) kept: the bonus was three times `face_of`, which a set multiplied.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-065";

/// R8341000: "quintuple" since issue #8341.
pub const EMBIGGENED_SCALE: i32 = 5;
/// R3555001: "quadruple" before it.
pub const EMBIGGENED_SCALE_BEFORE_BALANCE_VI: i32 = 4;

/// R3555001: the Walls' shared text: embiggened, GIGA at `EMBIGGENED_SCALE` times the printed face.
pub fn embiggened_wall() -> Script {
    embiggened_wall_at(EMBIGGENED_SCALE)
}

/// R767000: before Stinkyscape++ Balance Changes VI, four times the printed face.
pub fn embiggened_wall_before_balance_vi() -> Script {
    embiggened_wall_at(EMBIGGENED_SCALE_BEFORE_BALANCE_VI)
}

fn embiggened_wall_at(scale: i32) -> Script {
    Script {
        conditional_keywords: embiggened_giga(false, scale),
        set_stat: Some(read_hook(move |a| {
            if a.self_.embiggened != Some(true) || a.self_.stats_override.is_some() {
                return SetStat::default();
            }
            let def = def_of(Some(a.state), &a.self_.def_id);
            let face = if a.self_.radiant { &def.radiant } else { &def.base };
            SetStat {
                attack: Some((scale - 1) * face.attack.unwrap_or(0)),
                max_health: Some((scale - 1) * face.health.unwrap_or(0)),
            }
        })),
        ..Script::default()
    }
}

/// R767000: through v0.6.5c: three times `face_of`.
pub fn embiggened_wall_v0_6_5c() -> Script {
    Script {
        conditional_keywords: embiggened_giga(false, EMBIGGENED_SCALE_BEFORE_BALANCE_VI),
        set_stat: Some(read_hook(|a| {
            if a.self_.embiggened != Some(true) {
                return SetStat::default();
            }
            let face = face_of(a.state, a.self_);
            SetStat {
                attack: Some((EMBIGGENED_SCALE_BEFORE_BALANCE_VI - 1) * face.attack),
                max_health: Some((EMBIGGENED_SCALE_BEFORE_BALANCE_VI - 1) * face.health),
            }
        })),
        ..Script::default()
    }
}

fn embiggened_giga(armor: bool, scale: i32) -> Option<ConditionalKeywordsHook> {
    Some(read_hook(move |a| {
        if a.self_.embiggened != Some(true) {
            return vec![];
        }
        let def = def_of(Some(a.state), &a.self_.def_id);
        let face = if a.self_.radiant { &def.radiant } else { &def.base };
        let more = (scale - 1) * numbered_sum(&face.keywords, KeywordKind::Armor).unwrap_or(0);
        let armored = (armor && more > 0).then_some(Keyword::Armor { n: more });
        [Keyword::Giga].into_iter().chain(armored).collect()
    }))
}

fn thorium(scale: i32) -> Script {
    Script {
        conditional_keywords: embiggened_giga(true, scale),
        ..embiggened_wall_at(scale)
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: thorium(EMBIGGENED_SCALE),
        radiant: thorium(EMBIGGENED_SCALE),
    }
}

/// R767000: before Stinkyscape++ Balance Changes VI, four times its face and Armor.
pub fn script_before_balance_vi() -> CardScripts {
    CardScripts {
        base: thorium(EMBIGGENED_SCALE_BEFORE_BALANCE_VI),
        radiant: thorium(EMBIGGENED_SCALE_BEFORE_BALANCE_VI),
    }
}

/// R767000: the scripts through v0.6.5c.
pub fn script_v0_6_5c() -> CardScripts {
    CardScripts {
        base: embiggened_wall_v0_6_5c(),
        radiant: embiggened_wall_v0_6_5c(),
    }
}

/// Shared by the Walls' tests: the wall played embiggened, a Set stats on every Unit, a tuning on a card.
#[cfg(test)]
pub(super) mod fixture {
    use jackioh_engine::effects::set_stats_all;
    use crate::testing::*;

    pub fn embiggened(id: &str, radiant: bool, seed: &str) -> Scenario {
        let mut s = weapon_board(
            seed,
            json!({ "hand": [{ "def": id, "radiant": radiant }], "mana": 10 }),
            json!({}),
        );
        s.play(id, json!({ "zone": 1, "embiggen": true }));
        s
    }

    pub fn set_all(s: &mut Scenario, attack: i32, health: i32) {
        crate::run_as(
            s,
            set_stats_all(json_as(json!({ "side": "any", "attack": attack, "health": health }))),
            PlayerId::P1,
        );
    }

    pub fn tune(s: &mut Scenario, id: &str, tuning: Value) {
        s.card_mut(id).tuning = Some(json_as(tuning));
    }

    pub fn assert_a_set_stands_at_its_stats(id: &str) {
        for radiant in [false, true] {
            let mut s = embiggened(id, radiant, &format!("{id}-set-{radiant}"));
            for stats in [3, 10] {
                set_all(&mut s, stats, stats);
                s.expect_stats(id, json!({ "attack": stats, "maxHealth": stats }));
                assert_eq!(s.stats(id).health, stats, "radiant {radiant}");
                assert_eq!(s.card(id).giga, Some(true), "radiant {radiant}");
            }
        }
    }

    pub fn assert_a_buff_counts_once(id: &str, faces: [i32; 2]) {
        for (radiant, face) in [(false, faces[0]), (true, faces[1])] {
            let mut s = embiggened(id, radiant, &format!("{id}-buff-{radiant}"));
            tune(&mut s, id, json!({ "attack": 2, "health": 5 }));
            let health = super::EMBIGGENED_SCALE * face + 5;
            s.expect_stats(id, json!({ "attack": 2, "maxHealth": health }));
            set_all(&mut s, 3, 3);
            tune(&mut s, id, json!({ "attack": 2, "health": 1 }));
            s.expect_stats(id, json!({ "attack": 5, "maxHealth": 4 }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use jackioh_engine::zones::{ZoneSlot, is_empty};

    fn holding(radiant: bool, seed: &str) -> Scenario {
        weapon_board(
            seed,
            json!({ "hand": [card_spec(ID, radiant)], "mana": 10 }),
            json!({}),
        )
    }

    fn offered_lanes(s: &Scenario, embiggen: bool) -> Vec<i32> {
        let mut lanes: Vec<i32> = s
            .plays_of(ID)
            .into_iter()
            .filter_map(|action| match action {
                ActionBody::Play {
                    zone,
                    embiggen: offered,
                    ..
                } if offered == Some(embiggen) => zone,
                _ => None,
            })
            .filter(|zone| zone.row == Row::Units)
            .map(|zone| zone.lane)
            .collect();
        lanes.sort();
        lanes
    }

    #[test]
    fn r3555001_normal_it_fills_one_zone_at_0_10() {
        for radiant in [false, true] {
            let mut s = holding(radiant, &format!("s65-normal-{radiant}"));
            assert_eq!(offered_lanes(&s, false), vec![1, 2, 3, 4, 5], "radiant {radiant}");
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(s.card(ID).giga, None, "radiant {radiant}: no GIGA stamp");
            let stats = if radiant { (0, 20) } else { (0, 10) };
            s.expect_stats(ID, json!({ "attack": stats.0, "maxHealth": stats.1 }));
            assert_eq!(s.stats(ID).armor, if radiant { 2 } else { 1 }, "R5700008");
            assert!(
                is_empty(s.state(), ZoneSlot { player: P1, row: Row::Units, lane: 2 }),
                "radiant {radiant}: lane 2 stays open"
            );
        }
    }

    #[test]
    fn r8341000_r5700008_embiggened_it_is_giga_at_0_50_armor_5_radiant_0_100_armor_10() {
        for radiant in [false, true] {
            let mut s = holding(radiant, &format!("s65-embiggened-{radiant}"));
            assert_eq!(offered_lanes(&s, true), vec![1, 2, 3, 4], "radiant {radiant}");
            s.play(ID, json!({ "zone": 1, "embiggen": true }));
            assert_eq!(s.card(ID).giga, Some(true), "radiant {radiant}");
            for (row, lane) in [(Row::Units, 1), (Row::Units, 2), (Row::Backrow, 1), (Row::Backrow, 2)] {
                assert!(
                    !is_empty(s.state(), ZoneSlot { player: P1, row, lane }),
                    "radiant {radiant}: {row} {lane} is filled"
                );
            }
            let health = if radiant { 100 } else { 50 };
            s.expect_stats(ID, json!({ "attack": 0, "maxHealth": health }));
            assert_eq!(s.stats(ID).armor, if radiant { 10 } else { 5 }, "radiant {radiant}");
        }
    }

    #[test]
    fn r5700008_r767000_the_script_kept_before_issue_5700_keeps_the_printed_armor() {
        crate::under_kept(ID, crate::history::thorium_wall_before_5700(), || {
            for radiant in [false, true] {
                let s = fixture::embiggened(ID, radiant, &format!("s65-kept-5700-{radiant}"));
                assert_eq!(s.stats(ID).armor, if radiant { 2 } else { 1 }, "radiant {radiant}");
            }
        });
        for id in ["stinkyscapeplus-066", "stinkyscapeplus-067"] {
            let s = fixture::embiggened(id, true, &format!("{id}-armor"));
            assert_eq!(s.stats(id).armor, 2, "{id}: only Thorium's Armor grows");
        }
    }

    #[test]
    fn r3555001_a_vanilla_returns_it_to_0_10_and_keeps_its_size() {
        let mut s = holding(false, "s65-vanilla");
        s.play(ID, json!({ "zone": 1, "embiggen": true }));
        assert_eq!(s.card(ID).giga, Some(true));
        let id = s.card(ID).id.clone();
        crate::run_as(
            &mut s,
            jackioh_engine::effects::transform::vanilla(json_as(json!({ "instanceId": id }))),
            P1,
        );
        // R115: back to the printed stats; R3546002: the stamped size stays.
        s.expect_stats(ID, json!({ "attack": 0, "maxHealth": 10 }));
        assert_eq!(s.card(ID).giga, Some(true));
        for (row, lane) in [(Row::Units, 1), (Row::Units, 2), (Row::Backrow, 1), (Row::Backrow, 2)] {
            assert!(
                !is_empty(s.state(), ZoneSlot { player: P1, row, lane }),
                "{row} {lane} is still filled"
            );
        }
    }

    #[test]
    fn r3935000_a_set_stands_at_the_stats_it_sets() {
        fixture::assert_a_set_stands_at_its_stats(ID);
    }

    #[test]
    fn r3935000_a_buff_counts_once() {
        fixture::assert_a_buff_counts_once(ID, [10, 20]);
    }

    #[test]
    fn r3935000_a_nerf_counts_once() {
        for radiant in [false, true] {
            let mut s = fixture::embiggened(ID, radiant, &format!("s65-nerf-{radiant}"));
            fixture::tune(&mut s, ID, json!({ "health": -4 }));
            let health = if radiant { 96 } else { 46 };
            s.expect_stats(ID, json!({ "attack": 0, "maxHealth": health }));
        }
    }

    #[test]
    fn r3935000_a_buff_taken_in_hand_counts_once() {
        for radiant in [false, true] {
            let mut s = holding(radiant, &format!("s65-hand-{radiant}"));
            fixture::tune(&mut s, ID, json!({ "attack": 1, "health": 2 }));
            s.play(ID, json!({ "zone": 1, "embiggen": true }));
            let health = if radiant { 102 } else { 52 };
            s.expect_stats(ID, json!({ "attack": 1, "maxHealth": health }));
        }
    }

    #[test]
    fn r767000_the_script_kept_for_v0_6_5c_multiplies_a_set() {
        crate::under_kept(ID, script_v0_6_5c(), || {
            let mut s = fixture::embiggened(ID, false, "s65-kept");
            fixture::set_all(&mut s, 3, 3);
            s.expect_stats(ID, json!({ "attack": 12, "maxHealth": 12 }));
        });
    }

    #[test]
    fn r767000_kept_before_balance_vi_embiggened_it_is_0_40_armor_4() {
        crate::under_kept(ID, script_before_balance_vi(), || {
            let mut s = fixture::embiggened(ID, false, "s65-kept-vi");
            s.expect_stats(ID, json!({ "attack": 0, "maxHealth": 40 }));
            assert_eq!(s.stats(ID).armor, 4);
        });
    }

    #[test]
    fn cant_attack() {
        for radiant in [false, true] {
            let mut s = weapon_board(
                &format!("s65-cant-{radiant}"),
                json!({ "field": [card_spec(ID, radiant)] }),
                json!({ "field": [VANILLA] }),
            );
            let wall = s.unit_at(P2, 1).id;
            s.expect_refused(|s| s.attack(ID, wall.as_str()));
        }
    }
}
