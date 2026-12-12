//! SPEC §8.12 S+ #32 Z-Patch (R1420, R3535000; R386, R1748003, §5.1, R4453000).
//! Every permanent is a field Unit or backrow card of either side (§5.1); Buffs first, then Nerfs,
//! each an Upgrade or Degrade of `times` separate changes (R386). Unchangeable cards are skipped. The
//! Radiant Nerfs reach the caster's opponent's permanents alone.

use jackioh_engine::effects::{degrade, upgrade};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-032";

fn patch(nerfs: &'static str) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            vec![
                upgrade(json_as(json!({
                    "scope": { "side": "any", "zones": ["field"] },
                    "times": param(ctx, "times"),
                }))),
                degrade(json_as(json!({
                    "scope": { "side": nerfs, "zones": ["field"] },
                    "times": param(ctx, "times2"),
                }))),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: patch("any"),
        radiant: patch("enemy"),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const BODY: &str = "core-019";

    fn board(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": "z-patch",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "field": [BODY], "library": filler(3), "mana": 10 },
            "p2": { "hand": [FILLER], "field": [BODY], "library": filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    fn changes(s: &Scenario, id: &str) -> (usize, usize) {
        let of = |kind: &str| {
            s.events()
                .iter()
                .filter(|event| event.event_type().as_str() == kind)
                .map(crate::js)
                .filter(|event| event["instanceId"] == id)
                .count()
        };
        (of("upgraded"), of("degraded"))
    }

    #[test]
    fn base_buffs_every_permanent_five_times_then_nerfs_every_permanent_five_times() {
        crate::register_all();
        let s = board(false);
        for id in [s.unit_at(P1, 1).id, s.unit_at(P2, 1).id] {
            assert_eq!(changes(&s, &id), (5, 5));
        }
        let order: Vec<&str> = s
            .events()
            .iter()
            .map(|event| event.event_type().as_str())
            .filter(|kind| *kind == "upgraded" || *kind == "degraded")
            .collect();
        let first_nerf = order.iter().position(|kind| *kind == "degraded").unwrap_or(0);
        assert!(order[..first_nerf].iter().all(|kind| *kind == "upgraded") && first_nerf == 10);
    }

    #[test]
    fn radiant_nerfs_only_the_enemy_permanents() {
        crate::register_all();
        let s = board(true);
        assert_eq!(changes(&s, &s.unit_at(P1, 1).id), (5, 0));
        assert_eq!(changes(&s, &s.unit_at(P2, 1).id), (5, 5));
    }

    /// Anti-oneshot Armor: a Field Spell whose numbers (`draw`, `cap`, `armor`) a Buff or a Nerf can move.
    const FIELD_SPELL: &str = "core-073";

    /// Each side holds a Menace and, in backrow lane 1, an Anti-oneshot Armor; p1 plays Z-Patch.
    fn backrow_board(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": "z-patch-backrow",
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                "field": [BODY],
                "backrow": [{ "def": FIELD_SPELL, "faceUp": true, "lane": 1 }],
                "library": filler(3),
                "mana": 10,
            },
            "p2": {
                "hand": [FILLER],
                "field": [BODY],
                "backrow": [{ "def": FIELD_SPELL, "faceUp": true, "lane": 1 }],
                "library": filler(4),
            },
        }));
        s.play(ID, json!({}));
        s
    }

    #[test]
    fn base_buffs_then_nerfs_the_backrow_cards_of_both_sides() {
        crate::register_all();
        let s = backrow_board(false);
        let mut nerfs = 0;
        for player in [P1, P2] {
            let card = s.backrow(player, 1).expect("the Field Spell");
            let (buffed, nerfed) = changes(&s, &card.id);
            // A Buff may give a Field Spell Immutable (R2436000), which no later change then reaches (R5113000).
            if jackioh_engine::layers::is_immutable(s.state(), &card) {
                assert!(buffed > 0, "{player}'s backrow card is Buffed until it is Immutable");
                assert_eq!(nerfed, 0, "{player}'s Immutable backrow card takes no Nerf");
            } else {
                assert_eq!((buffed, nerfed), (5, 5), "{player}'s backrow card: 5 Buffs, then 5 Nerfs");
            }
            nerfs += nerfed;
        }
        assert!(nerfs > 0, "the premise: some backrow card took the Nerfs");
    }

    #[test]
    fn radiant_buffs_both_backrows_and_nerfs_the_enemy_backrow_alone() {
        crate::register_all();
        let s = backrow_board(true);
        let own = s.backrow(P1, 1).expect("p1's Field Spell").id;
        let enemy = s.backrow(P2, 1).expect("p2's Field Spell").id;
        let (own_buffed, own_nerfed) = changes(&s, &own);
        assert!(own_buffed > 0, "p1's backrow card is Buffed");
        assert_eq!(own_nerfed, 0, "p1's backrow card is never Nerfed");
        let (enemy_buffed, enemy_nerfed) = changes(&s, &enemy);
        assert!(enemy_buffed > 0, "p2's backrow card is Buffed");
        assert!(enemy_nerfed > 0, "p2's backrow card is Nerfed");
    }

    #[test]
    fn r4453000_an_immune_unit_is_neither_buffed_nor_nerfed() {
        // §6.1: "every permanent" passes a Unit Immune to Spells by.
        let mut s = scenario(json!({
            "seed": "z-patch-immune",
            "p1": { "hand": [{ "def": ID }, FILLER], "field": [BODY], "library": filler(3), "mana": 10 },
            "p2": { "hand": [FILLER], "field": [BODY], "library": filler(4) },
        }));
        let warded = s.unit_at(P2, 1).id;
        s.card_mut(warded.as_str()).granted_keywords.push(Keyword::ImmuneToSpells);
        s.play(ID, json!({}));
        assert_eq!(changes(&s, &warded), (0, 0));
        assert_eq!(changes(&s, &s.unit_at(P1, 1).id), (5, 5));
    }
}
