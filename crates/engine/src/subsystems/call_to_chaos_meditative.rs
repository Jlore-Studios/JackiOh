//! Meditative #95 Call to Chaos (SPEC §8.8 row 95, R28, R87, R423, R436, R1240–R1244, R3135001): its ten
//! effects, which Core #95's `call_to_chaos.rs` rolls and resolves, each built as it resolves (`lazy_part`,
//! R87, R113). Entry 9 is the engine's own rest-of-game effect (R458, R1241), so the table never leans on a
//! card file. `CHAOS_MED_EFFECTS_V0_6_6H` precedes #4154 (R4154305) and `CHAOS_MED_EFFECTS_V0_6_7K` #4285
//! (R4285005), for the kept scripts' replays (R767000).

use serde_json::{Value, json};

use crate::config::{
    CALL_TO_CHAOS_ETERNAL_CAP, CHAOS_MED_ACCLAIMED, CHAOS_MED_CN_CARDS, CHAOS_MED_CN_COST,
    CHAOS_MED_CN_COST_BEFORE_5700, CHAOS_MED_COST, CHAOS_MED_COST_V0_6_7K, CHAOS_MED_FUSE_COPIES,
    CHAOS_MED_HEAL_BEFORE_5700, CHAOS_MED_HEAL_V0_6_6H, CHAOS_MED_HEAL_V0_6_7K, CHAOS_MED_HERO_ARMOR,
    CHAOS_MED_HERO_ARMOR_BEFORE_5700, CHAOS_MED_HERO_ARMOR_V0_6_6H, CHAOS_MED_HERO_ARMOR_V0_6_7K,
    CHAOS_MED_NERFS, CHAOS_MED_PRIME_CARDS,
};
use crate::effects::add_to_hand::AddToHandArgs;
use crate::effects::delay::ForRestOfGameArgs;
use crate::effects::targets::{BoardScope, cards_in_scope};
use crate::effects::tune::{TuneDirection, tune_once};
use crate::prelude::json_as;
use crate::script::{Effect, EffectContext, EffectPart, Hook, hook};
use crate::state::{GameState, ModifierKind, find_instance, find_instance_mut};
use crate::subsystems::call_to_chaos::{ChaosEffectDef, ChaosGroup, cast_random_call_to_chaos};
use crate::subsystems::fuse::{FuseArgs, HandPrice};
use crate::wire::{PlayerId, SetName, ZoneName};

/// §7: the tokens (B2.2).
const TOKEN_SET: SetName = SetName::Meditative;
const JADE_BEAUTY_INDEX: &str = "39.5";
const GOLEM_INDEX: &str = "95.1";

/// R1241: entry 9's hook, which the engine resolves itself.
pub const CHAOS_ETERNAL_HOOK: &str = "@chaosEternal";
const CHAOS_ETERNAL_STEP: &str = "chaosEternal";
/// R169: entry 9's badge.
pub const CHAOS_ETERNAL_LABEL: &str = "At the start of each of your turns, cast a random Call to Chaos";

/// An effect's kind is a static name.
fn entry_kind(name: &str) -> &'static str {
    match name {
        "fuse" => "callToChaosMeditative:fuse",
        "cn" => "callToChaosMeditative:cn",
        "prime" => "callToChaosMeditative:prime",
        "armor" => "callToChaosMeditative:armor",
        "jade" => "callToChaosMeditative:jade",
        "acclaimed" => "callToChaosMeditative:acclaimed",
        "bounce" => "callToChaosMeditative:bounce",
        "golem" => "callToChaosMeditative:golem",
        "eternal" => "callToChaosMeditative:eternal",
        _ => "callToChaosMeditative",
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

/// Entries 2 and 3 (R60, R4285005), at `cost` or, `None`, the printed one (R5700054); a full hand burns (§2.4).
fn add_priced(name: &'static str, pool: Value, count: i32, cost: Option<i32>) -> Effect {
    entry(name, move |_ctx| {
        vec![crate::effects::add_to_hand::add_random_from_catalog(json_as(
            json!({
                "query": pool,
                "count": count,
                "costOverride": cost,
            }),
        ))]
    })
}

/// Entries 5 and 8, per R64; nothing on a full row.
fn summon_token(name: &'static str, index: &'static str) -> Effect {
    entry(name, move |_ctx| {
        let def_id = crate::catalog::def_id_by_index(TOKEN_SET, index);
        match def_id {
            None => vec![],
            Some(def_id) => vec![crate::effects::summon::summon(json_as(
                json!({ "defId": def_id }),
            ))],
        }
    })
}

/// R1241: how many of entry 9's effects `player` holds.
pub fn eternal_effects_held(state: &GameState, player: PlayerId) -> i32 {
    state.players[player]
        .mods
        .iter()
        .filter(|held| {
            matches!(
                &held.kind,
                ModifierKind::StartOfTurnEffect { resume, .. } if resume.hook == CHAOS_ETERNAL_HOOK
            )
        })
        .count() as i32
}

/// R1241: no `self`, so a new chain (R28's cap).
pub fn eternal_step() -> Hook {
    hook(|_ctx| vec![cast_random_call_to_chaos()])
}

/// 1. R1242, R3135001: the hand's non-Immutable cards (R23) fused into one (R77, R102, R469) plus
///    `CHAOS_MED_FUSE_COPIES` copy (R57's riders), at `cost`; a lone card is priced and copied unfused.
///    `fused` is hidden (R470).
fn fuse_entry(cost: i32) -> Effect {
    entry("fuse", move |_ctx| {
        vec![Effect::new("callToChaosMeditative:fuseHand", move |ctx| {
            let controller = ctx.controller;
            let state: &GameState = ctx.state;
            let fusable: Vec<_> = state.players[controller]
                .hand
                .iter()
                .filter(|card| !crate::layers::is_immutable(state, card))
                .cloned()
                .collect();
            let kept_id = match fusable.len() {
                0 => return,
                1 => fusable[0].id.clone(),
                _ => {
                    let fused = crate::subsystems::fuse::fuse(
                        ctx,
                        FuseArgs {
                            ingredients: fusable,
                            to_hand: Some(controller),
                            hand_price: Some(HandPrice::Free),
                            ..FuseArgs::default()
                        },
                    );
                    match fused {
                        Some(card) => card.id,
                        None => return,
                    }
                }
            };
            let Some(kept) = find_instance(ctx.state, &kept_id) else {
                return;
            };
            if kept.zone.z() != ZoneName::Hand {
                return;
            }
            if let Some(live) = find_instance_mut(ctx.state, &kept_id) {
                live.cost_override = Some(cost);
            }
            for _ in 0..CHAOS_MED_FUSE_COPIES {
                let copy = crate::effects::add_to_hand::add_to_hand(AddToHandArgs {
                    copy_of: Some(kept_id.clone()),
                    cost_override: Some(cost),
                    ..AddToHandArgs::default()
                });
                (copy.apply)(ctx);
            }
        })]
    })
}

/// 1. R4285005.
fn build_fuse() -> Effect {
    fuse_entry(CHAOS_MED_COST)
}

/// R4285005, R767000: entry 1 through v0.6.7k.
fn build_fuse_v0_6_7k() -> Effect {
    fuse_entry(CHAOS_MED_COST_V0_6_7K)
}

/// 2. CN cards of shipped sets (R380, R1420); R4285005.
fn build_cn() -> Effect {
    add_priced(
        "cn",
        json!({ "tags": ["CN"] }),
        CHAOS_MED_CN_CARDS,
        Some(CHAOS_MED_CN_COST),
    )
}

fn build_cn_before_5700() -> Effect {
    add_priced(
        "cn",
        json!({ "tags": ["CN"] }),
        CHAOS_MED_CN_CARDS,
        Some(CHAOS_MED_CN_COST_BEFORE_5700),
    )
}

/// R4285005, R767000: entry 2 through v0.6.7k.
fn build_cn_v0_6_7k() -> Effect {
    add_priced(
        "cn",
        json!({ "tags": ["CN"] }),
        CHAOS_MED_CN_CARDS,
        Some(CHAOS_MED_COST_V0_6_7K),
    )
}

/// 3. Prime holds its tokens (R1421); R4285005.
fn build_prime() -> Effect {
    add_priced("prime", json!({ "tags": ["Prime"] }), CHAOS_MED_PRIME_CARDS, None)
}

fn build_prime_before_5700() -> Effect {
    add_priced(
        "prime",
        json!({ "tags": ["Prime"] }),
        CHAOS_MED_PRIME_CARDS,
        Some(CHAOS_MED_COST),
    )
}

/// R4285005, R767000: entry 3 through v0.6.7k.
fn build_prime_v0_6_7k() -> Effect {
    add_priced(
        "prime",
        json!({ "tags": ["Prime"] }),
        CHAOS_MED_PRIME_CARDS,
        Some(CHAOS_MED_COST_V0_6_7K),
    )
}

/// 4. §6.1's Armor for the game (C+ #46's, R124), then an uncapped heal (§6.3), none since #5700 (R5700054):
///    R4285005, R4154305, R3135001.
fn armor_entry(armor: i32, heal: Option<i32>) -> Effect {
    entry("armor", move |_ctx| {
        let mut effects = vec![crate::effects::perks::gain_hero_armor(json_as(
            json!({ "amount": armor }),
        ))];
        effects.extend(heal.map(|heal| {
            crate::effects::heal(json_as(json!({
                "target": { "of": "selfHero" },
                "amount": heal
            })))
        }));
        effects
    })
}

fn build_armor() -> Effect {
    armor_entry(CHAOS_MED_HERO_ARMOR, None)
}

fn build_armor_before_5700() -> Effect {
    armor_entry(CHAOS_MED_HERO_ARMOR_BEFORE_5700, Some(CHAOS_MED_HEAL_BEFORE_5700))
}

/// R4285005, R767000: entry 4 through v0.6.7k.
fn build_armor_v0_6_7k() -> Effect {
    armor_entry(CHAOS_MED_HERO_ARMOR_V0_6_7K, Some(CHAOS_MED_HEAL_V0_6_7K))
}

/// R4154305, R767000: entry 4 through v0.6.6h.
fn build_armor_v0_6_6h() -> Effect {
    armor_entry(CHAOS_MED_HERO_ARMOR_V0_6_6H, Some(CHAOS_MED_HEAL_V0_6_6H))
}

/// 5. Jade Beauty (#39.5); the Jade Counter is untouched.
fn build_jade() -> Effect {
    summon_token("jade", JADE_BEAUTY_INDEX)
}

/// 6. R1243, R3135001: picks (R60) of non-token Acclaimed permanents, per R64, no Cry or Tribute (R1); its
///    tokens excluded (§5.1).
fn build_acclaimed() -> Effect {
    entry("acclaimed", |_ctx| {
        (0..CHAOS_MED_ACCLAIMED)
            .map(|_| {
                crate::effects::summon_random(json_as(json!({
                    "query": {
                        "tags": ["Acclaimed"],
                        "type": ["Unit", "Field Spell", "Trap", "Field Trap"]
                    }
                })))
            })
            .collect()
    })
}

/// 7. R1244: enemy permanents on the field bounced at once (R747, R11, R4), each in a hand Nerfed (a Degrade,
///    R386), hidden (R177, R440).
fn build_bounce() -> Effect {
    entry("bounce", |ctx| {
        let scope: BoardScope = json_as(json!({ "side": "enemy", "rows": ["units", "backrow"] }));
        let bounced: Vec<String> = cards_in_scope(ctx, &scope)
            .iter()
            .map(|card| card.id.clone())
            .collect();
        vec![
            crate::effects::bounce_all(scope),
            // Aimed in the hand, not its old stay (R174): a `tune_once` (B3.4 rule 1).
            Effect::new("callToChaosMeditative:nerfBounced", move |ctx| {
                for id in &bounced {
                    let Some(card) = find_instance(ctx.state, id)
                        .filter(|card| card.zone.z() == ZoneName::Hand)
                        .cloned()
                    else {
                        continue;
                    };
                    for _ in 0..CHAOS_MED_NERFS {
                        tune_once(ctx, &card, TuneDirection::Degrade, true);
                    }
                }
            }),
        ]
    })
}

/// 8. The CN Golem token (#95.1), per R64.
fn build_golem() -> Effect {
    summon_token("golem", GOLEM_INDEX)
}

/// 9. R458, R1241: stacks to `CALL_TO_CHAOS_ETERNAL_CAP`; at the cap, nothing, no re-roll (R87).
fn build_eternal() -> Effect {
    entry("eternal", |ctx| {
        if eternal_effects_held(ctx.state, ctx.controller) >= CALL_TO_CHAOS_ETERNAL_CAP {
            return vec![];
        }
        vec![crate::effects::delay::for_rest_of_game(ForRestOfGameArgs {
            step: CHAOS_ETERNAL_STEP.into(),
            label: CHAOS_ETERNAL_LABEL.into(),
            hook: Some(CHAOS_ETERNAL_HOOK.into()),
            data: None,
            player: None,
            at_end: None,
        })]
    })
}

/// §8.8 row 95's entries in print order; `chaosRolled` names each `label` to both players (R432, R373, R436).
/// Cut by #4154 (R4154305), #4285 (R4285005) and #5700 (R5700054).
pub const CHAOS_MED_EFFECTS: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "fuse",
        group: ChaosGroup::Unique,
        label: "Fuse your hand into one card and add 1 copy of it to your hand, both of which cost (1)",
        build: build_fuse,
    },
    ChaosEffectDef {
        name: "cn",
        group: ChaosGroup::Unique,
        label: "Add 2 random CN cards to your hand, which cost (0)",
        build: build_cn,
    },
    ChaosEffectDef {
        name: "prime",
        group: ChaosGroup::Unique,
        label: "Add 2 random Prime cards to your hand",
        build: build_prime,
    },
    ChaosEffectDef {
        name: "armor",
        group: ChaosGroup::Unique,
        label: "Your hero gains 10 Armor",
        build: build_armor,
    },
    ChaosEffectDef {
        name: "jade",
        group: ChaosGroup::Unique,
        label: "Summon a Jade Beauty",
        build: build_jade,
    },
    ChaosEffectDef {
        name: "acclaimed",
        group: ChaosGroup::Unique,
        label: "Summon 2 random Acclaimed cards",
        build: build_acclaimed,
    },
    ChaosEffectDef {
        name: "bounce",
        group: ChaosGroup::Unique,
        label: "Bounce every enemy permanent, then Nerf each card bounced",
        build: build_bounce,
    },
    ChaosEffectDef {
        name: "golem",
        group: ChaosGroup::Golem,
        label: "Summon a CN Golem",
        build: build_golem,
    },
    ChaosEffectDef {
        name: "eternal",
        group: ChaosGroup::More,
        label: "For the rest of the game, at the start of each of your turns, cast a random Call to Chaos",
        build: build_eternal,
    },
    // 10. Core's recursion over every edition's casts (R28, R87, R1240).
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: cast_random_call_to_chaos,
    },
];

/// R767000, R5700054: the entries before issue #5700, for `script_before_5700`'s replays.
pub const CHAOS_MED_EFFECTS_BEFORE_5700: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "fuse",
        group: ChaosGroup::Unique,
        label: "Fuse your hand into one card and add 1 copy of it to your hand, both of which cost (1)",
        build: build_fuse,
    },
    ChaosEffectDef {
        name: "cn",
        group: ChaosGroup::Unique,
        label: "Add 2 random CN cards to your hand, which cost (1)",
        build: build_cn_before_5700,
    },
    ChaosEffectDef {
        name: "prime",
        group: ChaosGroup::Unique,
        label: "Add 2 random Prime cards to your hand, which cost (1)",
        build: build_prime_before_5700,
    },
    ChaosEffectDef {
        name: "armor",
        group: ChaosGroup::Unique,
        label: "Your hero gains 3 Armor and you heal it 3",
        build: build_armor_before_5700,
    },
    ChaosEffectDef {
        name: "jade",
        group: ChaosGroup::Unique,
        label: "Summon a Jade Beauty",
        build: build_jade,
    },
    ChaosEffectDef {
        name: "acclaimed",
        group: ChaosGroup::Unique,
        label: "Summon 2 random Acclaimed cards",
        build: build_acclaimed,
    },
    ChaosEffectDef {
        name: "bounce",
        group: ChaosGroup::Unique,
        label: "Bounce every enemy permanent, then Nerf each card bounced",
        build: build_bounce,
    },
    ChaosEffectDef {
        name: "golem",
        group: ChaosGroup::Golem,
        label: "Summon a CN Golem",
        build: build_golem,
    },
    ChaosEffectDef {
        name: "eternal",
        group: ChaosGroup::More,
        label: "For the rest of the game, at the start of each of your turns, cast a random Call to Chaos",
        build: build_eternal,
    },
    // 10. Core's recursion over every edition's casts (R28, R87, R1240).
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: cast_random_call_to_chaos,
    },
];

/// R4285005, R767000: §8.8 row 95's entries through v0.6.7k, for `script_v0_6_7k`'s replays.
pub const CHAOS_MED_EFFECTS_V0_6_7K: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "fuse",
        group: ChaosGroup::Unique,
        label: "Fuse your hand into one card and add 1 copy of it to your hand, both of which cost (0)",
        build: build_fuse_v0_6_7k,
    },
    ChaosEffectDef {
        name: "cn",
        group: ChaosGroup::Unique,
        label: "Add 2 random CN cards to your hand, which cost (0)",
        build: build_cn_v0_6_7k,
    },
    ChaosEffectDef {
        name: "prime",
        group: ChaosGroup::Unique,
        label: "Add 2 random Prime cards to your hand, which cost (0)",
        build: build_prime_v0_6_7k,
    },
    ChaosEffectDef {
        name: "armor",
        group: ChaosGroup::Unique,
        label: "Your hero gains 4 Armor and you heal it 4",
        build: build_armor_v0_6_7k,
    },
    ChaosEffectDef {
        name: "jade",
        group: ChaosGroup::Unique,
        label: "Summon a Jade Beauty",
        build: build_jade,
    },
    ChaosEffectDef {
        name: "acclaimed",
        group: ChaosGroup::Unique,
        label: "Summon 2 random Acclaimed cards",
        build: build_acclaimed,
    },
    ChaosEffectDef {
        name: "bounce",
        group: ChaosGroup::Unique,
        label: "Bounce every enemy permanent, then Nerf each card bounced",
        build: build_bounce,
    },
    ChaosEffectDef {
        name: "golem",
        group: ChaosGroup::Golem,
        label: "Summon a CN Golem",
        build: build_golem,
    },
    ChaosEffectDef {
        name: "eternal",
        group: ChaosGroup::More,
        label: "For the rest of the game, at the start of each of your turns, cast a random Call to Chaos",
        build: build_eternal,
    },
    // 10. As above (R28, R87, R1240).
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: cast_random_call_to_chaos,
    },
];

/// R4154305, R767000: §8.8 row 95's entries through v0.6.6h, for `script_v0_6_6h`'s replays.
pub const CHAOS_MED_EFFECTS_V0_6_6H: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "fuse",
        group: ChaosGroup::Unique,
        label: "Fuse your hand into one card and add 1 copy of it to your hand, both of which cost (0)",
        build: build_fuse_v0_6_7k,
    },
    ChaosEffectDef {
        name: "cn",
        group: ChaosGroup::Unique,
        label: "Add 2 random CN cards to your hand, which cost (0)",
        build: build_cn_v0_6_7k,
    },
    ChaosEffectDef {
        name: "prime",
        group: ChaosGroup::Unique,
        label: "Add 2 random Prime cards to your hand, which cost (0)",
        build: build_prime_v0_6_7k,
    },
    ChaosEffectDef {
        name: "armor",
        group: ChaosGroup::Unique,
        label: "Your hero gains 5 Armor and you heal it 5",
        build: build_armor_v0_6_6h,
    },
    ChaosEffectDef {
        name: "jade",
        group: ChaosGroup::Unique,
        label: "Summon a Jade Beauty",
        build: build_jade,
    },
    ChaosEffectDef {
        name: "acclaimed",
        group: ChaosGroup::Unique,
        label: "Summon 2 random Acclaimed cards",
        build: build_acclaimed,
    },
    ChaosEffectDef {
        name: "bounce",
        group: ChaosGroup::Unique,
        label: "Bounce every enemy permanent, then Nerf each card bounced",
        build: build_bounce,
    },
    ChaosEffectDef {
        name: "golem",
        group: ChaosGroup::Golem,
        label: "Summon a CN Golem",
        build: build_golem,
    },
    ChaosEffectDef {
        name: "eternal",
        group: ChaosGroup::More,
        label: "For the rest of the game, at the start of each of your turns, cast a random Call to Chaos",
        build: build_eternal,
    },
    // 10. As above (R28, R87, R1240).
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: cast_random_call_to_chaos,
    },
];
