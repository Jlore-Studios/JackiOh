//! C+ #73 Call to Chaos (SPEC §8.7 row 73, R28, R87, R380, R382, R387, R423, R436): its ten effects for Core
//! #95's `call_to_chaos.rs` (the Radiant's three in list order, R423), each built as it resolves
//! (`lazy_part`), since a recursion's chain changes what later entries read (R87) and a pause parks the rest
//! (R113).

use std::sync::Arc;

use serde_json::{Value, json};

use crate::config::{
    CHAOS_PLUS_BOOKS, CHAOS_PLUS_CLASSIC_CARDS, CHAOS_PLUS_COST, CHAOS_PLUS_DEGRADES, CHAOS_PLUS_FRUITS,
    CHAOS_PLUS_UPGRADES,
};
use crate::prelude::json_as;
use crate::query::room_in;
use crate::script::{Effect, EffectContext, EffectPart};
use crate::state::CardInstance;
use crate::subsystems::call_to_chaos::{CHAOS_TAG, ChaosEffectDef, ChaosGroup, cast_random_call_to_chaos};
use crate::wire::{CardDef, SetName};
use crate::zones::OffFieldZone;

/// §7: by its index (B2.2).
const GOLEM_SET: SetName = SetName::ClassicPlus;
const GOLEM_INDEX: &str = "73.1";

/// An effect's kind is a static name.
fn entry_kind(name: &str) -> &'static str {
    match name {
        "fruits" => "callToChaosPlus:fruits",
        "books" => "callToChaosPlus:books",
        "destroy" => "callToChaosPlus:destroy",
        "classic" => "callToChaosPlus:classic",
        "upgrade" => "callToChaosPlus:upgrade",
        "fuse" => "callToChaosPlus:fuse",
        "degrade" => "callToChaosPlus:degrade",
        "golem" => "callToChaosPlus:golem",
        "replace" => "callToChaosPlus:replace",
        _ => "callToChaosPlus",
    }
}

/// Kept by name across a pause like Core's (R87).
fn entry(
    name: &'static str,
    build: impl Fn(&mut EffectContext<'_>) -> Vec<Effect> + Send + Sync + 'static,
) -> Effect {
    crate::resolve::lazy_part(entry_kind(name), move |ctx, _memo| EffectPart {
        effects: build(ctx),
        memo: None,
    })
}

/// Entries 1, 2 and 4: independent picks (R60) at (0); a full hand burns (§2.4).
fn add_free(name: &'static str, pool: Value, count: i32) -> Effect {
    entry(name, move |_ctx| {
        vec![crate::effects::add_to_hand::add_random_from_catalog(json_as(
            json!({
                "query": pool,
                "count": count,
                "costOverride": CHAOS_PLUS_COST,
            }),
        ))]
    })
}

/// Entry 9: each deck card Replaced in place (§6.3, R35) by its own pick (R60) of either edition (R387, R28),
/// unseen (R311), at (0) until a graveyard or exile pile (R78, R766); an empty deck draws nothing (R129).
pub fn replace_deck_with_call_to_chaos() -> Effect {
    entry("replace", |ctx| {
        let deck: Vec<CardInstance> = ctx.sink.state.players[ctx.controller].library.clone();
        // R6369000: every set's, each pick preferring the format.
        let pool: Arc<Vec<&'static CardDef>> = Arc::new(crate::catalog::query_whole(&json_as(
            json!({ "tags": [CHAOS_TAG.as_str()] }),
        )));
        deck.into_iter()
            .map(|old| {
                let pool = pool.clone();
                Effect::new("callToChaosPlus:replaceOne", move |inner| {
                    let controller = inner.controller;
                    let Some(at) = inner.sink.state.players[controller]
                        .library
                        .iter()
                        .position(|card| card.id == old.id)
                    else {
                        return;
                    };
                    // R673: into a deck. R3563000: through the run's tally.
                    let picked = crate::catalog::pick_generated_unique(
                        inner.sink.rng,
                        &pool,
                        Some(&*inner.sink.state),
                        &mut inner.draw_tally,
                    );
                    let Some(def) = picked else {
                        return;
                    };
                    let replace = crate::effects::transform::transform(json_as(
                        json!({ "instanceId": old.id, "defId": def.id }),
                    ));
                    (replace.apply)(inner);
                    if let Some(replacement) = inner.sink.state.players[controller].library.get_mut(at)
                        && replacement.id != old.id
                    {
                        replacement.cost_override = Some(CHAOS_PLUS_COST);
                    }
                })
            })
            .collect()
    })
}

/// 1. The Fruit pool holds the Grapes (R382).
fn build_fruits() -> Effect {
    add_free("fruits", json!({ "tags": ["Fruit"] }), CHAOS_PLUS_FRUITS)
}

/// 2. Books of every set (R380) to a full hand (S #88's fill, R5700052).
fn build_books() -> Effect {
    entry("books", |ctx| {
        let room = room_in(ctx.state, ctx.controller, OffFieldZone::Hand);
        vec![crate::effects::add_to_hand::add_random_from_catalog(json_as(
            json!({
                "query": { "tags": ["Book"] },
                "count": room,
                "costOverride": CHAOS_PLUS_COST,
            }),
        ))]
    })
}

fn build_books_before_5700() -> Effect {
    add_free("books", json!({ "tags": ["Book"] }), CHAOS_PLUS_BOOKS)
}

/// 3. Enemy permanents, pile tops and face-down ones, marked together (R59); Indestructible ones stay (R46).
fn build_destroy() -> Effect {
    entry("destroy", |_ctx| {
        vec![crate::effects::destroy::destroy_all(json_as(
            json!({ "side": "enemy", "rows": ["units", "backrow"] }),
        ))]
    })
}

/// 3. Since Stinkyscape++ Balance Changes VI (issue #8341), enemy Units only, marked together (R59);
///    Indestructible ones stay (R46), and the backrow is untouched.
fn build_destroy_units() -> Effect {
    entry("destroy", |_ctx| {
        vec![crate::effects::destroy::destroy_all(json_as(
            json!({ "side": "enemy", "rows": ["units"] }),
        ))]
    })
}

/// 4. The Classic set only (R380).
fn build_classic() -> Effect {
    add_free("classic", json!({ "set": "Classic" }), CHAOS_PLUS_CLASSIC_CARDS)
}

/// 5. Your hand and deck (R386), the deck's unseen by its owner until it leaves (R311).
fn build_upgrade() -> Effect {
    entry("upgrade", |_ctx| {
        vec![crate::effects::tune::upgrade(json_as(json!({
            "scope": { "side": "self", "zones": ["hand", "library"] },
            "times": CHAOS_PLUS_UPGRADES,
        })))]
    })
}

/// 6. E23: a card of every other set (R387) fused into each deck card, which keeps instance, type and cost
///    (R470); Immutable ones skipped (R23).
fn build_fuse() -> Effect {
    entry("fuse", |_ctx| {
        vec![crate::effects::fuse::fuse_random_into(json_as(
            json!({ "into": { "pile": "library" } }),
        ))]
    })
}

/// 7. Hidden in their hand (R177, R242).
fn build_degrade() -> Effect {
    entry("degrade", |_ctx| {
        vec![crate::effects::tune::degrade(json_as(json!({
            "scope": { "side": "enemy", "zones": ["field", "hand"] },
            "times": CHAOS_PLUS_DEGRADES,
        })))]
    })
}

/// 8. Per R64.
fn build_golem() -> Effect {
    entry("golem", |_ctx| {
        let def_id = crate::catalog::def_id_by_index(GOLEM_SET, GOLEM_INDEX);
        match def_id {
            None => vec![],
            Some(def_id) => vec![crate::effects::summon::summon(json_as(
                json!({ "defId": def_id }),
            ))],
        }
    })
}

/// §8.7 row 73's entries in print order; `chaosRolled` names each `label` to both players (R432, R373, R436).
pub const CHAOS_PLUS_EFFECTS: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "fruits",
        group: ChaosGroup::Unique,
        label: "Add 5 random Fruits to your hand, which cost (0)",
        build: build_fruits,
    },
    ChaosEffectDef {
        name: "books",
        group: ChaosGroup::Unique,
        label: "Fill your hand with random Books, which cost (0)",
        build: build_books,
    },
    ChaosEffectDef {
        name: "destroy",
        group: ChaosGroup::Unique,
        label: "Destroy all enemy Units",
        build: build_destroy_units,
    },
    ChaosEffectDef {
        name: "classic",
        group: ChaosGroup::Unique,
        label: "Add 3 random Classic cards to your hand, which cost (0)",
        build: build_classic,
    },
    ChaosEffectDef {
        name: "upgrade",
        group: ChaosGroup::Unique,
        label: "Buff every card in your hand and deck twice",
        build: build_upgrade,
    },
    ChaosEffectDef {
        name: "fuse",
        group: ChaosGroup::Unique,
        label: "Fuse a random card into each card in your deck, each keeping its cost",
        build: build_fuse,
    },
    ChaosEffectDef {
        name: "degrade",
        group: ChaosGroup::Unique,
        label: "Nerf every card on your opponent's field and in their hand three times",
        build: build_degrade,
    },
    ChaosEffectDef {
        name: "golem",
        group: ChaosGroup::Golem,
        label: "Summon a Classic Golem",
        build: build_golem,
    },
    ChaosEffectDef {
        name: "replace",
        group: ChaosGroup::More,
        label: "Replace your deck with random Call to Chaos cards, which cost (0)",
        build: replace_deck_with_call_to_chaos,
    },
    // 10. Core's recursion over either edition's casts (R28, R87).
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: cast_random_call_to_chaos,
    },
];

/// R767000: the entries before Stinkyscape++ Balance Changes VI, entry 3 destroying every enemy permanent,
/// for `script_before_balance_vi`'s replays.
pub const CHAOS_PLUS_EFFECTS_BEFORE_BALANCE_VI: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "fruits",
        group: ChaosGroup::Unique,
        label: "Add 5 random Fruits to your hand, which cost (0)",
        build: build_fruits,
    },
    ChaosEffectDef {
        name: "books",
        group: ChaosGroup::Unique,
        label: "Fill your hand with random Books, which cost (0)",
        build: build_books,
    },
    ChaosEffectDef {
        name: "destroy",
        group: ChaosGroup::Unique,
        label: "Destroy all enemy permanents",
        build: build_destroy,
    },
    ChaosEffectDef {
        name: "classic",
        group: ChaosGroup::Unique,
        label: "Add 3 random Classic cards to your hand, which cost (0)",
        build: build_classic,
    },
    ChaosEffectDef {
        name: "upgrade",
        group: ChaosGroup::Unique,
        label: "Buff every card in your hand and deck twice",
        build: build_upgrade,
    },
    ChaosEffectDef {
        name: "fuse",
        group: ChaosGroup::Unique,
        label: "Fuse a random card into each card in your deck, each keeping its cost",
        build: build_fuse,
    },
    ChaosEffectDef {
        name: "degrade",
        group: ChaosGroup::Unique,
        label: "Nerf every card on your opponent's field and in their hand three times",
        build: build_degrade,
    },
    ChaosEffectDef {
        name: "golem",
        group: ChaosGroup::Golem,
        label: "Summon a Classic Golem",
        build: build_golem,
    },
    ChaosEffectDef {
        name: "replace",
        group: ChaosGroup::More,
        label: "Replace your deck with random Call to Chaos cards, which cost (0)",
        build: replace_deck_with_call_to_chaos,
    },
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: cast_random_call_to_chaos,
    },
];

/// R767000, R5700052: the entries before issue #5700, for `script_before_5700`'s replays.
pub const CHAOS_PLUS_EFFECTS_BEFORE_5700: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "fruits",
        group: ChaosGroup::Unique,
        label: "Add 5 random Fruits to your hand, which cost (0)",
        build: build_fruits,
    },
    ChaosEffectDef {
        name: "books",
        group: ChaosGroup::Unique,
        label: "Add 3 random Books to your hand, which cost (0)",
        build: build_books_before_5700,
    },
    ChaosEffectDef {
        name: "destroy",
        group: ChaosGroup::Unique,
        label: "Destroy all enemy permanents",
        build: build_destroy,
    },
    ChaosEffectDef {
        name: "classic",
        group: ChaosGroup::Unique,
        label: "Add 3 random Classic cards to your hand, which cost (0)",
        build: build_classic,
    },
    ChaosEffectDef {
        name: "upgrade",
        group: ChaosGroup::Unique,
        label: "Buff every card in your hand and deck twice",
        build: build_upgrade,
    },
    ChaosEffectDef {
        name: "fuse",
        group: ChaosGroup::Unique,
        label: "Fuse a random card into each card in your deck, each keeping its cost",
        build: build_fuse,
    },
    ChaosEffectDef {
        name: "degrade",
        group: ChaosGroup::Unique,
        label: "Nerf every card on your opponent's field and in their hand three times",
        build: build_degrade,
    },
    ChaosEffectDef {
        name: "golem",
        group: ChaosGroup::Golem,
        label: "Summon a Classic Golem",
        build: build_golem,
    },
    ChaosEffectDef {
        name: "replace",
        group: ChaosGroup::More,
        label: "Replace your deck with random Call to Chaos cards, which cost (0)",
        build: replace_deck_with_call_to_chaos,
    },
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: cast_random_call_to_chaos,
    },
];
