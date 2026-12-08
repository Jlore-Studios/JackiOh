//! SPEC §8.12 S+ #136 Crawler Assembly Line (§6.3; R64, R384, R430, R1420, R1751000, R3535000, R4154301).
//! One Activate of 1 use a turn (R384), its one Crawler a label and no param (R482). It summons a Crawler (S+ #120)
//! by R64: the leftmost open unit zone, else the leftmost empty Locked one (R688); offered only while the unit
//! row has a zone for it (R430, `first_entry_zone`). The arrival adds nothing; the Crawler's Death adds or
//! cheapens a Toxopid (R4154301; through v0.6.6h the first to arrive added one, R3560000).

use jackioh_engine::effects::summon;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-136";

/// One use a turn (R384).
const USES: i32 = 1;

const CRAWLER: &str = "stinkyscapeplus-120";

/// R430, R5966000: "Summon a Crawler" needs its whole fit: a unit zone, or a GIGA's four zones.
fn has_room(state: &GameState, player: PlayerId, radiant: bool) -> bool {
    summon_lands_for(state, player, CRAWLER, radiant)
}

fn assembly_line(radiant: bool) -> Script {
    let label = if radiant { "Summon a Radiant Crawler" } else { "Summon a Crawler" };
    let activation = ActivationDecl {
        id: "assemble".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: Some(condition_hook(move |c| has_room(c.state, c.controller, radiant))),
        has: None,
        run: hook(move |_ctx| vec![summon(json_as(json!({ "defId": CRAWLER, "radiant": radiant })))]),
    };
    Script {
        activations: vec![activation],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: assembly_line(false),
        radiant: assembly_line(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{next_turn_of, weapon_board};
    use jackioh_engine::subsystems::activate::activate_actions_for;
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;
    const STAND_IN: &str = "stand-in (0) 1/1";
    const TOXOPID: &str = "stinkyscapeplus-121";

    fn assembling(radiant: bool, field: Value) -> Scenario {
        weapon_board(
            "s136",
            json!({ "backrow": [{ "def": ID, "radiant": radiant }], "field": field }),
            json!({}),
        )
    }

    fn activations(s: &Scenario) -> usize {
        activate_actions_for(s.state(), P1, s.card(ID)).len()
    }

    fn crawlers(s: &Scenario) -> Vec<(i32, CardInstance)> {
        (1..=UNIT_ZONES)
            .filter_map(|lane| s.unit(P1, lane).map(|unit| (lane, unit)))
            .filter(|(_, card)| card.def_id == CRAWLER)
            .collect()
    }

    /// R482: its one use a turn is the label `Activate:`, no param, on both faces.
    #[test]
    fn r482_the_one_use_is_its_label_and_no_param() {
        let def = crate::card_def(ID);
        assert!(def.params.is_none());
        for face in [&def.base, &def.radiant] {
            assert!(face.text.starts_with("Activate: Summon a "), "{}", face.text);
        }
        assert_eq!(USES, 1);
    }

    mod base {
        use super::*;

        #[test]
        fn r384_activate_summons_a_crawler_once_a_turn() {
            let mut s = assembling(false, json!([{ "def": STAND_IN, "lane": 1 }]));
            assert_eq!(activations(&s), 1);
            s.activate(ID, json!({ "ability": "assemble" }));
            let found = crawlers(&s);
            assert_eq!(found.iter().map(|(lane, _)| *lane).collect::<Vec<_>>(), vec![2], "the leftmost open zone (R64)");
            assert!(!found[0].1.radiant);
            // The uses are spent: a second is refused, and the Crawler stands alone.
            assert_eq!(activations(&s), 0);
            s.expect_refused(|s| s.activate(ID, json!({ "ability": "assemble" })));
            assert_eq!(crawlers(&s).len(), USES as usize);
            // It works again next turn.
            next_turn_of(&mut s, P1);
            assert_eq!(activations(&s), 1);
            s.activate(ID, json!({ "ability": "assemble" }));
            assert_eq!(crawlers(&s).len(), 2 * USES as usize);
        }

        #[test]
        fn r4154301_the_crawlers_it_summons_bring_no_toxopid_as_they_arrive() {
            let mut s = assembling(false, json!([]));
            s.activate(ID, json!({ "ability": "assemble" }));
            let toxopids = |s: &Scenario| s.hand(P1).iter().filter(|card| card.def_id == TOXOPID).count();
            assert_eq!(crawlers(&s).len(), 1);
            assert_eq!(toxopids(&s), 0, "only a Crawler's Death adds one");
            next_turn_of(&mut s, P1);
            s.activate(ID, json!({ "ability": "assemble" }));
            assert_eq!(toxopids(&s), 0);
        }

        #[test]
        fn r430_not_offered_with_a_full_unit_row() {
            let mut s = assembling(false, json!(vec![STAND_IN; UNIT_ZONES as usize]));
            assert_eq!(activations(&s), 0);
            s.expect_refused(|s| s.activate(ID, json!({ "ability": "assemble" })));
            assert!(crawlers(&s).is_empty());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r384_activate_summons_a_radiant_crawler() {
            let mut s = assembling(true, json!([]));
            s.activate(ID, json!({ "ability": "assemble" }));
            let found = crawlers(&s);
            assert_eq!(found.len(), 1);
            assert!(found[0].1.radiant);
            s.expect_refused(|s| s.activate(ID, json!({ "ability": "assemble" })));
        }

        #[test]
        fn r430_not_offered_with_a_full_unit_row() {
            let s = assembling(true, json!(vec![STAND_IN; UNIT_ZONES as usize]));
            assert_eq!(activations(&s), 0);
        }
    }

    /// p1's unit row filled at `lanes`, the lasting GIGA held (R5700060).
    fn under_giga(radiant: bool, lanes: &[i32]) -> Scenario {
        let field: Vec<Value> = lanes.iter().map(|lane| json!({ "def": STAND_IN, "lane": lane })).collect();
        let mut s = assembling(radiant, json!(field));
        crate::hold_lasting_giga(&mut s, P1);
        s
    }

    #[test]
    fn r5966000_under_the_lasting_giga_with_no_fit_it_is_not_offered_and_with_one_its_unit_lands_giga() {
        for radiant in [false, true] {
            let mut s = under_giga(radiant, &[1, 2, 3, 4]);
            assert_eq!(activations(&s), 0, "radiant {radiant}");
            s.expect_refused(|s| s.activate(ID, json!({ "ability": "assemble" })));
            assert!(crawlers(&s).is_empty(), "radiant {radiant}");

            let mut s = under_giga(radiant, &[1, 2, 3]);
            assert_eq!(activations(&s), 1, "radiant {radiant}");
            s.activate(ID, json!({ "ability": "assemble" }));
            let crawler = s.unit_at(P1, 4);
            assert_eq!(crawler.def_id, CRAWLER, "radiant {radiant}");
            assert_eq!(crawler.giga, Some(true), "radiant {radiant}");
        }
    }

    #[test]
    fn r5966000_r767000_the_script_kept_before_5966_offers_it_with_one_open_zone() {
        crate::under_kept(ID, crate::history::crawler_assembly_line_before_5966(), || {
            for radiant in [false, true] {
                let s = under_giga(radiant, &[1, 2, 3, 4]);
                assert_eq!(activations(&s), 1, "radiant {radiant}");
            }
        });
    }
}
