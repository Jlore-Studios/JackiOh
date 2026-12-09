//! FvH #100 Call to Chaos (SPEC §8.14 row 100, FV2 #100, R28, R87, R423, R436, R5262000): its ten-effect
//! table for `call_to_chaos.rs`, entries built as they resolve (`lazy_part`, R87, R113), numbers via `param`
//! (CLAUDE.md rule 9).
//!
//! Pools: every set's non-token cards, held sets too (`CATALOG_SETS`, as R3570000's); each summon its own
//! draw (R60), fewer with fewer zones (R129), no Cry (R1). `_before_5700`: before R5700060; `_before_6216`:
//! before R6216003.

use serde_json::{Value, json};

use crate::catalog::{HookFilter, def_id_by_index};
use crate::config::{BACKROW_ZONES, UNIT_ZONES};
use crate::effects::summon::{SummonPlacement, summon_fresh};
use crate::modifiers::add_modifier;
use crate::params::param;
use crate::prelude::json_as;
use crate::restrictions::spell_cannot_reach;
use crate::script::{Effect, EffectContext, EffectPart};
use crate::state::{CardInstance, ModifierExpiry, ModifierKind, find_instance, find_instance_mut};
use crate::subsystems::call_to_chaos::{ChaosEffectDef, ChaosGroup, cast_random_other_call_to_chaos};
use crate::subsystems::fuse::{grow_kept_giga, kept_giga_growth};
use crate::wire::{CATALOG_SETS, Keyword, KeywordKind, Row, SetName, Tag};
use crate::zones::{ZoneSlot, card_at};

/// §8.14's set (B2.2).
const SET: SetName = SetName::FelinorsVsHumans;
/// Entry 8: FvH #115 Vending Machine.
const VENDING_MACHINE_INDEX: &str = "115";
/// Entry 9: FvH #100.1 and #100.2 Golems.
const FELINOR_GOLEM_INDEX: &str = "100.1";
const HUMAN_GOLEM_INDEX: &str = "100.2";

/// `params`: entries 1, 2, 4's counts.
const FELINORS_KEY: &str = "felinors";
const HUMANS_KEY: &str = "humans";
const PLAGIARIZED_KEY: &str = "plagiarized";
const DURABILITY_KEY: &str = "durability";

/// `callToChaosFvh:<name>`, a part kind.
fn entry_kind(name: &str) -> &'static str {
    match name {
        "felinors" => "callToChaosFvh:felinors",
        "humans" => "callToChaosFvh:humans",
        "fragile" => "callToChaosFvh:fragile",
        "plagiarized" => "callToChaosFvh:plagiarized",
        "radiantFelinors" => "callToChaosFvh:radiantFelinors",
        "radiantHumans" => "callToChaosFvh:radiantHumans",
        "giga" => "callToChaosFvh:giga",
        "vendingMachine" => "callToChaosFvh:vendingMachine",
        "golems" => "callToChaosFvh:golems",
        "recast" => "callToChaosFvh:recast",
        _ => "callToChaosFvh",
    }
}

/// One entry, kept by name across a pause (R87, R113).
fn entry(
    name: &'static str,
    build: impl Fn(&mut EffectContext<'_>) -> Vec<Effect> + Send + Sync + 'static,
) -> Effect {
    crate::resolve::lazy_part(entry_kind(name), move |ctx, _memo| EffectPart {
        effects: build(ctx),
        memo: None,
    })
}

/// R5262000: non-token `tag` cards, held sets too (as S+ #142's).
fn tag_pool(tag: Tag) -> Value {
    json!({ "tags": [tag], "set": CATALOG_SETS })
}

/// R5262000: `tag_pool(tag)`'s Units.
fn tribe_units(tag: Tag) -> Value {
    json!({ "type": "Unit", "tags": [tag], "set": CATALOG_SETS })
}

/// R5262000, R5239002: entry 1: Felinor Units with a base Death or Reborn.
fn fvh_chaos_felinors_query() -> Value {
    let mut query = tribe_units(Tag::Felinor);
    query["anyOf"] = json!([
        { "hooks": [HookFilter::Death] },
        { "keywords": [KeywordKind::Reborn] },
    ]);
    query
}

/// R5262000, R5239002: entry 2: Human Units with a base Aura.
fn fvh_chaos_humans_query() -> Value {
    let mut query = tribe_units(Tag::Human);
    query["hooks"] = json!([HookFilter::Aura]);
    query
}

/// `count` summons, each its own draw (R60), per R64, no Cry (R1).
fn summon_many(query: &Value, count: i32) -> Vec<Effect> {
    (0..count.max(0))
        .map(|_| crate::effects::summon_random(json_as(json!({ "query": query.clone() }))))
        .collect()
}

/// 1. R5262000: `felinors` Felinors with a Death or Reborn.
fn build_felinors() -> Effect {
    entry("felinors", |ctx| {
        summon_many(&fvh_chaos_felinors_query(), param(&*ctx, FELINORS_KEY))
    })
}

/// 2. R5262000: `humans` Humans with an Aura.
fn build_humans() -> Effect {
    entry("humans", |ctx| {
        summon_many(&fvh_chaos_humans_query(), param(&*ctx, HUMANS_KEY))
    })
}

/// 3. R5262000, R5236010: enemy Unit cards on the field, in hand and deck gain Fragile, kept onto the field
///    (R440).
fn build_fragile() -> Effect {
    entry("fragile", |_ctx| {
        vec![crate::effects::grant_keyword_cards(json_as(json!({
            "scope": { "side": "enemy", "zones": ["field", "hand", "library"], "types": ["Unit"] },
            "keyword": Keyword::Fragile,
        })))]
    })
}

/// 4. R5262000, R5235002: `plagiarized` random Plagiarized casts (R452), permanents played free (R70),
///    choices random (R656).
fn build_plagiarized() -> Effect {
    entry("plagiarized", |ctx| {
        vec![crate::effects::cast::cast_random(json_as(json!({
            "query": tag_pool(Tag::Plagiarized),
            "count": param(&*ctx, PLAGIARIZED_KEY).max(0),
        })))]
    })
}

/// 5 and 6. R5262000, R1080: fills the caster's empty unit zones with Radiant `own` Units, then the enemy's
/// with base `theirs`.
fn fill_both_boards(own: Tag, theirs: Tag) -> Vec<Effect> {
    vec![
        crate::effects::fill_board_random(json_as(json!({
            "query": tag_pool(own),
            "radiant": true,
        }))),
        crate::effects::fill_board_random(json_as(json!({
            "query": tag_pool(theirs),
            "player": "enemy",
        }))),
    ]
}

/// 5. Radiant Felinors for you, Humans for them.
fn build_radiant_felinors() -> Effect {
    entry("radiantFelinors", |_ctx| {
        fill_both_boards(Tag::Felinor, Tag::Human)
    })
}

/// 6. Radiant Humans for you, Felinors for them.
fn build_radiant_humans() -> Effect {
    entry("radiantHumans", |_ctx| fill_both_boards(Tag::Human, Tag::Felinor))
}

/// R5359000, R5700061: each enemy top that holds GIGA grows in place, lane order, units first, Bouncing what
/// it covers, unless it or what it would cover is a Unit this Spell cannot reach.
fn grow_enemy_tops(ctx: &mut EffectContext<'_>) {
    let enemy = ctx.controller.opponent();
    let slots = [(Row::Units, UNIT_ZONES), (Row::Backrow, BACKROW_ZONES)]
        .into_iter()
        .flat_map(|(row, zones)| {
            (1..=zones).map(move |lane| ZoneSlot {
                player: enemy,
                row,
                lane,
            })
        });
    let source = ctx.self_.clone();
    for slot in slots {
        let Some(id) = card_at(ctx.sink.state, slot).map(|card| card.id.clone()) else {
            continue;
        };
        // R5700061: a top this Spell cannot reach, or whose growth would Bounce one, stays its size.
        let state = &*ctx.sink.state;
        let passed = |card: &CardInstance| spell_cannot_reach(state, source.as_ref(), card);
        let blocked = find_instance(state, &id).is_some_and(passed)
            || kept_giga_growth(state, &id).is_some_and(|(_, covers)| covers.iter().any(passed));
        if !blocked {
            grow_kept_giga(&mut ctx.sink, &id);
        }
    }
}

/// 7. R6216003: enemy Units on the field and in hand gain GIGA (no Field Spell, deck or graveyard, and nothing
///    lasting); then each field one grows (`grow_enemy_tops`), Bouncing what it covers.
fn build_giga() -> Effect {
    entry("giga", |_ctx| {
        vec![
            crate::effects::grant_keyword_cards(json_as(json!({
                "scope": { "side": "enemy", "zones": ["field", "hand"], "types": ["Unit"] },
                "keyword": Keyword::Giga,
            }))),
            Effect::new("callToChaosFvh:growGiga", grow_enemy_tops),
        ]
    })
}

/// 7. R5700060, before R6216003: the enemy's `GigaUnitsAndFieldSpells`, then each top grows
///    (`grow_enemy_tops`).
fn build_giga_before_6216() -> Effect {
    entry("giga", |_ctx| {
        vec![Effect::new("callToChaosFvh:lastingGiga", |ctx| {
            let enemy = ctx.controller.opponent();
            let kind = ModifierKind::GigaUnitsAndFieldSpells;
            if !ctx.sink.state.players[enemy]
                .mods
                .iter()
                .any(|held| held.kind == kind)
            {
                add_modifier(&mut ctx.sink, enemy, ModifierExpiry::Never, kind);
            }
            grow_enemy_tops(ctx);
        })]
    })
}

/// R5262000, R3546002: enemy Unit and Field Spell cards off the field become GIGA.
fn build_giga_before_5700() -> Effect {
    entry("giga", |_ctx| {
        vec![crate::effects::grant_keyword_cards(json_as(json!({
            "scope": {
                "side": "enemy",
                "zones": ["hand", "library", "graveyard"],
                "types": ["Unit", "Field Spell"],
            },
            "keyword": Keyword::Giga,
        })))]
    })
}

/// 8. R5262000: a Radiant FvH #115 into the caster's backrow (R64), if room; R5700060: `durability` left.
fn build_vending_machine() -> Effect {
    entry("vendingMachine", |_ctx| {
        vec![Effect::new("callToChaosFvh:vendingMachine", |ctx| {
            let Some(def_id) = def_id_by_index(SET, VENDING_MACHINE_INDEX) else {
                return;
            };
            let durability = param(&*ctx, DURABILITY_KEY);
            let at = SummonPlacement {
                radiant: Some(true),
                ..SummonPlacement::default()
            };
            let player = ctx.controller;
            let Some(made) = summon_fresh(ctx, &def_id, player, &at) else {
                return;
            };
            let left = crate::subsystems::activate::durability_left(ctx.sink.state, &made).unwrap_or(0);
            if left > durability
                && let Some(live) = find_instance_mut(ctx.sink.state, &made.id)
            {
                live.durability_spent = Some(left - durability);
            }
        })]
    })
}

fn build_vending_machine_before_5700() -> Effect {
    entry("vendingMachine", |_ctx| {
        match def_id_by_index(SET, VENDING_MACHINE_INDEX) {
            None => vec![],
            Some(def_id) => vec![crate::effects::summon::summon(json_as(json!({
                "defId": def_id,
                "radiant": true,
            })))],
        }
    })
}

/// 9. Both Golems, base faces, per R64.
fn build_golems() -> Effect {
    entry("golems", |_ctx| {
        [FELINOR_GOLEM_INDEX, HUMAN_GOLEM_INDEX]
            .into_iter()
            .filter_map(|index| def_id_by_index(SET, index))
            .map(|def_id| crate::effects::summon::summon(json_as(json!({ "defId": def_id }))))
            .collect()
    })
}

/// 10. R5262000, R3570005: Core's recursion (R28, R87), minus this card.
fn build_recast() -> Effect {
    cast_random_other_call_to_chaos()
}

/// §8.14 row 100's entries in printed order, each `label` the printed clause `chaosRolled` names (R436),
/// untouched by tuning (as R3570000's).
pub const CHAOS_FVH_EFFECTS: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "felinors",
        group: ChaosGroup::Unique,
        label: "Summon 5 random Felinors with Death or Reborn",
        build: build_felinors,
    },
    ChaosEffectDef {
        name: "humans",
        group: ChaosGroup::Unique,
        label: "Summon 5 random Humans with an Aura",
        build: build_humans,
    },
    ChaosEffectDef {
        name: "fragile",
        group: ChaosGroup::Unique,
        label: "Give enemy Units on the field, in their hand and in their deck Fragile",
        build: build_fragile,
    },
    ChaosEffectDef {
        name: "plagiarized",
        group: ChaosGroup::Unique,
        label: "Cast 5 random Plagiarized cards",
        build: build_plagiarized,
    },
    ChaosEffectDef {
        name: "radiantFelinors",
        group: ChaosGroup::Unique,
        label: "Fill your board with random Radiant Felinors and your opponent's with random Humans",
        build: build_radiant_felinors,
    },
    ChaosEffectDef {
        name: "radiantHumans",
        group: ChaosGroup::Unique,
        label: "Fill your board with random Radiant Humans and your opponent's with random Felinors",
        build: build_radiant_humans,
    },
    ChaosEffectDef {
        name: "giga",
        group: ChaosGroup::Unique,
        label: "Make enemy Units on the field and in their hand GIGA",
        build: build_giga,
    },
    ChaosEffectDef {
        name: "vendingMachine",
        group: ChaosGroup::More,
        label: "Summon a Radiant Chaos Vending Machine with Durability 2",
        build: build_vending_machine,
    },
    ChaosEffectDef {
        name: "golems",
        group: ChaosGroup::Golem,
        label: "Summon a Felinor Golem and a Human Golem",
        build: build_golems,
    },
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: build_recast,
    },
];

/// R767000: the table before R6216003, entry 7 lasting.
pub const CHAOS_FVH_EFFECTS_BEFORE_6216: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "felinors",
        group: ChaosGroup::Unique,
        label: "Summon 5 random Felinors with Death or Reborn",
        build: build_felinors,
    },
    ChaosEffectDef {
        name: "humans",
        group: ChaosGroup::Unique,
        label: "Summon 5 random Humans with an Aura",
        build: build_humans,
    },
    ChaosEffectDef {
        name: "fragile",
        group: ChaosGroup::Unique,
        label: "Give enemy Units on the field, in their hand and in their deck Fragile",
        build: build_fragile,
    },
    ChaosEffectDef {
        name: "plagiarized",
        group: ChaosGroup::Unique,
        label: "Cast 5 random Plagiarized cards",
        build: build_plagiarized,
    },
    ChaosEffectDef {
        name: "radiantFelinors",
        group: ChaosGroup::Unique,
        label: "Fill your board with random Radiant Felinors and your opponent's with random Humans",
        build: build_radiant_felinors,
    },
    ChaosEffectDef {
        name: "radiantHumans",
        group: ChaosGroup::Unique,
        label: "Fill your board with random Radiant Humans and your opponent's with random Felinors",
        build: build_radiant_humans,
    },
    ChaosEffectDef {
        name: "giga",
        group: ChaosGroup::Unique,
        label: "For the rest of the game, enemy Units and Field Spells on the field, in their hand, deck and graveyard are GIGA",
        build: build_giga_before_6216,
    },
    ChaosEffectDef {
        name: "vendingMachine",
        group: ChaosGroup::More,
        label: "Summon a Radiant Chaos Vending Machine with Durability 2",
        build: build_vending_machine,
    },
    ChaosEffectDef {
        name: "golems",
        group: ChaosGroup::Golem,
        label: "Summon a Felinor Golem and a Human Golem",
        build: build_golems,
    },
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: build_recast,
    },
];

pub const CHAOS_FVH_EFFECTS_BEFORE_5700: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "felinors",
        group: ChaosGroup::Unique,
        label: "Summon 5 random Felinors with Death or Reborn",
        build: build_felinors,
    },
    ChaosEffectDef {
        name: "humans",
        group: ChaosGroup::Unique,
        label: "Summon 5 random Humans with an Aura",
        build: build_humans,
    },
    ChaosEffectDef {
        name: "fragile",
        group: ChaosGroup::Unique,
        label: "Give enemy Units on the field, in their hand and in their deck Fragile",
        build: build_fragile,
    },
    ChaosEffectDef {
        name: "plagiarized",
        group: ChaosGroup::Unique,
        label: "Cast 5 random Plagiarized cards",
        build: build_plagiarized,
    },
    ChaosEffectDef {
        name: "radiantFelinors",
        group: ChaosGroup::Unique,
        label: "Fill your board with random Radiant Felinors and your opponent's with random Humans",
        build: build_radiant_felinors,
    },
    ChaosEffectDef {
        name: "radiantHumans",
        group: ChaosGroup::Unique,
        label: "Fill your board with random Radiant Humans and your opponent's with random Felinors",
        build: build_radiant_humans,
    },
    ChaosEffectDef {
        name: "giga",
        group: ChaosGroup::Unique,
        label: "Make enemy Units and Field Spells in their hand, deck and graveyard GIGA",
        build: build_giga_before_5700,
    },
    ChaosEffectDef {
        name: "vendingMachine",
        group: ChaosGroup::More,
        label: "Summon a Radiant Call to Chaos Vending Machine",
        build: build_vending_machine_before_5700,
    },
    ChaosEffectDef {
        name: "golems",
        group: ChaosGroup::Golem,
        label: "Summon a Felinor Golem and a Human Golem",
        build: build_golems,
    },
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: build_recast,
    },
];
