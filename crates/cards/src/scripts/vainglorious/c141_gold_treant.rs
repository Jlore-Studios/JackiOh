//! SPEC §8.16 VG #141 Gold Treant (R5865100, R7775000, R5238002, R1840005).
//! The Treants' shape (#141 to #144 call [`treant`]): the base face has `plays_on_either_side` (R5238002), so
//! played on the other side its controller is the opponent, and its Death's "your opponent" is its
//! controller's opponent (R7775000). The Radiant face plays on its owner's side and rewards its controller.

use jackioh_engine::effects::{GainMarketCreditsArgs, gain_market_credits};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-141";

/// R7775000: a Treant's face: its Death gives `reward` to its controller's opponent (base) or to its
/// controller (Radiant), and the base face can be played on either side.
pub(crate) fn treant(radiant: bool, reward: fn(&mut EffectContext<'_>, PlayerSpec) -> Vec<Effect>) -> Script {
    let to = if radiant { PlayerSpec::SelfSide } else { PlayerSpec::Enemy };
    Script {
        static_flags: (!radiant).then(|| StaticFlags {
            plays_on_either_side: Some(true),
            ..StaticFlags::default()
        }),
        death: Some(hook(move |ctx| reward(ctx, to))),
        ..Script::default()
    }
}

fn credits(ctx: &mut EffectContext<'_>, to: PlayerSpec) -> Vec<Effect> {
    vec![gain_market_credits(GainMarketCreditsArgs {
        amount: param(ctx, "credits"),
        player: Some(to),
    })]
}

pub fn script() -> CardScripts {
    CardScripts {
        base: treant(false, credits),
        radiant: treant(true, credits),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::ID;
    use crate::testing::*;

    /// A Treant played into lane 1 of `side`'s unit row, then destroyed by p1's Hit Job; its instance id.
    pub(crate) fn played_and_killed(s: &mut Scenario, id: &str, side: PlayerId) -> String {
        s.play(id, json!({ "zone": 1, "player": side }));
        let treant = s.card(id).id.clone();
        assert_eq!(s.card(id).controller, side, "it lands in that side's control");
        s.play(HIT_JOB, pick::targets(pick::id(&treant)));
        s.expect_in_zone(treant.as_str(), "graveyard");
        treant
    }

    /// p1 holds the Treant (`radiant`), a Hit Job and a filler, with mana to spare.
    pub(crate) fn treant_board(id: &str, radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "treant",
            "p1": { "hand": [card_spec(id, radiant), HIT_JOB, FILLER], "library": crate::filler(3), "mana": 10 },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }))
    }

    /// R7775000: the sides whose unit zones its plays are offered on.
    pub(crate) fn sides_of(s: &Scenario, id: &str) -> Vec<PlayerId> {
        let offered: Vec<PlayerId> = s
            .plays_of(id)
            .into_iter()
            .filter_map(|action| match action {
                ActionBody::Play { zone: Some(zone), .. } => Some(zone.player.unwrap_or(P1)),
                _ => None,
            })
            .collect();
        [P1, P2].into_iter().filter(|side| offered.contains(side)).collect()
    }

    fn sides_offered(radiant: bool) -> Vec<PlayerId> {
        sides_of(&treant_board(ID, radiant), ID)
    }

    fn credits_after(radiant: bool, side: PlayerId) -> (i32, i32) {
        let mut s = treant_board(ID, radiant);
        played_and_killed(&mut s, ID, side);
        (market_credits_of(s.state(), P1), market_credits_of(s.state(), P2))
    }

    mod base {
        use super::*;

        #[test]
        fn r7775000_on_your_side_its_death_gives_your_opponent_30_credits() {
            assert_eq!(credits_after(false, P1), (0, 30));
        }

        #[test]
        fn r7775000_it_can_be_played_on_either_side() {
            assert_eq!(sides_offered(false), vec![P1, P2]);
        }

        #[test]
        fn r7775000_on_the_other_side_its_death_gives_you_30_credits() {
            assert_eq!(credits_after(false, P2), (30, 0));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_death_gives_you_30_credits() {
            assert_eq!(credits_after(true, P1), (30, 0));
        }

        #[test]
        fn r7775000_it_cannot_be_played_on_the_other_side() {
            assert_eq!(sides_offered(true), vec![P1]);
        }
    }
}
