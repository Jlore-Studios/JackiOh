//! SPEC §8.16 VG #80.6 Fusatron-3000 (R5865100, R1, R5865311, R77, R5865968).
//! A Unit token of #80.5. Cry: both graveyards exiled, its controller's first. Aura (`exilesCostingAtMost`):
//! every other face-up permanent costing at most 2 (Radiant 3) is exiled at each state check. End of turn:
//! every Unit card in either exile is fused into it (R77's kept instance).

use jackioh_engine::effects::{FuseCardsArgs, fuse_cards};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-080-6";

/// The printed N, should the catalog declare no `exileCost`.
const PRINTED_EXILE_COST: i32 = 2;
const RADIANT_EXILE_COST: i32 = 3;

/// R5865968: the Unit cards in both exiles, its controller's first.
fn exiled_units(ctx: &EffectContext<'_>) -> Vec<String> {
    let controller = ctx.controller;
    [controller, opponent_of(controller)]
        .into_iter()
        .flat_map(|player| zone_cards(ctx.state, player, OffFieldZone::Exile))
        .filter(|card| def_of(Some(&*ctx.state), &card.def_id).type_ == CardType::Unit)
        .map(|card| card.id)
        .collect()
}

/// The Cry: both graveyards exiled, its controller's first (#80.5 runs it too).
pub(crate) fn exile_graveyards() -> Vec<Effect> {
    ["self", "enemy"]
        .into_iter()
        .map(|player| exile_matching(json_as(json!({ "zones": ["graveyard"], "player": player }))))
        .collect()
}

fn fusatron(exile_cost: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            exiles_costing_at_most: Some(exile_cost),
            ..StaticFlags::default()
        }),
        cry: Some(hook(|_ctx| exile_graveyards())),
        end_of_turn: Some(hook(|ctx| {
            let Some(me) = ctx.self_.as_ref() else {
                return vec![];
            };
            let ingredients = exiled_units(ctx);
            if ingredients.is_empty() {
                return vec![];
            }
            vec![fuse_cards(FuseCardsArgs {
                instance_ids: Some(ingredients),
                target_instance_id: Some(me.id.clone()),
                ..Default::default()
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: fusatron(PRINTED_EXILE_COST),
        radiant: fusatron(RADIANT_EXILE_COST),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const CHEAP: &str = "stand-in (1) 1/1";
    const TWO: &str = "stand-in (2) 2/2";
    const THREE: &str = "stand-in (3) 3/3";
    const DEAR: &str = "stand-in (4) 4/4";

    fn board(radiant: bool, seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "field": [CHEAP], "graveyard": [DEAR], "mana": 10 },
            "p2": { "hand": [FILLER], "field": [TWO, THREE, DEAR], "graveyard": [FILLER, THREE] },
        }))
    }

    fn on_field(s: &Scenario, player: PlayerId) -> Vec<String> {
        active_units_of(s.state(), player)
            .iter()
            .map(|card| card.def_id.clone())
            .collect()
    }

    fn plays(radiant: bool, survivors: &[&str]) -> Scenario {
        let mut s = board(radiant, "vg-080-6");
        s.play(ID, json!({}));
        assert_eq!(on_field(&s, P1), vec![ID.to_string()], "radiant {radiant}");
        let mut theirs = on_field(&s, P2);
        theirs.sort();
        assert_eq!(theirs, survivors.iter().map(|id| id.to_string()).collect::<Vec<_>>());
        assert!(s.pile(P1, "graveyard").is_empty());
        assert!(s.pile(P2, "graveyard").is_empty());
        s
    }

    fn fuses_at_end_of_turn(mut s: Scenario) {
        let me = s.card(ID).id.clone();
        let before = unit_view(s.state(), s.card(&me)).attack;
        s.end_turn();
        let units_left = |player: PlayerId| {
            s.state().players[player]
                .exile
                .iter()
                .filter(|card| def_of(Some(s.state()), &card.def_id).type_ == CardType::Unit)
                .count()
        };
        assert_eq!(units_left(P1) + units_left(P2), 0, "every Unit fused");
        assert!(active_units_of(s.state(), P1).iter().any(|card| card.id == me));
        assert!(unit_view(s.state(), s.card(&me)).attack > before);
    }

    #[test]
    fn either_face_is_immune_to_spells() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "field": [{ "def": ID, "radiant": radiant }], "hand": [FILLER] },
                "p2": { "hand": [LUNAR, FILLER], "mana": 10 },
            }));
            let me = s.unit_at(P1, 1);
            assert!(has_keyword(&s.stats(&me).keywords, KeywordKind::ImmuneToSpells));
            s.expect_refused(|s| s.play(LUNAR, json!({ "targets": pick::instance(&me) })));
        }
    }

    mod base {
        use super::*;

        #[test]
        fn its_cry_exiles_both_graveyards_and_its_aura_exiles_permanents_costing_2_or_less() {
            plays(false, &[THREE, DEAR]);
        }

        #[test]
        fn r5865968_at_end_of_turn_every_unit_in_either_exile_fuses_into_it() {
            fuses_at_end_of_turn(plays(false, &[THREE, DEAR]));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_aura_exiles_permanents_costing_3_or_less() {
            plays(true, &[DEAR]);
        }

        #[test]
        fn r5865968_the_radiant_face_fuses_too() {
            fuses_at_end_of_turn(plays(true, &[DEAR]));
        }
    }
}
