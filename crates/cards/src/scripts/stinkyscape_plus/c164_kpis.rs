//! S+ #164 KPIs (SPEC §8.12 row 164).
//! Cry (R1): `destroy_all` with `winRateBelow` (R3538007) over both rows, strictly lower than this card's; the
//! Radiant face spares its controller's own. No recorded winrate counts as 50%, KPIs itself too (R3538000). Its
//! preview (R280, R10343016) names what it would destroy now, never a card its controller may not read (R177).

use jackioh_engine::effects::unreadable_by;
use jackioh_engine::prelude::*;
use jackioh_engine::subsystems;

pub const ID: &str = "stinkyscapeplus-164";

/// The words of its text the preview counts, base and Radiant.
const DESTROYED: [&str; 2] = [
    "every card with a lower win rate than this",
    "every enemy card with a lower win rate than this",
];

/// R10343016: what `controller`'s KPIs would destroy now that they may read; a Spell-immune Unit is passed by.
fn seen_below(state: &GameState, controller: PlayerId, enemy_only: bool) -> Vec<String> {
    let mine = (!enemy_only).then_some(controller);
    let sides: Vec<PlayerId> = mine.into_iter().chain([opponent_of(controller)]).collect();
    subsystems::acting_permanents(state, &sides)
        .into_iter()
        .filter(|card| lower_win_rate(&card.def_id, ID))
        .filter(|card| !immune_to_spells(state, card) && !unreadable_by(state, card).contains(&controller))
        .map(|card| card.id)
        .collect()
}

fn face(enemy_only: bool) -> Script {
    Script {
        preview: Some(condition_hook(move |ctx| -> Vec<PreviewValue> {
            let ids = seen_below(ctx.state, ctx.controller, enemy_only);
            vec![PreviewValue {
                label: DESTROYED[usize::from(enemy_only)].to_string(),
                value: ids.len() as i32,
                display: None,
                ids: Some(ids),
            }]
        })),
        cry: Some(hook(move |_ctx| {
            vec![destroy_all(json_as(json!({
                "side": if enemy_only { "enemy" } else { "any" },
                "rows": ["units", "backrow"],
                "winRateBelow": ID,
            })))]
        })),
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
    use super::*;
    use crate::testing::*;

    const HIGH: &str = "core-008";
    const LOW: &str = "core-013";
    const LOW_BACKROW: &str = "core-014";
    /// A backrow permanent with a high winrate, answering no play (C #4 Palantir would steal and cast KPIs).
    const HIGH_BACKROW: &str = "core-006";
    const EVEN: &str = "stand-in (3) 9/9";

    fn table(cards: Vec<(&str, i32, i32)>) -> WinRateTable {
        WinRateTable {
            patch: "v0.3.X".to_string(),
            source: WinRateSource::Provisional,
            cards: cards
                .into_iter()
                .map(|(id, wins, games)| WinRateRow {
                    id: id.to_string(),
                    wins,
                    games,
                })
                .collect(),
        }
    }

    fn records() -> Vec<(&'static str, i32, i32)> {
        vec![
            (ID, 600, 1000),
            (HIGH, 800, 1000),
            (HIGH_BACKROW, 800, 1000),
            (LOW, 200, 1000),
            (LOW_BACKROW, 200, 1000),
        ]
    }

    fn board(radiant: bool, seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [card_spec(ID, radiant), "core-005"],
                "field": [
                    { "def": HIGH, "lane": 1 },
                    { "def": LOW, "lane": 2 },
                    { "def": EVEN, "lane": 3 },
                ],
                "backrow": [
                    { "def": HIGH_BACKROW, "lane": 1 },
                    { "def": LOW_BACKROW, "lane": 2 },
                ],
                "library": filler(8),
                "mana": 4,
            },
            "p2": {
                "hand": ["core-005"],
                "field": [
                    { "def": HIGH, "lane": 1 },
                    { "def": LOW, "lane": 2 },
                    { "def": EVEN, "lane": 3 },
                ],
                "backrow": [
                    { "def": HIGH_BACKROW, "lane": 1 },
                    { "def": LOW_BACKROW, "lane": 2 },
                ],
                "library": filler(8),
            },
        }))
    }

    fn unit_defs(s: &Scenario, player: PlayerId) -> Vec<String> {
        let mut defs: Vec<String> = (1..=5)
            .filter_map(|lane| s.unit(player, lane))
            .map(|unit| unit.def_id.clone())
            .collect();
        defs.sort();
        defs
    }

    fn backrow_defs(s: &Scenario, player: PlayerId) -> Vec<String> {
        let mut defs: Vec<String> = (1..=5)
            .filter_map(|lane| s.backrow(player, lane))
            .map(|card| card.def_id.clone())
            .collect();
        defs.sort();
        defs
    }

    #[test]
    fn r3538007_base_destroys_every_lower_card_on_both_sides_and_rows() {
        crate::register_all();
        register_win_rates(table(records()));
        let mut s = board(false, "kpis");
        s.play(ID, json!({}));
        for player in [P1, P2] {
            // The record-less stand-in counts as half, below KPIs' 60%, so it goes with the low.
            assert_eq!(unit_defs(&s, player), vec![HIGH.to_string()], "{player:?}");
            assert_eq!(backrow_defs(&s, player), vec![HIGH_BACKROW.to_string()], "{player:?}");
        }
        clear_overrides();
    }

    fn previewed(s: &Scenario) -> Vec<String> {
        let HandView::Cards(hand) = s.view(P1).you.hand else {
            return vec![];
        };
        let kpis = must(hand.into_iter().find(|card| card.def_id == ID), "KPIs in hand");
        let values = must(kpis.preview, "its preview");
        assert_eq!(values.len(), 1);
        let ids = values[0].ids.clone().unwrap_or_default();
        let label = DESTROYED[usize::from(kpis.radiant)];
        assert_eq!((values[0].label.as_str(), values[0].value), (label, ids.len() as i32));
        ids
    }

    #[test]
    fn r10343016_its_preview_names_the_cards_it_then_destroys() {
        crate::register_all();
        register_win_rates(table(records()));
        for (radiant, sides) in [(false, vec![P1, P2]), (true, vec![P2])] {
            let mut s = board(radiant, "kpis-preview");
            let named = previewed(&s);
            let low = |player: PlayerId| {
                [s.unit_at(player, 2).id, s.unit_at(player, 3).id, must(s.backrow(player, 2), "the low backrow card").id]
            };
            let expected: Vec<String> = sides.into_iter().flat_map(low).collect();
            assert_eq!(named, expected);
            s.play(ID, json!({}));
            for id in &named {
                assert!(find_instance(s.state(), id).is_none_or(|card| card.zone.z() != ZoneName::Field), "{id}");
            }
        }
        clear_overrides();
    }

    #[test]
    fn r177_r10343016_its_preview_never_names_an_enemy_face_down_card() {
        crate::register_all();
        register_win_rates(table(records()));
        let trap = "core-041"; // Sheepish, with no record: half, below KPIs' 60%
        let s = scenario(json!({
            "p1": { "hand": [ID], "mana": 4 },
            "p2": { "backrow": [{ "def": trap, "lane": 1 }] },
        }));
        assert!(previewed(&s).is_empty());
        clear_overrides();
    }

    #[test]
    fn r3538007_radiant_spares_your_own() {
        crate::register_all();
        register_win_rates(table(records()));
        let mut s = board(true, "kpis-radiant");
        s.play(ID, json!({}));
        assert_eq!(unit_defs(&s, P1), vec![HIGH.to_string(), LOW.to_string(), EVEN.to_string()]);
        assert_eq!(backrow_defs(&s, P1), vec![HIGH_BACKROW.to_string(), LOW_BACKROW.to_string()]);
        assert_eq!(unit_defs(&s, P2), vec![HIGH.to_string()]);
        assert_eq!(backrow_defs(&s, P2), vec![HIGH_BACKROW.to_string()]);
        clear_overrides();
    }

    #[test]
    fn r3538000_a_card_with_no_record_counts_as_half_and_so_does_kpis() {
        crate::register_all();
        // KPIs holds no row, so it counts as 50%: 49% goes, 51% and the record-less stay.
        register_win_rates(table(vec![(LOW, 490, 1000), (HIGH, 510, 1000)]));
        let mut s = board(false, "kpis-half");
        s.play(ID, json!({}));
        for player in [P1, P2] {
            assert_eq!(unit_defs(&s, player), vec![HIGH.to_string(), EVEN.to_string()], "{player:?}");
        }
        clear_overrides();
    }
}
