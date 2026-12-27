//! SPEC §8.16 VG #98 ICE (R5865100, R7780006, R7760000, R7769020, R7769023, R9455000).
//! Once Per Game; engine E's pack of the set of the play before it, Core with none (R7780006). "You keep them if you
//! win": the opening is recorded on its opener's side (R7769024) and the server grants a ranked winner its cards
//! (R7769025, R7769026).
//! Its tests also prove R7769021.
//! R9023000: in hand, the set of the pack it would open, or the dash once spent.

use jackioh_engine::effects::{OpenCardPackArgs, open_card_pack};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-098";

fn pack_set(state: &GameState, player: PlayerId) -> SetName {
    face_up_play_before(state, player, ID)
        .and_then(|record| find_def(Some(state), &record.def_id).map(|def| def.set))
        .unwrap_or(SetName::Core)
}

fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Hand {
            return vec![];
        }
        let spent = once_per_game_spent(ctx.state, ctx.controller, ID);
        let set = (!spent).then(|| pack_set(ctx.state, ctx.controller).as_str().to_string());
        vec![PreviewValue {
            label: "the set of the last card you played".to_string(),
            value: i32::from(!spent),
            display: Some(set.unwrap_or_else(|| NOTHING_REMEMBERED.to_string())),
            ids: None,
        }]
    })
}

fn face(radiant: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            reads_play_before: Some(true),
            ..StaticFlags::default()
        }),
        preview: Some(preview()),
        cry: Some(hook(move |ctx| {
            let set = pack_set(ctx.state, ctx.controller);
            let pity_bump = radiant.then(|| param(&*ctx, "pity"));
            once_per_game(ctx, ID, vec![open_card_pack(OpenCardPackArgs { set, pity_bump })])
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

    const CLASSIC_UNIT: &str = "classic-041";

    fn seated(radiant_face: bool, hand: Value) -> Scenario {
        let mut cards = hand.as_array().cloned().unwrap_or_default();
        cards.push(json!({ "def": ID, "radiant": radiant_face }));
        cards.push(json!({ "def": ID, "radiant": radiant_face }));
        cards.push(json!(FILLER));
        scenario(json!({
            "seed": "ice",
            "p1": { "hand": cards, "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }))
    }

    fn opened(s: &Scenario, since: usize) -> Vec<String> {
        s.events()[since..]
            .iter()
            .filter_map(|event| match event {
                GameEvent::Summoned { def_id, .. } | GameEvent::AddedToHand { def_id, .. } => {
                    Some(def_id.clone())
                }
                _ => None,
            })
            .collect()
    }

    fn an_ice(s: &Scenario) -> String {
        s.hand(P1)
            .into_iter()
            .find(|card| card.def_id == ID)
            .expect("an ICE in hand")
            .id
    }

    #[test]
    fn r7780006_with_no_play_before_it_the_pack_is_core_and_opens() {
        let mut s = seated(false, json!([]));
        assert_eq!(pack_set(s.state(), P1), SetName::Core);
        let ice = an_ice(&s);
        s.play(ice.as_str(), json!({}));
        assert!(once_per_game_spent(s.state(), P1, ID), "the pack was opened");
    }

    #[test]
    fn r7780006_the_pack_is_of_the_set_of_the_play_before_it_kept_past_its_own() {
        let mut s = seated(false, json!([CLASSIC_UNIT]));
        s.play(CLASSIC_UNIT, json!({ "zone": 1 }));
        assert_eq!(pack_set(s.state(), P1), SetName::Classic);
        let ice = an_ice(&s);
        s.play(ice.as_str(), json!({}));
        let log = s.state().players[P1].game_log.clone().expect("a log");
        assert_eq!(
            log.play_before_last.map(|play| play.def_id),
            Some(CLASSIC_UNIT.to_string())
        );
    }

    #[test]
    fn r7780006_a_game_with_no_ice_played_keeps_no_play_before_last() {
        let mut s = seated(false, json!([CLASSIC_UNIT]));
        s.play(CLASSIC_UNIT, json!({ "zone": 1 }));
        let log = s.state().players[P1].game_log.clone().expect("a log");
        assert_eq!(log.play_before_last, None);
    }

    #[test]
    fn r7760000_a_second_ice_opens_nothing() {
        let mut s = seated(true, json!([]));
        let first = an_ice(&s);
        s.play(first.as_str(), json!({}));
        assert!(once_per_game_spent(s.state(), P1, ID));
        let second = new_instance(s.state_mut(), ID, P1, Zone::Hand { player: P1 });
        s.state_mut().players[P1].hand.push(second.clone());
        s.state_mut().players[P1].mana.current = 10;
        let since = s.events().len();
        s.play(second.id.as_str(), json!({}));
        assert!(opened(&s, since).is_empty());
    }

    /// Seeds tried for a pack that holds a Unit.
    const SEEDS: usize = 8;

    /// R7769023: every Unit of the pack ICE opened is landed for its opener: summoned, or to hand with no room.
    fn summons_its_contents(radiant_face: bool) {
        let mut units = 0;
        for n in 0..SEEDS {
            let mut s = scenario(json!({
                "seed": format!("ice-contents-{n}"),
                "p1": { "hand": [{ "def": ID, "radiant": radiant_face }, FILLER], "library": filler(4), "mana": 10 },
                "p2": { "hand": [FILLER], "library": filler(4) },
            }));
            let since = s.events().len();
            s.play(ID, json!({}));
            let packs = s.state().players[P1].opened_packs.clone().expect("a pack opened");
            assert_eq!(packs.len(), 1, "seed {n}: one pack");
            assert!(!packs[0].slots.is_empty(), "seed {n}: the pack holds cards");
            let landed = opened(&s, since);
            for slot in &packs[0].slots {
                if card_def(&slot.def_id).type_ != CardType::Unit {
                    continue;
                }
                units += 1;
                assert!(
                    landed.contains(&slot.def_id),
                    "seed {n}: {} was not summoned: {landed:?}",
                    slot.def_id
                );
            }
        }
        assert!(units > 0, "no pack of {SEEDS} held a Unit");
    }

    #[test]
    fn r7769023_base_summons_its_contents() {
        summons_its_contents(false);
    }

    #[test]
    fn r7769023_radiant_summons_its_contents() {
        summons_its_contents(true);
    }
    /// R7769023: the face's pity bump.
    fn pity_on(radiant_face: bool) -> i32 {
        let s = seated(radiant_face, json!([]));
        let ice = s.card(an_ice(&s).as_str()).clone();
        param_value(s.state(), Some(&ice), "pity", ParamValueOptions::default())
    }

    #[test]
    fn r7769023_the_radiant_face_prints_a_pity_bump_of_5() {
        assert_eq!(pity_on(true), 5);
    }

    /// The pack ICE opens with its `pity` tuned to `pity` (R386).
    fn pack_with_pity(radiant_face: bool, pity: i32, n: usize) -> Vec<PrintedRarity> {
        let mut s = scenario(json!({
            "seed": format!("ice-pity-{n}"),
            "p1": { "hand": [{ "def": ID, "radiant": radiant_face }, FILLER], "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.card_mut(ID).tuning = Some(json_as(json!({ "set": { "pity": pity } })));
        s.play(ID, json!({}));
        let packs = s.state().players[P1].opened_packs.clone().expect("a pack opened");
        packs[0].slots.iter().map(|slot| slot.rarity).collect()
    }

    #[test]
    fn r7769021_r7769023_a_radiant_bump_raised_to_the_mythic_threshold_forces_every_pity_rarity_in() {
        // R7769021: a bump of 29 forces every pity rarity in.
        for n in 0..4 {
            let rarities = pack_with_pity(true, 29, n);
            for rarity in [
                PrintedRarity::Epic,
                PrintedRarity::Legendary,
                PrintedRarity::Mythic,
            ] {
                assert!(
                    rarities.contains(&rarity),
                    "seed {n}: no {rarity:?} in {rarities:?}"
                );
            }
        }
    }

    #[test]
    fn r7769023_the_base_face_opens_with_no_bump_whatever_its_tuning() {
        // The base face passes no bump, so some pack lacks a Mythic.
        assert!((0..8).any(|n| !pack_with_pity(false, 29, n).contains(&PrintedRarity::Mythic)));
    }

    #[test]
    fn r9455000_a_second_ice_after_a_fused_one_opens_nothing_and_the_first_reads_the_play_before_it() {
        for fused in [None, Some(0), Some(1)] {
            let mut s = seated(false, json!([CLASSIC_UNIT]));
            let ices: Vec<String> = s
                .hand(P1)
                .into_iter()
                .filter(|card| card.def_id == ID)
                .map(|card| card.id)
                .collect();
            if let Some(at) = fused {
                assert_ne!(s.fuse_in(ices[at].as_str(), MENACE).def_id, ID);
            }
            s.play(CLASSIC_UNIT, json!({ "zone": 1 }));
            for ice in &ices {
                s.state_mut().players[P1].mana.current = 10;
                s.play(ice.as_str(), json!({}));
            }
            let packs = s.state().players[P1].opened_packs.clone().expect("a pack opened");
            assert_eq!(packs.len(), 1, "fused: {fused:?}");
            assert_eq!(packs[0].set, SetName::Classic, "fused: {fused:?}");
        }
    }

    /// R9455000: a past version (R3538002) shares the mark, and its hand copy shows it.
    #[test]
    fn r9455000_a_past_version_shares_the_mark_and_shows_it_spent() {
        let past = jackioh_engine::catalog::past_ids_of(ID)
            .pop()
            .expect("a past ICE");
        let mut s = seated(false, json!([]));
        let first = an_ice(&s);
        s.play(first.as_str(), json!({}));
        let second = new_instance(s.state_mut(), &past, P1, Zone::Hand { player: P1 });
        s.state_mut().players[P1].hand.push(second.clone());
        assert_eq!(once_per_game_spent_in_hand(s.state(), &second, P1), Some(true));
        s.state_mut().players[P1].mana.current = 10;
        s.play(second.id.as_str(), json!({}));
        assert_eq!(s.state().players[P1].opened_packs.as_ref().map(Vec::len), Some(1));
    }

    /// R9455000: the preview asks the mark the Cry asks, whatever the hand copy's own id is.
    #[test]
    fn r9455000_once_spent_a_fused_and_a_past_ice_preview_the_dash() {
        let past = jackioh_engine::catalog::past_ids_of(ID)
            .pop()
            .expect("a past ICE");
        for (def, fused) in [(ID, false), (ID, true), (past.as_str(), false)] {
            let mut s = seated(false, json!([]));
            let first = an_ice(&s);
            let mut second = new_instance(s.state_mut(), def, P1, Zone::Hand { player: P1 });
            s.state_mut().players[P1].hand.push(second.clone());
            if fused {
                second = s.fuse_in(second.id.as_str(), MENACE);
                assert_ne!(second.def_id, ID);
            }
            let shown = |set: &str| format!("the set of the last card you played {{{set}}}");
            assert_eq!(braced(&s, P1, &second), shown("Core"), "{def}, fused: {fused}");
            s.play(first.as_str(), json!({}));
            assert_eq!(braced(&s, P1, &second), shown("—"), "{def}, fused: {fused}");
        }
    }

    #[test]
    fn r9023000_in_hand_it_names_the_set_of_the_pack_it_then_opens() {
        for radiant in [false, true] {
            let mut s = seated(radiant, json!([CLASSIC_UNIT]));
            s.play(CLASSIC_UNIT, json!({ "zone": 1 }));
            assert_eq!(
                braced_in_hand(&s, P1, ID),
                "the set of the last card you played {Classic}"
            );
            let ice = an_ice(&s);
            s.play(ice.as_str(), json!({}));
            let packs = s.state().players[P1].opened_packs.clone().expect("a pack opened");
            assert_eq!(packs[0].set, SetName::Classic);
        }
    }

    #[test]
    fn r9023000_with_no_play_it_names_core_and_once_spent_nothing() {
        for radiant in [false, true] {
            let mut s = seated(radiant, json!([]));
            assert_eq!(
                braced_in_hand(&s, P1, ID),
                "the set of the last card you played {Core}"
            );
            let ice = an_ice(&s);
            s.play(ice.as_str(), json!({}));
            let second = new_instance(s.state_mut(), ID, P1, Zone::Hand { player: P1 });
            s.state_mut().players[P1].hand.push(second.clone());
            assert_eq!(braced(&s, P1, &second), "the set of the last card you played {—}");
        }
    }
}
