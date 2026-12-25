//! Declared numbers (docs/classic-sets.md B3.4 rule 5, R386): numbers beyond cost, stats and numbered
//! keywords that tunes may move.
//!
//! A card declares them (`CardDef.params`), its texts write `{key}`, and `param(ctx, key)` reads the printed
//! value moved by tuning, within bounds; `view_for` (`params_view`) and `preview` (R280) read the same, so
//! they agree. `param_in_reach`: what a tune may reach (`tunedOn`, R749, R1431; a power's, #98 Heroic
//! Power's, R1430).
//!
//! A fused card (R77, R102) runs each ingredient's text on its own declaration (`work::PART_KEY`); its own
//! numbers are its ingredients' (first of each key, on its face: R469, R4334000) under one tuning record. An
//! undeclared number panics (SURFACE's §4.4.9); a digest id's ingredients come from `state.transient_defs`
//! (SURFACE's §6.6: no digest table).

use indexmap::IndexMap;
use serde_json::Value;

use crate::catalog::def_of;
use crate::config::{PARAM_DEFAULT_STEP, TUNE_MIN_AMOUNT};
use crate::effects::tune::TuneDirection;
use crate::effects::tune_live::{TuneZone, is_live, param_acts, tune_zone_of};
use crate::script::{
    ConditionContext, CostArgs, EffectContext, HookArgs, ReplacementContext, TargetCheckArgs,
    WouldCounterArgs,
};
use crate::state::{CardInstance, GameState};
use crate::tuning::{add_step, tidy_tuning, tuning_of};
use crate::wire::{Param, ParamBetter, ParamTunedOn, Tuning};

/// B3.4 rule 5: a fused definition's (R77, R102) are its ingredients', first of each key.
pub fn params_of(state: &GameState, def_id: &str) -> Vec<Param> {
    params_on_face(state, def_id, false)
        .into_iter()
        .map(|(param, _)| param)
        .collect()
}

/// R102, R469, R4334000: with faces: a fused ingredient's Radiant when R469's mark is on it or a fused
/// ingredient above (as `fuse::fused_script`), else `radiant`.
fn params_on_face(state: &GameState, def_id: &str, radiant: bool) -> Vec<(Param, bool)> {
    let def = def_of(Some(state), def_id);
    if let Some(params) = def.params.as_ref() {
        return params.iter().map(|param| (param.clone(), radiant)).collect();
    }
    let Some(specs) = crate::catalog::fused_id_specs(Some(state), def_id) else {
        return Vec::new();
    };
    let mut out: Vec<(Param, bool)> = Vec::new();
    for spec in specs {
        let face = radiant || spec.radiant == Some(true);
        for (param, on) in params_on_face(state, &spec.def_id, face) {
            if !out.iter().any(|(held, _)| held.key == param.key) {
                out.push((param, on));
            }
        }
    }
    out
}

/// R4334000: a fused definition's first declaring part's face (`params_on_face`), else `radiant`; only fused
/// ids walk parts.
fn face_of(state: &GameState, def_id: &str, key: &str, radiant: bool) -> bool {
    if crate::catalog::fused_head_len(def_id).is_none() {
        return radiant;
    }
    params_on_face(state, def_id, radiant)
        .into_iter()
        .find(|(param, _)| param.key == key)
        .map_or(radiant, |(_, on)| on)
}

pub fn param_decl_of(state: &GameState, def_id: &str, key: &str) -> Option<Param> {
    // A catalog card's own list first, no copy of it made (`params_on_face`).
    let own = match def_of(Some(state), def_id).params.as_ref() {
        Some(params) => params.iter().find(|param| param.key == key).cloned(),
        None => params_of(state, def_id)
            .into_iter()
            .find(|param| param.key == key),
    };
    if own.is_some() {
        return own;
    }
    // R3574001: a past version (R3538002) may run a newer script; an undeclared number reads off today's
    // catalog.
    let card = crate::catalog::past_card_of(def_id);
    if card == def_id {
        return None;
    }
    params_of(state, card).into_iter().find(|param| param.key == key)
}

/// R4382000: under a carried catalog (R767000), the build's declaration, as R3574001. Only `param_value` uses
/// it: `param_or` keeps its printed number (R2657006), `declared_or` its flag.
fn carried_decl_of(state: &GameState, def_id: &str, key: &str) -> Option<Param> {
    crate::catalog::folding()?;
    crate::catalog::with_shipped(None, || {
        crate::catalog::find_def(Some(state), def_id)?;
        param_decl_of(state, def_id, key)
    })
}

/// B3.4 rule 5: the declared `step`, else `PARAM_DEFAULT_STEP` of the printed value.
pub fn param_step(param: &Param, printed: i32) -> i32 {
    if let Some(step) = param.step {
        return step.max(1);
    }
    default_param_step(printed)
}

/// B3.4 rule 5: `PARAM_DEFAULT_STEP` for a number printed `printed`.
pub fn default_param_step(printed: i32) -> i32 {
    let size = printed.abs();
    if size <= PARAM_DEFAULT_STEP.small.up_to {
        return PARAM_DEFAULT_STEP.small.step;
    }
    if size <= PARAM_DEFAULT_STEP.medium.up_to {
        return PARAM_DEFAULT_STEP.medium.step;
    }
    // Rounded half up (SURFACE §4.4.4).
    let quarter = (f64::from(size) / f64::from(PARAM_DEFAULT_STEP.large_divisor) + 0.5).floor() as i32;
    quarter.max(1)
}

/// B3.4 rule 5, R386: the floor: `min`, else 1, or the printed value if lower.
fn param_min(param: &Param, printed: i32) -> i32 {
    param.min.unwrap_or_else(|| TUNE_MIN_AMOUNT.min(printed))
}

fn param_max(param: &Param) -> Option<i32> {
    param.max
}

/// R749, R1431: either face, unless `tunedOn` names its one printing face.
fn tuned_on_face(param: &Param, radiant: bool) -> bool {
    match param.tuned_on {
        None => true,
        Some(ParamTunedOn::Radiant) => radiant,
        Some(ParamTunedOn::Base) => !radiant,
    }
}

/// R1430: an Activate ability with `power`'s id (`abilities_of`), or `<name>#n` on a fused card (R102).
fn has_power(state: &GameState, card: &CardInstance, power: &str) -> bool {
    crate::subsystems::activate::abilities_of(state, card)
        .iter()
        .any(|decl| decl.id.split('#').next() == Some(power))
}

/// B3.4 rule 3's Number row, KY's Constant: not off its `tunedOn` face (R749, R1431); a power's
/// (`Param.power`) only while the card has it (R1430), its tuning kept.
pub fn param_in_reach(state: &GameState, card: &CardInstance, param: &Param) -> bool {
    if !tuned_on_face(param, card.radiant) {
        return false;
    }
    match param.power.as_deref() {
        None => true,
        Some(power) => has_power(state, card, power),
    }
}

/// The one formula. R749, R1431: printed on the other face; an absent power's still tuned (R1430).
fn value_with(param: &Param, radiant: bool, tuning: Option<&Tuning>, steps: Option<i32>) -> i32 {
    let printed = if radiant { param.radiant } else { param.base };
    if !tuned_on_face(param, radiant) {
        return printed;
    }
    let set = tuning
        .and_then(|t| t.set.as_ref())
        .and_then(|set| set.get(&param.key))
        .copied();
    let count = steps
        .or_else(|| {
            tuning
                .and_then(|t| t.numbers.as_ref())
                .and_then(|numbers| numbers.get(&param.key))
                .copied()
        })
        .unwrap_or(0);
    if set.is_none() && count == 0 {
        return printed;
    }
    let raw = set.unwrap_or(printed) + count * param_step(param, printed);
    let floored = param_min(param, printed).max(raw);
    match param_max(param) {
        Some(max) => max.min(floored),
        None => floored,
    }
}

/// `param_value`'s options: another definition (a fused ingredient, `param`) and the face.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParamValueOptions {
    pub def_id: Option<String>,
    pub radiant: Option<bool>,
}

/// B3.4 rule 5, R386: `key` on `instance` now, for `view_for` (`CardView.params`) and `preview` (R280). An
/// undeclared key panics: a catalog error, not 0. R4382000: a carried catalog tries the build's definition
/// first.
pub fn param_value(
    state: &GameState,
    instance: Option<&CardInstance>,
    key: &str,
    options: ParamValueOptions,
) -> i32 {
    let def_id = match options
        .def_id
        .or_else(|| instance.map(|card| card.def_id.clone()))
    {
        Some(def_id) => def_id,
        None => panic!("param \"{key}\": no card to read it on (B3.4 rule 5)"),
    };
    let Some(param) = param_decl_of(state, &def_id, key).or_else(|| carried_decl_of(state, &def_id, key))
    else {
        panic!("{def_id} declares no number \"{key}\" (B3.4 rule 5, CardDef.params)");
    };
    // R4334000: the declaring part's face.
    let radiant = options
        .radiant
        .unwrap_or_else(|| face_of(state, &def_id, key, instance.is_some_and(|card| card.radiant)));
    value_with(
        &param,
        radiant,
        instance.and_then(|card| card.tuning.as_ref()),
        None,
    )
}

/// R386: a number a static flag stands for (#73's `cap`, #64's `giftLimit`, #79's `echoGain`, #84's `armor`
/// and `paidArmor`): `flag` moved as tunes moved `key`, so a fused card's (R102) summed flag moves too. No
/// `key`: `flag`.
pub fn declared_or(state: &GameState, card: &CardInstance, key: &str, flag: i32) -> i32 {
    let Some(param) = param_decl_of(state, &card.def_id, key) else {
        return flag;
    };
    // R4334000: so untuned moves by 0.
    let printed = value_with(
        &param,
        face_of(state, &card.def_id, key, card.radiant),
        None,
        None,
    );
    flag + param_value(state, Some(card), key, ParamValueOptions::default()) - printed
}

/// What `param` reads: an `EffectContext` or a hook's argument.
pub trait ParamContext {
    fn param_state(&self) -> &GameState;
    /// The running card, `None` once ceased.
    fn param_self(&self) -> Option<&CardInstance>;
    fn param_radiant(&self) -> bool;
    /// The run's `data`, absent on a hook's arguments.
    fn param_data(&self) -> Option<&IndexMap<String, Value>> {
        None
    }
    /// The running text's definition, absent on a hook's arguments.
    fn param_def_id(&self) -> Option<&str> {
        None
    }
}

impl ParamContext for EffectContext<'_> {
    fn param_state(&self) -> &GameState {
        &*self.sink.state
    }
    fn param_self(&self) -> Option<&CardInstance> {
        self.live_self()
    }
    fn param_radiant(&self) -> bool {
        self.radiant
    }
    fn param_data(&self) -> Option<&IndexMap<String, Value>> {
        Some(&self.data)
    }
    fn param_def_id(&self) -> Option<&str> {
        self.def_id.as_deref()
    }
}

impl ParamContext for HookArgs<'_> {
    fn param_state(&self) -> &GameState {
        self.state
    }
    fn param_self(&self) -> Option<&CardInstance> {
        Some(self.self_)
    }
    fn param_radiant(&self) -> bool {
        self.radiant
    }
}

/// MD-D4, R1120: like any pure-read hook.
impl ParamContext for crate::script::AttackModArgs<'_> {
    fn param_state(&self) -> &GameState {
        self.state
    }
    fn param_self(&self) -> Option<&CardInstance> {
        Some(self.self_)
    }
    fn param_radiant(&self) -> bool {
        self.radiant
    }
}

impl ParamContext for ConditionContext<'_> {
    fn param_state(&self) -> &GameState {
        self.state
    }
    fn param_self(&self) -> Option<&CardInstance> {
        Some(self.self_)
    }
    fn param_radiant(&self) -> bool {
        self.radiant
    }
}

impl ParamContext for TargetCheckArgs<'_> {
    fn param_state(&self) -> &GameState {
        self.state
    }
    fn param_self(&self) -> Option<&CardInstance> {
        Some(self.self_)
    }
    fn param_radiant(&self) -> bool {
        self.radiant
    }
}

impl ParamContext for ReplacementContext<'_> {
    fn param_state(&self) -> &GameState {
        self.state
    }
    fn param_self(&self) -> Option<&CardInstance> {
        Some(self.self_)
    }
    fn param_radiant(&self) -> bool {
        self.radiant
    }
}

impl ParamContext for WouldCounterArgs<'_> {
    fn param_state(&self) -> &GameState {
        self.state
    }
    fn param_self(&self) -> Option<&CardInstance> {
        Some(self.self_)
    }
    fn param_radiant(&self) -> bool {
        self.self_.radiant
    }
}

impl ParamContext for CostArgs<'_> {
    fn param_state(&self) -> &GameState {
        self.state
    }
    fn param_self(&self) -> Option<&CardInstance> {
        Some(self.instance)
    }
    fn param_radiant(&self) -> bool {
        self.instance.radiant
    }
}

/// B3.4 rule 5: a script's number in place of a literal (`param(ctx, "damage")`), off the running text's
/// declaration (a fused ingredient, `work::PART_KEY`; B5 E14, R546: `ctx.def_id`'s, as a Classic #57 Echo's
/// copy). A ceased card (R127) reads its printed value.
pub fn param<C: ParamContext + ?Sized>(ctx: &C, key: &str) -> i32 {
    param_read(ctx, key, None)
}

/// R2657006: `printed` when the folding definition lacks `key` (an older version's replay, R767000).
pub fn param_or<C: ParamContext + ?Sized>(ctx: &C, key: &str, printed: i32) -> i32 {
    param_read(ctx, key, Some(printed))
}

fn param_read<C: ParamContext + ?Sized>(ctx: &C, key: &str, printed: Option<i32>) -> i32 {
    let state = ctx.param_state();
    let self_ = ctx.param_self();
    // R1850000: a copier reads its copied text's numbers on the copied face.
    let copied = if ctx.param_def_id().is_none() {
        self_.and_then(crate::subsystems::unit_text::unit_text_of)
    } else {
        None
    };
    let mut radiant = copied
        .as_ref()
        .map_or_else(|| ctx.param_radiant(), |copy| copy.radiant);
    let mut def_id: String = match ctx
        .param_def_id()
        .map(str::to_string)
        .or_else(|| copied.map(|copy| copy.def_id))
        .or_else(|| self_.map(|card| card.def_id.clone()))
    {
        Some(def_id) => def_id,
        None => panic!("param \"{key}\": no card to read it on (B3.4 rule 5)"),
    };
    let path = ctx.param_data().and_then(crate::work::part_path_of);
    for index in path.iter().flatten() {
        let part =
            crate::catalog::fused_id_specs(Some(state), &def_id).and_then(|specs| specs.get(*index).cloned());
        match part {
            // R469, R4334000: a Radiant ingredient reads there.
            Some(spec) => {
                radiant = radiant || spec.radiant == Some(true);
                def_id = spec.def_id;
            }
            None => {
                let joined: Vec<String> = path.iter().flatten().map(usize::to_string).collect();
                panic!(
                    "param \"{key}\": {def_id} has no ingredient {index} on the part path {} (R102, R468)",
                    joined.join(".")
                );
            }
        }
    }
    if let Some(printed) = printed
        && param_decl_of(state, &def_id, key).is_none()
    {
        return printed;
    }
    // R4334000: a fused number read with no place named (an aura's) is the first declaring part's.
    let radiant = face_of(state, &def_id, key, radiant);
    param_value(
        state,
        self_,
        key,
        ParamValueOptions {
            def_id: Some(def_id),
            radiant: Some(radiant),
        },
    )
}

/// R5049000: for the face model, which fills each fused part with its own number (R102), by `params_view`'s
/// formula.
pub fn tuned_value(param: &Param, radiant: bool, tuning: Option<&Tuning>) -> i32 {
    value_with(param, radiant, tuning, None)
}

/// B3.4 rule 5, R386: `CardView.params`, a fused card's each on its ingredient's face (R4334000); `None` if
/// none.
pub fn params_view(state: &GameState, instance: &CardInstance) -> Option<IndexMap<String, i32>> {
    let params = params_on_face(state, &instance.def_id, instance.radiant);
    if params.is_empty() {
        return None;
    }
    let mut out: IndexMap<String, i32> = IndexMap::new();
    for (param, on) in &params {
        out.insert(
            param.key.clone(),
            value_with(param, *on, instance.tuning.as_ref(), None),
        );
    }
    Some(out)
}

/// A number one step would change: declaration, steps, move.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SteppableParam {
    pub param: Param,
    pub steps: i32,
    pub delta: i32,
}

/// B3.4 rule 3's "Number" row: numbers in reach (`param_in_reach`) and live where the card is (`Param.read`,
/// R3888000, R3888001) that a step in `direction` would change, in declaration order.
pub fn steppable_params(
    state: &GameState,
    instance: &CardInstance,
    change: TuneDirection,
) -> Vec<SteppableParam> {
    steppable_params_times(state, instance, change, crate::config::TUNE_MULTIPLIER_NONE)
}

/// R1160 (Meditative #84 Volatility, ME-TUNEMULT): `times` steps; the first that would not move stops, so
/// only what moved is recorded.
pub fn steppable_params_times(
    state: &GameState,
    instance: &CardInstance,
    change: TuneDirection,
    times: i32,
) -> Vec<SteppableParam> {
    let Some(zone) = tune_zone_of(state, instance) else {
        return Vec::new();
    };
    steppable_params_in(state, instance, change, times, zone)
}

/// R3888000: as though the card were in `zone` (a hidden Nerf reads the being-played column, R1845001).
pub fn steppable_params_in(
    state: &GameState,
    instance: &CardInstance,
    change: TuneDirection,
    times: i32,
    zone: TuneZone,
) -> Vec<SteppableParam> {
    params_of(state, &instance.def_id)
        .into_iter()
        .filter(|param| param_in_reach(state, instance, param))
        // R3888000: drawn only where its reader still can (R1748000's Cry, on the shown face, R2261001).
        .filter(|param| is_live(state, instance, zone, param_acts(state, instance, param)))
        .filter_map(|param| {
            let toward_better = if change == TuneDirection::Upgrade { 1 } else { -1 };
            let unit = if param.better == ParamBetter::Up {
                toward_better
            } else {
                -toward_better
            };
            let tuning = instance.tuning.as_ref();
            let now = value_with(&param, instance.radiant, tuning, None);
            let recorded = tuning
                .and_then(|t| t.numbers.as_ref())
                .and_then(|numbers| numbers.get(&param.key))
                .copied()
                .unwrap_or(0);
            let mut value = now;
            let mut taken = 0;
            for k in 1..=times.max(1) {
                let next = value_with(&param, instance.radiant, tuning, Some(recorded + unit * k));
                if next == value {
                    break;
                }
                value = next;
                taken = k;
            }
            if taken == 0 {
                None
            } else {
                Some(SteppableParam {
                    param,
                    steps: unit * taken,
                    delta: value - now,
                })
            }
        })
        .collect()
}

/// B3.4 rule 4: `tuning.numbers`.
pub fn step_param(instance: &mut CardInstance, key: &str, steps: i32) {
    let tuning = tuning_of(instance);
    tuning.numbers = Some(add_step(tuning.numbers.as_ref(), key, steps));
    tidy_tuning(instance);
}

/// Classic+ #41 KY's Constant: `tuning.set`, spending prior steps; later tunes step from it.
pub fn set_param(instance: &mut CardInstance, key: &str, value: i32) {
    let tuning = tuning_of(instance);
    tuning
        .set
        .get_or_insert_with(IndexMap::new)
        .insert(key.to_string(), value);
    let mut numbers = tuning.numbers.clone().unwrap_or_default();
    numbers.shift_remove(key);
    tuning.numbers = Some(numbers);
    tidy_tuning(instance);
}
