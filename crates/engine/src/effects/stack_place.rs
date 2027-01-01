//! R9663034 (VG+ #7 Clove, #8 Brim Stoner): place fresh Stack cards on zones of either side (§3.2), one prompt a
//! card: backrow zones, and unit zones too for a Flexible Field Spell (R10014000). The card is its side's (R12).
//! R10742011: a zone where a Unit acts takes a Two-Man card too, and where it may enter more than one way a second
//! prompt asks which.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::summon::{SummonPlacement, face_probe, summon_fresh_into, summoner_half};
use crate::prompts::{OpenPromptArgs, cell_option_label, open_prompt, option_key, resume_self};
use crate::script::{Effect, EffectContext};
use crate::state::{CardInstance, PromptOption};
use crate::wire::{Keyword, PlaceAt, PromptKind, Row, Selection, opponent_of};
use crate::zones::{ZoneSlot, accepts_stack_card, is_empty, is_open, slots_of};

/// This one included.
pub const LEFT_TO_PLACE_KEY: &str = "leftToPlace";
/// R10742011: the zone picked, while the prompt for the way in is open.
const PLACE_ZONE_KEY: &str = "placeZone";
pub const PLACE_PROMPT: &str = "Stack it, or place it on the left or right?";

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
    /// R10742013: granted to the card before it lands.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<Keyword>,
    /// R10742013: its controller's zones alone.
    #[serde(default)]
    pub own_side: bool,
}

/// R10014000: whether `def_id`, as this game's catalog prints it, goes on unit zones too.
pub fn takes_unit_zones(ctx: &EffectContext<'_>, def_id: &str) -> bool {
    let probe = face_probe(def_id, ctx.controller, false);
    crate::layers::lies_flexibly(ctx.state, &probe)
}

fn probe_with(ctx: &EffectContext<'_>, def_id: &str, keywords: &[Keyword]) -> CardInstance {
    let mut probe = face_probe(def_id, ctx.controller, false);
    for keyword in keywords {
        crate::effects::buff::grant_onto(&mut probe, keyword);
    }
    probe
}

/// The controller's first, each side's backrow before its unit zones.
fn stack_zones(ctx: &EffectContext<'_>, def_id: &str, keywords: &[Keyword], own_side: bool) -> Vec<ZoneSlot> {
    let half = summoner_half(ctx);
    let probe = probe_with(ctx, def_id, keywords);
    let units_too = crate::layers::lies_flexibly(ctx.state, &probe);
    let sides = [ctx.controller, opponent_of(ctx.controller)];
    sides[..if own_side { 1 } else { sides.len() }]
        .iter()
        .flat_map(|player| {
            // Not BOTH_ROWS: the prompt lists the backrow first, where a card that isn't Flexible goes.
            [Row::Backrow, Row::Units]
                .into_iter()
                .flat_map(|row| slots_of(*player, row))
        })
        .filter(|slot| crate::geometry::lane_in_half(ctx.state, slot.lane, half))
        .filter(|slot| {
            if !crate::play_choices::placements_at(ctx.state, &probe, slot, &[]).is_empty() {
                true
            } else if slot.row == Row::Units && !units_too {
                false
            } else if is_empty(ctx.state, *slot) {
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
        let options: Vec<PromptOption> = stack_zones(ctx, &args.def_id, &args.keywords, args.own_side)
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

/// The zone the player picked: this answer's, or the one its way-in prompt carries.
fn picked_zone(ctx: &EffectContext<'_>) -> Option<ZoneSlot> {
    let carried = || {
        ctx.data
            .get(PLACE_ZONE_KEY)
            .and_then(|zone| serde_json::from_value::<Selection>(zone.clone()).ok())
    };
    match ctx
        .targets
        .iter()
        .find(|picked| matches!(picked, Selection::Zone { .. }))
        .cloned()
        .or_else(carried)?
    {
        Selection::Zone { player, row, lane } => Some(ZoneSlot { player, row, lane }),
        _ => None,
    }
}

const WAYS: [(PlaceAt, &str, &str); 3] = [
    (PlaceAt::Stack, "stack", "Stack"),
    (PlaceAt::Left, "left", "Place on the left"),
    (PlaceAt::Right, "right", "Place on the right"),
];

fn picked_way(ctx: &EffectContext<'_>) -> Option<PlaceAt> {
    ctx.targets.iter().find_map(|picked| match picked {
        Selection::Mode { option } => WAYS
            .iter()
            .find(|(_, key, _)| key == option)
            .map(|(place, ..)| *place),
        _ => None,
    })
}

/// R10742011: whether the answer just given names a zone `args.def_id` may enter more than one way, so
/// `ask_way_in` comes before `place_on_chosen_zone`.
pub fn way_in_unasked(ctx: &EffectContext<'_>, args: &PlaceOnChosenZoneArgs) -> bool {
    picked_way(ctx).is_none()
        && picked_zone(ctx).is_some_and(|slot| {
            let probe = probe_with(ctx, &args.def_id, &args.keywords);
            crate::play_choices::placements_at(ctx.state, &probe, &slot, &[]).len() > 1
        })
}

/// R10742011: stack, left or right, answered to the same step with the zone and the count kept.
pub fn ask_way_in(step: &str, args: PlaceOnChosenZoneArgs) -> Effect {
    let step = step.to_string();
    Effect::new("askWayIn", move |ctx| {
        let Some(slot) = picked_zone(ctx) else {
            return;
        };
        let probe = probe_with(ctx, &args.def_id, &args.keywords);
        let ways = crate::play_choices::placements_at(ctx.state, &probe, &slot, &[]);
        let options = WAYS
            .iter()
            .filter(|(place, ..)| ways.contains(place))
            .map(|(_, key, label)| {
                let selection = Selection::Mode {
                    option: (*key).to_string(),
                };
                PromptOption {
                    key: option_key(&selection),
                    label: (*label).to_string(),
                    selection,
                    cost: None,
                    radiant: None,
                }
            })
            .collect();
        let zone = Selection::Zone {
            player: slot.player,
            row: slot.row,
            lane: slot.lane,
        };
        let data = IndexMap::from([
            (LEFT_TO_PLACE_KEY.to_string(), Value::from(left_to_place(ctx))),
            (
                PLACE_ZONE_KEY.to_string(),
                serde_json::to_value(&zone).unwrap_or(Value::Null),
            ),
        ]);
        let resume = resume_self(ctx, &step, data);
        let player = ctx.controller;
        open_prompt(
            ctx,
            OpenPromptArgs {
                player,
                kind: PromptKind::Mode,
                aim: None,
                prompt: PLACE_PROMPT.to_string(),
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

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PlaceOnChosenZoneArgs {
    pub def_id: String,
    pub radiant: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<Keyword>,
    #[serde(default)]
    pub own_side: bool,
}

/// No Cry (R1).
pub fn place_on_chosen_zone(args: PlaceOnChosenZoneArgs) -> Effect {
    Effect::new("placeOnChosenZone", move |ctx| {
        let Some(slot) = picked_zone(ctx)
            .filter(|slot| stack_zones(ctx, &args.def_id, &args.keywords, args.own_side).contains(slot))
        else {
            return;
        };
        let at = SummonPlacement {
            stack: Some(true),
            radiant: args.radiant.then_some(true),
            arrives_with: (!args.keywords.is_empty()).then(|| args.keywords.clone()),
            place: picked_way(ctx),
            ..SummonPlacement::default()
        };
        summon_fresh_into(ctx, &args.def_id, slot.player, &slot, &at, false, false);
    })
}
