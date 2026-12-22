//! The Traces' one script: VG #155 to #159 (SPEC §8.16; R8784000).
//! Engine C's Trace (E13): never played as itself (`unplayable`), and at its holder's turn end a random
//! card of its printed rarity, which keeps the Trace until it is played; the Radiant face's is Radiant.
//! No mod tests: proven by c155_common_trace.rs, c156_rare_trace.rs, c157_epic_trace.rs,
//! c158_legendary_trace.rs and c159_mythic_trace.rs.

use jackioh_engine::prelude::*;

fn trace() -> Script {
    Script {
        static_flags: Some(StaticFlags {
            unplayable: Some(true),
            ..StaticFlags::default()
        }),
        hand_triggers: vec![trace_trigger()],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: trace(),
        radiant: trace(),
    }
}
