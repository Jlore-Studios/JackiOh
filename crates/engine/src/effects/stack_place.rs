//! R9663034 (VG+ #7 Clove, #8 Brim Stoner): place fresh Stack cards on zones of either side (§3.2), one prompt a
//! card: backrow zones, and unit zones too for a Flexible Field Spell (R10014000). The card is its side's (R12).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::summon::{SummonPlacement, face_probe, summon_fresh_into, summoner_half};
use crate::prompts::{OpenPromptArgs, cell_option_label, open_prompt, option_key, resume_self};
use crate::script::{Effect, EffectContext};
use crate::state::PromptOption;
use crate::wire::{PromptKind, Row, Selection, opponent_of};
use crate::zones::{ZoneSlot, accepts_stack_card, is_empty, is_open, slots_of};

/// This one included.
pub const LEFT_TO_PLACE_KEY: &str = "leftToPlace";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AskStackZoneArgs {
    /// The resume step the answer runs: `place_on_chosen_zone`, then this again with `left_to_place` less one.
    pub step: String,
    /// The card to place: its row, or both for a Flexible Field Spell (R10014000).
    pub def_id: String,
    pub prompt: String,
    pub left: i32,
}

/// R10014000: whether `def_id`, as this game's catalog prints it, goes on unit zones too.
pub fn takes_unit_zones(ctx: &EffectContext<'_>, def_id: &str) -> bool {
    let probe = face_probe(def_id, ctx.controller, false);
    crate::layers::is_flexible_field_spell(ctx.state, &probe)
}

/// The controller's first, each side's backrow before its unit zones.
fn stack_zones(ctx: &EffectContext<'_>, def_id: &str) -> Vec<ZoneSlot> {
    let half = summoner_half(ctx);
    let rows: &[Row] = if takes_unit_zones(ctx, def_id) {
        // Not BOTH_ROWS: the prompt lists the backrow first, where a card that isn't Flexible goes.
        &[Row::Backrow, Row::Units]
    } else {
        &[Row::Backrow]
    };
    [ctx.controller, opponent_of(ctx.controller)]
        .into_iter()
        .flat_map(|player| rows.iter().flat_map(move |row| slots_of(player, *row)))
        .filter(|slot| crate::geometry::lane_in_half(ctx.state, slot.lane, half))
        .filter(|slot| {
            if is_empty(ctx.state, *slot) {
                is_open(ctx.state, *slot) && !crate::geometry::is_void(ctx.state, *slot)
            } else {
                accepts_stack_card(ctx.state, *slot, Default::default())
            }
        })
        .collect()
}

pub fn ask_stack_zone(args: AskStackZoneArgs) -> Effect {
    Effect::new("askStackZone", move |ctx| {
        if args.left <= 0 {
            return;
        }
        let chooser = ctx.controller;
        let options: Vec<PromptOption> = stack_zones(ctx, &args.def_id)
            .into_iter()
            .map(|slot| {
                let selection = Selection::Zone {
                    player: slot.player,
                    row: slot.row,
                    lane: slot.lane,
                };
                PromptOption {
                    key: option_key(&selection),
                    label: cell_option_label(slot.player, slot.row, slot.lane, chooser),
                    selection,
                    cost: None,
                    radiant: None,
                }
            })
            .collect();
        if options.is_empty() {
            return;
        }
        let data = IndexMap::from([(LEFT_TO_PLACE_KEY.to_string(), Value::from(args.left))]);
        let resume = resume_self(ctx, &args.step, data);
        open_prompt(
            ctx,
            OpenPromptArgs {
                player: chooser,
                kind: PromptKind::Cell,
                aim: None,
                prompt: args.prompt.clone(),
                options,
                min: None,
                max: None,
                budget: None,
                owner: None,
                resume,
            },
        );
    })
}

pub fn left_to_place(ctx: &EffectContext<'_>) -> i32 {
    ctx.data
        .get(LEFT_TO_PLACE_KEY)
        .and_then(Value::as_i64)
        .and_then(|left| i32::try_from(left).ok())
        .unwrap_or(0)
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PlaceOnChosenZoneArgs {
    pub def_id: String,
    pub radiant: bool,
}

/// No Cry (R1).
pub fn place_on_chosen_zone(args: PlaceOnChosenZoneArgs) -> Effect {
    Effect::new("placeOnChosenZone", move |ctx| {
        let chosen = ctx.targets.iter().find_map(|selection| match selection {
            Selection::Zone { player, row, lane } => Some(ZoneSlot {
                player: *player,
                row: *row,
                lane: *lane,
            }),
            _ => None,
        });
        let Some(slot) = chosen.filter(|slot| stack_zones(ctx, &args.def_id).contains(slot)) else {
            return;
        };
        let at = SummonPlacement {
            stack: Some(true),
            radiant: args.radiant.then_some(true),
            ..SummonPlacement::default()
        };
        summon_fresh_into(ctx, &args.def_id, slot.player, &slot, &at, false, false);
    })
}
