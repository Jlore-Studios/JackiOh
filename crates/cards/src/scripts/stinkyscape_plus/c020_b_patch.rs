//! SPEC §8.12 S+ #20 B-Patch (R1420, R3535000, R635, R4453000, R987).
//! Cast on draw (§6.2): one coin flipped in the Cry, so every card is Buffed or every one Nerfed
//! (R3557000). Heads is the Buff, so Lucky 1 gives the second flip keeping heads (R1440). Unchangeable
//! cards are skipped by the verb; hand and deck changes are silent to the other seat (R440).

use jackioh_engine::effects::{degrade, upgrade};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-020";

/// Its Lucky X, printed plus given (R1438), plus its controller's Luck (R987).
fn lucky_of(ctx: &EffectContext<'_>) -> i32 {
    ctx.self_.as_ref().map_or(0, |own| lucky_on(ctx.sink.state, own)) + luck_of(ctx.sink.state, ctx.controller)
}

fn patch() -> Script {
    Script {
        static_flags: Some(StaticFlags {
            cast_on_draw: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(|ctx| {
            let lucky = lucky_of(ctx);
            let scope = json!({ "side": "any", "zones": ["field", "hand"] });
            let buffs = flip_coin(ctx, lucky).heads();
            let patch = json!({ "scope": scope, "times": 1 });
            vec![
                report_chance(ChanceRoll::coin(buffs, lucky, "Buff every card", "Nerf every card")),
                if buffs { upgrade(json_as(patch)) } else { degrade(json_as(patch)) },
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = patch();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const BODY: &str = "core-019";
    /// A (5) Spell with no numbers: no Nerf fits it (R10343000).
    const UNREACHABLE: &str = "stand-in (5) Spell";

    fn board(seed: &str, radiant: bool) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [FILLER],
                "library": [card_spec(ID, radiant), FILLER, FILLER],
                "field": [BODY],
            },
            "p2": { "hand": [FILLER, UNREACHABLE], "library": filler(4), "field": [BODY, BODY] },
        }))
    }

    fn count(events: &[GameEvent], kind: &str) -> usize {
        events.iter().filter(|event| event.event_type().as_str() == kind).count()
    }

    fn flipped(seed: &str, radiant: bool) -> (usize, usize) {
        let mut s = board(seed, radiant);
        s.start_turn();
        (count(s.events(), "upgraded"), count(s.events(), "degraded"))
    }

    #[test]
    fn r3557000_one_roll_buffs_everything_or_nerfs_everything_never_a_mix() {
        crate::register_all();
        let buffed = seed_where("r3557000-buff", |seed| flipped(seed, false).0 > 0);
        let nerfed = seed_where("r3557000-nerf", |seed| flipped(seed, false).1 > 0);
        for (seed, buff) in [(&buffed, true), (&nerfed, false)] {
            let (up, down) = flipped(seed, false);
            let (wanted, other) = if buff { (up, down) } else { (down, up) };
            assert_eq!(other, 0, "{seed}: no card got the other change");
            // p1's two units' worth: field Menace and drawn-over hand cards, p2's field and hand.
            assert!(wanted >= 5, "{seed}: every field card and every hand card changed ({wanted})");
        }
    }

    /// Every card plain, so each card in the scope takes the change: two sides' hands and fields
    /// against their libraries and graveyards.
    fn scope_board(seed: &str, radiant: bool) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [VANILLA, VANILLA],
                "field": [VANILLA, VANILLA],
                "graveyard": [VANILLA],
                "library": [card_spec(ID, radiant), VANILLA, VANILLA],
            },
            "p2": {
                "hand": [VANILLA, VANILLA],
                "field": [VANILLA],
                "graveyard": [VANILLA],
                "library": [VANILLA, VANILLA, VANILLA],
            },
        }))
    }

    #[test]
    fn r3557000_it_changes_every_field_and_hand_card_of_both_sides_and_no_library_or_graveyard_card() {
        crate::register_all();
        for radiant in [false, true] {
            for buff in [true, false] {
                let seed = seed_where(&format!("r3557000-scope-{radiant}-{buff}"), |seed| {
                    let mut s = scope_board(seed, radiant);
                    s.start_turn();
                    (count(s.events(), "upgraded") > 0) == buff
                });
                let mut s = scope_board(&seed, radiant);
                let mut inside = Vec::new();
                let mut outside = Vec::new();
                for player in [P1, P2] {
                    inside.extend(s.hand(player).into_iter().map(|card| card.id));
                    for lane in 1..=5 {
                        inside.extend(s.unit(player, lane).map(|card| card.id));
                        inside.extend(s.backrow(player, lane).map(|card| card.id));
                    }
                    for zone in ["library", "graveyard"] {
                        outside.extend(
                            s.pile(player, zone).into_iter().filter(|card| card.def_id != ID).map(|card| card.id),
                        );
                    }
                }
                s.start_turn();
                let up = collect_events!(s.events(), GameEvent::Upgraded { instance_id, .. } => instance_id.clone());
                let down = collect_events!(s.events(), GameEvent::Degraded { instance_id, .. } => instance_id.clone());
                let (mut changed, other) = if buff { (up, down) } else { (down, up) };
                let case = format!("{seed}: radiant {radiant}, buff {buff}");
                assert!(other.is_empty(), "{case}: no card got the other change ({other:?})");
                assert!(outside.iter().all(|id| !changed.contains(id)), "{case}: no library or graveyard card");
                changed.sort();
                inside.sort();
                assert_eq!(changed, inside, "{case}: every field and hand card of both sides, once each");
            }
        }
    }

    #[test]
    fn r3557000_a_card_that_cannot_be_nerfed_is_skipped() {
        crate::register_all();
        let seed = seed_where("r3557000-skip", |seed| flipped(seed, false).1 > 0);
        let mut s = board(&seed, false);
        s.start_turn();
        let spell = s.card(UNREACHABLE).id.clone();
        // R440: a card no change reaches draws the bare cue `none`.
        let touched = s
            .events()
            .iter()
            .filter(|event| matches!(event.event_type().as_str(), "upgraded" | "degraded"))
            .map(crate::js)
            .any(|event| event["instanceId"] == spell && event["change"]["kind"] != "none");
        assert!(!touched, "a (5) Spell with no numbers takes no Nerf");
    }

    #[test]
    fn the_radiant_face_does_the_same_and_its_lucky_one_flips_to_keep_heads() {
        crate::register_all();
        let buffed = seed_where("r3557000-radiant", |seed| flipped(seed, true).0 > 0);
        let (up, down) = flipped(&buffed, true);
        assert!(up > 0 && down == 0);
        let seeds: Vec<String> = (0..40).map(|n| format!("r3557000-lucky-{n}")).collect();
        let base = seeds.iter().filter(|seed| flipped(seed, false).0 > 0).count();
        let lucky = seeds.iter().filter(|seed| flipped(seed, true).0 > 0).count();
        assert!(lucky > base, "Lucky 1 buffs more often: {lucky} against {base}");
    }

    /// R987, R1440: Luck flips more coins, heads kept. No card gives Luck since R3140000, so Feng
    /// Shui's kept v0.5.11r script lends it: Luck never turns a Buff into a Nerf, and turns some Nerf into a Buff.
    #[test]
    fn r987_its_controllers_luck_flips_one_more_coin_and_keeps_heads() {
        const FENG_SHUI: &str = "meditative-040";
        crate::register_all();
        let buffs = |seed: &str| {
            let mut s = scenario(json!({
                "seed": seed,
                "p1": {
                    "hand": [FILLER],
                    "library": [ID, FILLER, FILLER],
                    "field": [BODY],
                    "backrow": [FENG_SHUI],
                },
                "p2": { "hand": [FILLER, UNREACHABLE], "library": filler(4), "field": [BODY, BODY] },
            }));
            s.start_turn();
            count(s.events(), "upgraded") > 0
        };
        let mut turned = false;
        for n in 0..20 {
            let seed = format!("r987-b-patch-{n}");
            let plain = buffs(&seed);
            let lucky = crate::under_kept(
                FENG_SHUI,
                crate::scripts::meditative::c040_feng_shui::script_v0_5_11o(),
                || buffs(&seed),
            );
            assert!(lucky || !plain, "{seed}: Luck kept the Buff");
            turned |= lucky && !plain;
        }
        assert!(turned, "Luck 1 turned a Nerf into a Buff on some seed");
    }

    #[test]
    fn it_is_cast_free_and_goes_to_the_graveyard_when_drawn() {
        crate::register_all();
        let mut s = board("r3557000-cast", false);
        s.start_turn();
        s.expect_in_zone(ID, "graveyard");
    }
}
