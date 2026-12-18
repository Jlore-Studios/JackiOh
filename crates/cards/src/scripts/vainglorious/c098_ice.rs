//! SPEC §8.16 VG #98 ICE (R5865100, R7780006, R7760000, R7769020).
//! Once Per Game; engine E's pack of the set of the play before it, Core with none (R7780006). "You keep them if you
//! win": the opening is recorded on its opener's side (R7769024) and the server grants a ranked winner its cards
//! (R7769025, R7769026).

use jackioh_engine::effects::{OpenCardPackArgs, open_card_pack};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-098";

fn pack_set(state: &GameState, player: PlayerId) -> SetName {
    face_up_play_before(state, player, ID)
        .and_then(|record| find_def(Some(state), &record.def_id).map(|def| def.set))
        .unwrap_or(SetName::Core)
}

fn face(radiant: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            reads_play_before: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |ctx| {
            let set = pack_set(ctx.state, ctx.controller);
            let pity_bump = radiant.then(|| param(&*ctx, "pity"));
            once_per_game(ctx, vec![open_card_pack(OpenCardPackArgs { set, pity_bump })])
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
                GameEvent::Summoned { def_id, .. } | GameEvent::AddedToHand { def_id, .. } => Some(def_id.clone()),
                _ => None,
            })
            .collect()
    }

    fn an_ice(s: &Scenario) -> String {
        s.hand(P1).into_iter().find(|card| card.def_id == ID).expect("an ICE in hand").id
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
        assert_eq!(log.play_before_last.map(|play| play.def_id), Some(CLASSIC_UNIT.to_string()));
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
}
