//! Coda Aeterna (S++ #39): Cry exiles your backrow; Death wins on an empty hand, deck and field.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-039";

const USES: i32 = 1;

fn field_is_empty(state: &GameState, player: PlayerId) -> bool {
    [Row::Units, Row::Backrow]
        .into_iter()
        .flat_map(|row| slots_of(player, row))
        .all(|slot| zone_contents(state, slot).is_empty())
}

fn emptied(state: &GameState, player: PlayerId) -> bool {
    zone_count(state, player, OffFieldZone::Hand) == 0
        && zone_count(state, player, OffFieldZone::Library) == 0
        && field_is_empty(state, player)
}

fn tribute_this() -> ActivationDecl {
    ActivationDecl {
        id: "tribute".to_string(),
        label: "Tribute this".to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(|_ctx| vec![sacrifice(json_as(json!({ "target": { "of": "self" } })))]),
    }
}

fn coda(radiant: bool) -> Script {
    Script {
        cry: Some(hook(|_ctx| vec![exile_all(json_as(json!({ "side": "self", "rows": ["backrow"] })))])),
        death: Some(hook(|ctx| {
            if !emptied(&*ctx.state, ctx.controller) {
                return vec![];
            }
            vec![win_game(json_as(json!({})))]
        })),
        activations: if radiant { vec![tribute_this()] } else { Vec::new() },
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: coda(false),
        radiant: coda(true),
    }
}
