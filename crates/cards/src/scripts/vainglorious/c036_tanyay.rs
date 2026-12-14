//! SPEC §8.16 VG #36 Tanyay (R5865100, R5865853, R963, R5238008, R1126). Cry: a fresh Grumpjaw (VG #35) is summoned on
//! the opponent's side (R64's placement), remembered (`rememberAs`), then Allured by Tanyay's controller
//! (`allure_unit`): at the start of their next turn they steal it (R963). Radiant: the Grumpjaw is Frozen
//! too, so the opponent cannot use it in between.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-036";

const GRUMPJAW: &str = "vainglorious-035";
/// Where the summoned Grumpjaw's id is kept.
const GRUMPJAW_KEY: &str = "grumpjaw";

/// The summoned Grumpjaw, once it landed.
fn summoned(ctx: &mut EffectContext<'_>) -> Vec<String> {
    recalled(ctx, GRUMPJAW_KEY)
        .and_then(|id| id.as_str().map(str::to_string))
        .into_iter()
        .collect()
}

fn cry(frozen: bool) -> Vec<Effect> {
    let mut effects = vec![summon(json_as(json!({
        "defId": GRUMPJAW,
        "player": "enemy",
        "rememberAs": GRUMPJAW_KEY,
    })))];
    if frozen {
        effects.push(for_each_card(ForEachCardArgs {
            cards: Arc::new(summoned),
            each: Arc::new(|id| {
                freeze(json_as(
                    json!({ "target": { "of": "instance", "instanceId": id } }),
                ))
            }),
        }));
    }
    effects.push(for_each_card(ForEachCardArgs {
        cards: Arc::new(summoned),
        each: Arc::new(|id| {
            allure_unit(AllureUnitArgs {
                instance_id: Some(id.to_string()),
                random_enemy: None,
            })
        }),
    }));
    effects
}

pub fn script() -> CardScripts {
    CardScripts {
        base: Script {
            cry: Some(hook(|_ctx| cry(false))),
            ..Script::default()
        },
        radiant: Script {
            cry: Some(hook(|_ctx| cry(true))),
            ..Script::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{GRUMPJAW, ID};

    fn board(radiant: bool) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "tanyay",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": crate::filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn grumpjaw(s: &Scenario) -> Option<CardInstance> {
        [P1, P2]
            .into_iter()
            .flat_map(|player| (1..=5).filter_map(move |lane| s.unit(player, lane)))
            .find(|card| card.def_id == GRUMPJAW)
    }

    fn check(radiant: bool) {
        let mut s = board(radiant);
        let tanyay = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == ID)
            .expect("in hand")
            .id;
        s.play(tanyay.as_str(), json!({ "zone": 1 }));
        let grump = grumpjaw(&s).expect("a Grumpjaw was summoned");
        assert_eq!(grump.controller, P2);
        assert_eq!(grump.radiant, false);
        assert_eq!(grump.frozen.is_some(), radiant);
        s.end_turn();
        assert_eq!(grumpjaw(&s).expect("still there").controller, P2);
        s.end_turn();
        assert_eq!(grumpjaw(&s).expect("stolen").controller, P1);
    }

    #[test]
    fn r5865853_base_the_opponents_grumpjaw_is_stolen_at_the_start_of_your_next_turn() {
        check(false);
    }

    #[test]
    fn r5865853_radiant_the_grumpjaw_comes_frozen_and_is_stolen_too() {
        check(true);
    }
}
