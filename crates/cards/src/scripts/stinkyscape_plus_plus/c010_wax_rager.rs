//! SPEC §8.15 S++ #10 Wax Rager (R64, R2197004, R2206000): Death summons another, chain-marked as Trigor.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-010";

/// The memory key a Wax Rager's Death sets on the one it summons, holding the turn.
const CHAIN_MARK: &str = "waxRagerChain";

fn chained(state: &GameState, this: &CardInstance) -> bool {
    this.memory.get(CHAIN_MARK).and_then(Value::as_i64) == Some(i64::from(state.turn))
}

fn wax_rager(radiant: bool) -> Script {
    Script {
        death: Some(hook(move |ctx| {
            let Some(this) = ctx.self_.clone() else {
                return vec![];
            };
            if chained(ctx.state, &this) {
                return vec![];
            }
            let turn = ctx.state.turn;
            vec![summon(json_as(json!({
                "defId": ID,
                "player": "self",
                "radiant": radiant,
                "memory": { CHAIN_MARK: turn },
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: wax_rager(false),
        radiant: wax_rager(true),
    }
}
