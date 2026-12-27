//! SPEC §8.13 IA #119 Snapshot Lich (R4577000).
//! S+ #84 Bogos Binted's snapshot: the Cry keeps `snapshot_side` on its memory. At start of turn
//! nothing unless `side_shrank` counts fewer permanents (the Lich's others, counted as R3550007
//! counts them, R4589006) than the note holds; then `reset_side_keeping_self` rebuilds the side with
//! the Lich standing and its note kept, so it may reset again.
//! R9023000: the permanents its snapshot holds show on the field, to its controller alone (§10.8).

use jackioh_engine::effects::{draw, snapshot_side};
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-119";

const DRAW: i32 = 1;

fn lich(radiant: bool) -> Script {
    Script {
        cry: Some(hook(|_ctx| vec![snapshot_side()])),
        start_of_turn: Some(hook(move |ctx| {
            let view: &EffectContext = ctx;
            let Some(live) = view.live_self().cloned() else {
                return vec![];
            };
            if !side_shrank(view.state, &live) {
                return vec![];
            }
            let mut effects = vec![reset_side_keeping_self()];
            if radiant {
                effects.push(draw(json_as(json!({ "count": param_or(&*ctx, "draw", DRAW) }))));
            }
            effects
        })),
        preview: Some(preview()),
        preview_private: true,
        ..Script::default()
    }
}

fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        vec![number_preview("the snapshot", noted_count(ctx.self_).map(count_of))]
    })
}

pub fn script() -> CardScripts {
    CardScripts {
        base: lich(false),
        radiant: lich(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::effects::SIDE_SNAPSHOT_KEY;
    use crate::testing::*;

    const FODDER: &str = "stand-in (1) 2/2";
    const FILLER: &str = "stand-in (0) Spell";

    /// p1 plays the Lich beside its Fodder, kills the Fodder, and passes two turns: its next
    /// start of turn resets the side.
    fn shrunk(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [card_spec(ID, radiant), FODDER, HIT_JOB],
                "field": [],
                "library": crate::filler(4),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        // The Fodder first, so the Lich's Cry snapshots it.
        s.play(FODDER, json!({ "zone": 2 }));
        s.play(ID, json!({ "zone": 1 }));
        let lich = s.unit_at(P1, 1).id.clone();
        let fodder = s.unit_at(P1, 2);
        s.play(HIT_JOB, pick::targets(pick::instance(&fodder)));
        s.end_turn();
        s.end_turn();
        // The assertions read the Lich by its id: it never left its zone.
        assert_eq!(s.unit_at(P1, 1).id, lich, "the Lich keeps its zone");
        s
    }

    mod base {
        use super::*;

        #[test]
        fn r4589006_resets_when_fewer() {
            let s = shrunk(false);
            assert_eq!(s.unit_at(P1, 2).def_id, FODDER, "its snapshot is back");
            assert!(
                s.card(s.unit_at(P1, 1).id.as_str()).memory.contains_key(SIDE_SNAPSHOT_KEY),
                "its note is kept, so it may reset again later"
            );
            assert_eq!(s.hand(P1).len(), 1, "one turn draw, no reset draw");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4589006_radiant_resets_and_draws() {
            let s = shrunk(true);
            assert_eq!(s.unit_at(P1, 2).def_id, FODDER, "its snapshot is back");
            assert_eq!(s.hand(P1).len(), 2, "one turn draw and the reset's draw");
        }
    }

    #[test]
    fn r9023000_on_the_field_it_counts_the_permanents_its_snapshot_holds() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(ID, radiant), HIT_JOB, FILLER], "field": [{ "def": VANILLA, "lane": 2 }], "mana": 10 },
                "p2": idle(),
            }));
            assert_eq!(braced_in_hand(&s, P1, ID), "", "it holds none before its Cry");
            s.play(ID, json!({ "zone": 1 }));
            let vanilla = s.unit_at(P1, 2);
            s.play(HIT_JOB, pick::targets(pick::instance(&vanilla)));
            assert_eq!(braced(&s, P1, ID), "the snapshot {1}", "itself aside, a death since kept");
            assert_eq!(braced(&s, P2, ID), "", "its owner's alone");
            let unsnapped = scenario(json!({ "p1": { "field": [card_spec(ID, radiant)] }, "p2": idle() }));
            assert_eq!(braced(&unsnapped, P1, ID), "the snapshot {—}", "its Cry never ran");
        }
    }
}
