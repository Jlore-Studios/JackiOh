//! SPEC §8.16 VG #97 Deathstalker Dario (R5865100, R7758000, R7760010, R7760011, R7782006; §6.3, R62, R127,
//! R458).
//! Disciple of #69 Yates. Cry: while its controller has a Mighty Yates (`heroic_mighty`), the eternal hunt:
//! `damage_all` of the enemy Units, a `forRestOfGame` on the opponent whose `delayed` summons a #97.1 MOUSE for
//! them at each of their turn starts (Radiant: Radiant, and one now), and a #97.2 build-a-companion for its
//! controller (Radiant: Radiant). Else Yates through `addWherever` (Radiant: Radiant) and the hunt: 3 MOUSEs to
//! hand (Radiant: 3 Radiant MOUSEs summoned for the opponent).

use jackioh_engine::effects::for_rest_of_game;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-097";

const YATES: &str = "vainglorious-069";
const MOUSE: &str = "vainglorious-097-1";
const COMPANION: &str = "vainglorious-097-2";
const MICE: usize = 3;
const HUNT_DAMAGE: i32 = 2;
const RADIANT_HUNT_DAMAGE: i32 = 4;
const ETERNAL_HUNT: &str = "eternalHunt";
/// The hunt's badge (R169).
const HUNT_LABEL: &str = "For the rest of the game, summon a MOUSE for your opponent at the start of their turn.";
const RADIANT_HUNT_LABEL: &str =
    "For the rest of the game, summon a Radiant MOUSE for your opponent at the start of their turn.";

fn mouse_for_opponent(radiant: bool) -> Effect {
    summon(json_as(json!({ "defId": MOUSE, "player": "enemy", "radiant": radiant })))
}

fn eternal_hunt(radiant: bool) -> Vec<Effect> {
    let mut effects = vec![damage_all(json_as(json!({
        "amount": if radiant { RADIANT_HUNT_DAMAGE } else { HUNT_DAMAGE },
        "side": "enemy",
        "heroes": false,
    })))];
    if radiant {
        effects.push(mouse_for_opponent(true));
    }
    effects.push(for_rest_of_game(json_as(json!({
        "step": ETERNAL_HUNT,
        "label": if radiant { RADIANT_HUNT_LABEL } else { HUNT_LABEL },
        "player": "enemy",
        "data": { "radiant": radiant },
    }))));
    effects.push(summon(json_as(json!({ "defId": COMPANION, "radiant": radiant }))));
    effects
}

fn cry(ctx: &mut EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    if heroic_mighty(ctx.state, ctx.controller, YATES) {
        return eternal_hunt(radiant);
    }
    let mut effects =
        vec![add_wherever(AddWhereverArgs { def_id: YATES.to_string(), radiant: radiant.then_some(true) })];
    effects.extend((0..MICE).map(|_| {
        if radiant {
            mouse_for_opponent(true)
        } else {
            add_to_hand(json_as(json!({ "defId": MOUSE })))
        }
    }));
    effects
}

/// R7782006: at each of the opponent's turn starts, a MOUSE for the player whose turn starts; the face is carried
/// in the entry (R127).
fn delayed(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let radiant = ctx.data.get("radiant").and_then(Value::as_bool) == Some(true);
    let side = if ctx.state.active == ctx.controller { "self" } else { "enemy" };
    vec![summon(json_as(json!({ "defId": MOUSE, "player": side, "radiant": radiant })))]
}

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| cry(ctx, radiant))),
        delayed: Some(hook(delayed)),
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
    use crate::mark_mighty;
    use crate::testing::*;

    use super::{COMPANION, ID, MOUSE, YATES};

    const ENEMY: &str = "stand-in (1) 2/5";

    fn board(radiant: bool, hand: Vec<Value>) -> Scenario {
        let _preview = preview_sets(&[SetName::Vainglorious]);
        let mut cards = vec![json!({ "def": ID, "radiant": radiant })];
        cards.extend(hand);
        scenario(json!({
            "p1": { "hand": cards, "mana": 10, "library": filler(6) },
            "p2": { "field": [ENEMY], "library": filler(6) },
        }))
    }

    fn mice_on(s: &Scenario, seat: PlayerId) -> Vec<CardInstance> {
        s.state().players[seat].units.iter().flatten().filter_map(|pile| pile.last()).filter(|c| c.def_id == MOUSE).cloned().collect()
    }

    mod base {
        use super::*;

        /// R7760011: Yates to hand, and 3 MOUSEs.
        #[test]
        fn r7782006_adds_yates_and_goes_hunting() {
            let mut s = board(false, vec![]);
            s.play(ID, json!({}));
            let hand = s.hand(P1);
            assert_eq!(def_ids(&hand), vec![YATES.to_string(), MOUSE.to_string(), MOUSE.to_string(), MOUSE.to_string()]);
            assert!(mice_on(&s, P2).is_empty());
        }

        /// R7782006: the eternal hunt: 2 damage to every enemy Unit, a MOUSE for the opponent at each of their
        /// turn starts, and a build-a-companion.
        #[test]
        fn r7782006_mighty_goes_on_the_eternal_hunt() {
            let mut s = board(false, vec![json!({ "def": YATES })]);
            mark_mighty(&mut s, P1, YATES);
            s.play(ID, json!({}));
            assert_eq!(s.unit_at(P2, 1).damage, 2);
            assert!(mice_on(&s, P2).is_empty(), "none now on the base face");
            let companion = s.state().players[P1].backrow.iter().flatten().find(|c| c.def_id == COMPANION).cloned();
            assert!(companion.is_some_and(|c| !c.radiant));
            s.end_turn();
            let mice = mice_on(&s, P2);
            assert_eq!(mice.len(), 1, "one at their turn start");
            assert!(!mice[0].radiant && mice[0].controller == P2);
            s.end_turn();
            assert_eq!(mice_on(&s, P2).len(), 1, "not at its controller's turn");
            s.end_turn();
            assert_eq!(mice_on(&s, P2).len(), 2, "and at each of theirs after");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7782006_adds_a_radiant_yates_and_summons_3_radiant_mice_for_the_opponent() {
            let mut s = board(true, vec![]);
            s.play(ID, json!({}));
            let hand = s.hand(P1);
            assert_eq!(def_ids(&hand), vec![YATES.to_string()]);
            assert!(hand[0].radiant);
            let mice = mice_on(&s, P2);
            assert_eq!(mice.len(), 3);
            assert!(mice.iter().all(|mouse| mouse.radiant && mouse.controller == P2));
        }

        #[test]
        fn r7782006_mighty_radiant_hunt_deals_4_and_summons_a_mouse_now() {
            let mut s = board(true, vec![json!({ "def": YATES })]);
            mark_mighty(&mut s, P1, YATES);
            s.play(ID, json!({}));
            assert_eq!(s.unit_at(P2, 1).damage, 4);
            assert_eq!(mice_on(&s, P2).len(), 1, "one now");
            let companion = s.state().players[P1].backrow.iter().flatten().find(|c| c.def_id == COMPANION).cloned();
            assert!(companion.is_some_and(|c| c.radiant));
            s.end_turn();
            let mice = mice_on(&s, P2);
            assert_eq!(mice.len(), 2, "and one at their turn start");
            assert!(mice.iter().all(|mouse| mouse.radiant));
        }
    }
}
