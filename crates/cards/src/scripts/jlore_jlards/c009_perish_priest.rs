//! SPEC §8.20 JJ #9 Perish Priest.
//! Prophet (§19.4) for each Unit beside it (§3.1), counted as the Cry resolves; the Radiant face counts all of its
//! controller's Units, itself included.

use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-009";

/// The Units on its controller's side beside this one, or, with `all`, every one there.
fn units_counted(ctx: &EffectContext<'_>, all: bool) -> i32 {
    if all {
        return active_units_of(ctx.state, ctx.controller).len() as i32;
    }
    let Some(me) = ctx.live_self() else {
        return 0;
    };
    adjacent_slots(ctx.state, me)
        .into_iter()
        .filter_map(|slot| occupant_at(ctx.state, slot))
        .filter(|card| !is_slumbering(card) && is_adjacent_card(ctx.state, me, card))
        .count() as i32
}

fn cry_for(all: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let amount = param(&*ctx, "prophet") * units_counted(ctx, all);
            vec![invoke(JlardsAmountArgs { amount, player: None })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: cry_for(false),
        radiant: cry_for(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    /// The Prophet its player has once this is played in the third lane beside Units in the first, second and fourth.
    fn prophet_after(radiant: bool) -> i32 {
        const ALLY: &str = "stand-in (1) 1/1";
        let mut s = scenario(json!({ "p1": {
            "hand": [{ "def": ID, "radiant": radiant }],
            "field": [
                { "def": ALLY, "lane": 1 },
                { "def": ALLY, "lane": 2 },
                { "def": ALLY, "lane": 4 },
            ],
        } }));
        s.jlards().play(ID, json!({ "zone": 3 }));
        jackioh_engine::jlards::prophet_of(s.state(), PlayerId::P1)
    }

    #[test]
    fn base_invokes_for_each_unit_beside_it() {
        assert_eq!(prophet_after(false), 2);
    }

    #[test]
    fn radiant_invokes_for_every_friendly_unit_itself_included() {
        assert_eq!(prophet_after(true), 4);
    }
}
