//! S #115 Scornboi (SPEC §8.10 row 115; §6.3, §10.4, R101, R1839000, R1850002, R3038000, R3038001, R3038002,
//! R767000, R275). The aura is an exile aura: Units of both sides, `notTags` Human and Starship and
//! `notKeywords` Starship Piece, read through the layers so a granted tag or keyword spares a Unit; exiled at
//! each state check, never this card, a face-down or a Dormant one (ST9). Radiant reaches the enemy side
//! only. A Starship is the Unit carrying the Starship tag, so the Drone Battleships, which print the
//! keyword only, are exiled too.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-115";

/// §6.3 "Tribute 2": two of your Units, or one Sheep Token, worth 2 (R101).
const TRIBUTE_COST: i32 = 2;
const TRIBUTE_BEFORE_9280: i32 = 3;

fn scornboi(side: &str, tribute: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute: Some(tribute),
            ..StaticFlags::default()
        }),
        exile_auras: vec![ExileAura {
            scope: json_as(json!({ "side": side, "notTags": ["Human", "Starship"] })),
            cost: None,
            not_keywords: vec![KeywordKind::StarshipPiece],
        }],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: scornboi("any", TRIBUTE_COST),
        radiant: scornboi("enemy", TRIBUTE_COST),
    }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: scornboi("any", TRIBUTE_BEFORE_9280),
        radiant: scornboi("enemy", TRIBUTE_BEFORE_9280),
    }
}

/// R767000: through v0.5.11r "a Starship" was the Starship keyword (R3038001), which spared the Drone
/// Battleships.
fn scornboi_v0_5_11o(side: &str) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute: Some(TRIBUTE_BEFORE_9280),
            ..StaticFlags::default()
        }),
        exile_auras: vec![ExileAura {
            scope: json_as(json!({ "side": side, "notTags": ["Human"] })),
            cost: None,
            not_keywords: vec![KeywordKind::StarshipPiece, KeywordKind::Starship],
        }],
        ..Script::default()
    }
}

/// R767000: the script through v0.5.11r (`scornboi_v0_5_11o`).
pub fn script_v0_5_11o() -> CardScripts {
    CardScripts {
        base: scornboi_v0_5_11o("any"),
        radiant: scornboi_v0_5_11o("enemy"),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const VANILLA: &str = "core-008"; // Mr. Vanilla: a Human: a tribute, or one that stays
    const CHASSIS: &str = "stinkyscape-048"; // Ultralight Chassis: a Starship Piece
    const STRATOS: &str = "stinkyscape-068"; // Stratos: Flying, Ranged: no piece
    const PARAGON_MK1: &str = "stinkyscape-072"; // Paragon mk1: Charge, Flying, Ranged: no piece
    const ARMOR: &str = "core-073"; // Anti-oneshot Armor: no Unit
    const MELTDOWN: &str = "stinkyscape-t-meltdown-layer"; // Drone Battleship (Meltdown Layer): no Starship

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [card_spec(ID, radiant), FILLER],
                "field": [VANILLA, VANILLA, VANILLA, MENACE],
                "library": filler(4),
                "mana": 10,
            },
            "p2": {
                "hand": [FILLER],
                "field": [VANILLA, MENACE, CHASSIS],
                "backrow": [ARMOR],
                "library": filler(4),
            },
        }))
    }

    fn exiled(s: &Scenario) -> Vec<(PlayerId, String)> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Exiled { instance_id, .. } => {
                    let card = s.card(instance_id.as_str());
                    Some((card.owner, card.def_id.clone()))
                }
                _ => None,
            })
            .collect()
    }

    fn play_scornboi(s: &mut Scenario) {
        let tributes = [s.unit_at(P1, 1).id, s.unit_at(P1, 2).id];
        s.play(ID, json!({ "tributes": tributes, "zone": 1 }));
    }

    #[test]
    fn r101_it_needs_its_tribute_2() {
        let mut s = scenario(json!({
            "p1": { "hand": [ID, FILLER], "field": [VANILLA], "library": filler(4), "mana": 10 },
            "p2": idle(),
        }));
        s.expect_refused(|s| s.play(ID, json!({})));
    }

    /// R767000, R101: the kept v0.5.11o script needs its Tribute 3, one more than the current one.
    #[test]
    fn r767000_the_kept_v0_5_11o_script_needs_its_tribute_3() {
        crate::under_kept(ID, super::script_v0_5_11o(), || {
            let mut s = scenario(json!({
                "p1": { "hand": [ID, FILLER], "field": [VANILLA, VANILLA], "library": filler(4), "mana": 10 },
                "p2": idle(),
            }));
            s.expect_refused(|s| s.play(ID, json!({})));
        });
    }

    #[test]
    fn r1850002_every_unit_neither_human_nor_a_starship_piece_is_exiled_on_both_sides() {
        let mut s = board(false);
        play_scornboi(&mut s);
        assert_eq!(exiled(&s), vec![(P1, MENACE.to_string()), (P2, MENACE.to_string())]);
        assert_eq!(s.unit_at(P1, 3).def_id, VANILLA, "a Human stays");
        assert_eq!(s.unit_at(P2, 1).def_id, VANILLA, "a Human stays");
        assert_eq!(s.unit_at(P2, 3).def_id, CHASSIS, "a Starship Piece stays");
        assert!(s.backrow(P2, 1).is_some(), "Units only: a Field Spell stays");
        s.expect_stats(ID, json!({ "attack": 12, "health": 9 }));
    }

    #[test]
    fn r1850002_stratos_and_paragon_mk1_no_starship_pieces_since_2521_are_exiled() {
        let mut s = scenario(json!({
            "p1": {
                "hand": [ID, FILLER],
                "field": [VANILLA, VANILLA, VANILLA],
                "library": filler(4),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "field": [STRATOS, PARAGON_MK1, CHASSIS], "library": filler(4) },
        }));
        play_scornboi(&mut s);
        assert_eq!(
            exiled(&s),
            vec![(P2, STRATOS.to_string()), (P2, PARAGON_MK1.to_string())]
        );
        assert_eq!(s.unit_at(P2, 3).def_id, CHASSIS, "a Starship Piece stays");
    }

    #[test]
    fn r1850002_a_granted_human_tag_spares_a_unit() {
        let mut s = board(false);
        let spared = s.unit_at(P2, 2).id;
        s.card_mut(spared.as_str()).granted_tags = Some(vec![Tag::Human]);
        play_scornboi(&mut s);
        assert_eq!(
            exiled(&s),
            vec![(P1, MENACE.to_string())],
            "only the untagged Menace"
        );
        assert_eq!(s.unit_at(P2, 2).id, spared, "the Menace given Human stays");
    }

    #[test]
    fn r3038000_the_starship_tag_spares_a_unit() {
        let mut s = board(false);
        let spared = s.unit_at(P2, 2).id;
        s.card_mut(spared.as_str()).granted_tags = Some(vec![Tag::Starship]);
        play_scornboi(&mut s);
        assert_eq!(
            exiled(&s),
            vec![(P1, MENACE.to_string())],
            "only the untagged Menace"
        );
        assert_eq!(s.unit_at(P2, 2).id, spared, "the Menace given Starship stays");
    }

    #[test]
    fn r3038002_a_drone_battleship_no_starship_is_exiled() {
        let mut s = scenario(json!({
            "p1": {
                "hand": [ID, FILLER],
                "field": [VANILLA, VANILLA, VANILLA],
                "library": filler(4),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "field": [MELTDOWN, CHASSIS], "library": filler(4) },
        }));
        let layer = s.unit_at(P2, 1).id;
        play_scornboi(&mut s);
        assert!(s.last_events().iter().any(|event| matches!(
            event,
            GameEvent::Exiled { instance_id, .. } if *instance_id == layer
        )));
        assert!(s.unit(P2, 1).is_none(), "the Meltdown Layer is gone");
        assert_eq!(s.unit_at(P2, 2).def_id, CHASSIS, "a Starship Piece stays");
        // R767000: the script through v0.5.11r spared it by the Starship keyword it printed then.
        let old = super::script_v0_5_11o();
        for face in [&old.base, &old.radiant] {
            assert_eq!(
                face.exile_auras[0].not_keywords,
                vec![KeywordKind::StarshipPiece, KeywordKind::Starship]
            );
        }
    }

    #[test]
    fn r275_radiant_24_18_exiles_the_enemys_alone() {
        let mut s = board(true);
        play_scornboi(&mut s);
        assert_eq!(exiled(&s), vec![(P2, MENACE.to_string())]);
        assert_eq!(s.unit_at(P1, 4).def_id, MENACE);
        s.expect_stats(ID, json!({ "attack": 24, "health": 18 }));
    }
}
