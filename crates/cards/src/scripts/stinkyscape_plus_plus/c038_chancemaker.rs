//! Chancemaker (S++ #38): when launched, roll a lucky d12; the Starship gains +X/+X.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-038";

const SIDES: i32 = 12;

const BASE_PER_FACE: i32 = 1;

const RADIANT_PER_FACE: i32 = 2;

fn chancemaker(per_face: i32) -> Script {
    Script {
        triggers: vec![when_launched("chancemaker", move |ctx, _event| {
            let lucky = ctx.live_self().map_or(0, |ship| lucky_on(&*ctx.state, ship))
                + luck_of(&*ctx.state, ctx.controller);
            let die = roll_die_highest(ctx, SIDES, lucky);
            let gain = die.kept_face() * per_face;
            vec![
                report_rolls(RollKind::Die, SIDES, vec![die]),
                buff(json_as(json!({
                    "target": { "of": "self" },
                    "attack": gain,
                    "health": gain,
                }))),
            ]
        })],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: chancemaker(BASE_PER_FACE),
        radiant: chancemaker(RADIANT_PER_FACE),
    }
}
