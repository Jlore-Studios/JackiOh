//! §10.5's eight steps (`PLAY_STEPS`), driven over one JSON `PlayRun` (BUILD M3-T2/T3, R81, R90); a step
//! leaving a prompt open owes the rest to `state.work` (§9.3). Echo (R30, §6.1) is step 6 re-running step 5
//! per repeat, with fresh prompts (none if it keeps its targets, R3048002).
//!
//! The announce (B5 E1, R448) between 3 and 4 is a Counter window (§10.3); step 1 is the targeting point (B5
//! E5, E9, R450), step 3 may replace the card (R449), step 4 counts it (R451).
//!
//! Not here: choices (`play_choices.rs`, R90), costs (`mana.rs`, R65), card text (CLAUDE.md rule 5), R43's
//! powers. Entry points: SURFACE §6.6.

use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};

use crate::animated::animate_on_entry;
use crate::announce::{begin_announce, end_announce, is_announce_live};
use crate::catalog::def_of;
use crate::config::{FENG_SHUI_BRITTLE, QUICKSTRIKER_COMBO_MULTIPLE, X_CEILING};
use crate::cost_rules::why_play_banned;
use crate::damage::{DamageArgs, DamageTarget, deal_damage};
use crate::draw::{add_to_hand, draw};
use crate::draw_complete::{CAST_ON_DRAW_KEY, release_draw};
use crate::echo::{
    EXILE_ON_LANDING, ResolvedCard, add_echo_repeats, drop_echo_repeats, echo_repeats_owed, exile_on_landing,
    land_after_resolution, queue_echo_repeats, take_echo_repeat,
};
use crate::enchantments::{EnchantmentKind, has_enchantment};
use crate::faces::card_type_of;
use crate::geometry::Half;
use crate::graveyard_play::{in_own_graveyard, mana_due, spend_plague_tokens, why_graveyard_play_refused};
use crate::mana::{cost_rules_spent_by, is_x_cost, mana_event, modifier_is_live, play_cost, push_mana_spent};
use crate::modifiers::remove_modifier;
use crate::multipliers::{Multiplied, extra_runs};
use crate::play_choices::{
    DECLARATION_SLICES_KEY, active_target_decls, chooses_x, declaration_slices, declared_modes,
    declared_targets, default_zone_for, equip_host_at, in_declared_order, interceptor_fits_decl,
    legal_selections_for, mode_option_allowed, play_made_radiant, play_uses, plays_on_stack,
    radiant_first_plays, radiant_plays, resolving_face, selections_per_declaration, targeting_decls_of,
    targeting_discards_required, targets_follow_modes, why_choices_refused,
};
use crate::play_counts::record_play;
use crate::prompts::{
    AnswerInput, HookResumableOptions, OpenPromptArgs, cell_option_label, hero_option_label, open_prompt,
    run_hook_resumable, take_answer,
};
use crate::query::played_earlier;
use crate::random_cast::{
    count_chain_cast, prefer_enemies, prefer_friends, random_cast_of, random_picks, with_cast_mode,
};
use crate::resolve::{
    CastOptions, HookName, MANA_BEFORE_PLAY_KEY, flag_return_to_hand_at_end_of_turn, note_return_price,
};
use crate::script::{EngineSink, FlagOrCount};
use crate::state::{
    AnnounceRecord, CardInstance, CastMode, EngineError, GameState, ModifierExpiry, ModifierKind, PlayRecord,
    PromptOption, QueuedTrigger, Resume, WorkItem, find_instance, find_instance_mut, new_instance,
};
use crate::state_check::{sacrifice_together, state_check};
use crate::stays::{exit_mark, left_field_after};
use crate::subsystems::copied_text::{copied_text_of, copies_text, fix_copied_text, text_face_of};
use crate::subsystems::feng_shui::FengShuiVerdict;
use crate::subsystems::fuse::{FuseArgs, fuse};
use crate::subsystems::glitch::count_system_play;
use crate::targeting::target_aim;
use crate::targeting_point::{InterceptArgs, intercept_targeting, pay_targeting_discards};
use crate::triggers::{
    OWED_TO_TRAPS, SETTLE_PASS_CAP, SettleOptions, TriggerHolder, dispatch_pending, event_of_queued,
    run_queued_trigger, settle, trigger_holder_for, trigger_holders_with_hook,
};
use crate::wire::{
    CardCost, CardType, CounterKind, FengShuiOutcome, GameEvent, ManaSpentFor, PLAYER_IDS, Phase,
    PlagueSpend, PlayedFrom, PlayerId, PromptKind, RevealAt, Row, Selection, TargetAim, TargetDecl, Zone,
    opponent_of,
};
use crate::work::{begin_work_cascade, drain_work, drop_work, paused, paused_of, push_work};
use crate::zones::{
    PlaceOnFieldOptions, ZoneSlot, card_at, cease_to_exist, fresh_face_down_id, is_open, lands_face_down,
    live_or, place_on_field, place_standing_on_field, release_zone, remove_from_any_zone, reserve_zone,
};

/// Re-exported so the crate root's globs see one type.
pub use crate::play_choices::PlayAction;

// Private copies of others' helpers (fullsend rule 5)

fn snapshot(state: &GameState, instance_id: &str) -> Option<CardInstance> {
    find_instance(state, instance_id).cloned()
}

/// R7372001: a cast's X, at most `X_CEILING`.
fn set_x(state: &mut GameState, instance_id: &str, value: i32) {
    if let Some(card) = find_instance_mut(state, instance_id) {
        card.x = Some(value.min(X_CEILING));
    }
}

/// `set_x` for the half a Spell is cast on (R3554004).
fn set_half(state: &mut GameState, instance_id: &str, value: Half) {
    if let Some(card) = find_instance_mut(state, instance_id) {
        card.half = Some(value);
    }
}

fn parse_int(text: &str) -> Option<i32> {
    let trimmed = text.trim_start();
    let (negative, rest) = match trimmed.as_bytes().first() {
        Some(b'-') => (true, &trimmed[1..]),
        Some(b'+') => (false, &trimmed[1..]),
        _ => (false, trimmed),
    };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    let value: i64 = digits.parse().ok()?;
    let value = if negative { -value } else { value };
    i32::try_from(value).ok()
}

// The steps and the run record

/// §10.5's eight steps, with E1's announce between 3 and 4.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum PlayStepName {
    Validate,
    Pay,
    GiftedHook,
    // R70, R452: a cast's choices for the announce (E1), after step 3 settles their face (R214).
    CastChoices,
    Announce,
    Place,
    Resolve,
    Echo,
    Finish,
    Settle,
}

impl PlayStepName {
    /// The step's name in `Resume.step`.
    pub fn as_str(self) -> &'static str {
        match self {
            PlayStepName::Validate => "validate",
            PlayStepName::Pay => "pay",
            PlayStepName::GiftedHook => "giftedHook",
            PlayStepName::CastChoices => "castChoices",
            PlayStepName::Announce => "announce",
            PlayStepName::Place => "place",
            PlayStepName::Resolve => "resolve",
            PlayStepName::Echo => "echo",
            PlayStepName::Finish => "finish",
            PlayStepName::Settle => "settle",
        }
    }
}

/// The steps in `drive`'s order.
pub const PLAY_STEPS: &[PlayStepName] = &[
    PlayStepName::Validate,
    PlayStepName::Pay,
    PlayStepName::GiftedHook,
    PlayStepName::CastChoices,
    PlayStepName::Announce,
    PlayStepName::Place,
    PlayStepName::Resolve,
    PlayStepName::Echo,
    PlayStepName::Finish,
    PlayStepName::Settle,
];

fn step_index(step: PlayStepName) -> usize {
    PLAY_STEPS
        .iter()
        .position(|named| *named == step)
        .unwrap_or(PLAY_STEPS.len())
}

/// Step 5's parts, so a pause resumes at the next.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum ResolvePart {
    Quickstriker,
    ComboDraw,
    Script,
}

/// Step 5's parts, in order.
pub const RESOLVE_PARTS: &[ResolvePart] = &[
    ResolvePart::Quickstriker,
    ResolvePart::ComboDraw,
    ResolvePart::Script,
];

/// `resume.hook` of an owed play pipeline.
pub const PLAY_WORK_KIND: &str = "play";

/// The run record's key in `resume.data`.
pub(crate) const RUN_KEY: &str = "__play";

/// Which bucket an answer to this pipeline's prompt fills.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum Awaiting {
    EchoTarget,
    EchoMode,
    CastX,
    /// R3554004: choosing a slashed board's half.
    Half,
}

/// E11, R454: a play from its player's graveyard.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum PlaySource {
    Graveyard,
}

/// An Echo repeat's or cast's choices, answers so far.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct RepeatRecord {
    pub targets: Vec<Selection>,
    pub modes: Vec<String>,
    pub decl_at: usize,
    pub mode_at: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part_at: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exits_from: Option<u32>,
}

/// Absent is `None`, `null` is `Some(None)` (serde would read both as `None`).
fn present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

/// A play part-way through its steps, all JSON, so a pause survives a round trip and replay (§9.3, §10.1).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlayRun {
    pub instance_id: String,
    #[serde(default)]
    pub def_id: String,
    pub player: PlayerId,
    /// The mana paid (`cardPlayed`, §8 #64).
    #[serde(default)]
    pub cost_paid: i32,
    /// Where a permanent goes; null for a Spell (§10.5 step 4).
    #[serde(default)]
    pub zone: Option<ZoneSlot>,
    /// R3546003: a GIGA play's other zones, held with its anchor (R210).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub giga_zones: Option<Vec<ZoneSlot>>,
    #[serde(default)]
    pub targets: Vec<Selection>,
    #[serde(default)]
    pub modes: Vec<String>,
    #[serde(default)]
    pub tributes: Vec<String>,
    /// B5 E5, R450, R682: step 1's targeting cost, paid at step 2 whatever an interception did (Classic #33).
    #[serde(default)]
    pub targeting_owed: i32,
    /// Index into `PLAY_STEPS` of the next step.
    pub at: usize,
    /// Step 3's cursor: how many `onPlayHook` holders have run.
    #[serde(default)]
    pub hook_at: usize,
    /// Step 3's holders in R68's order, so a hook reshaping the board moves no cursor (R113).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook_ids: Option<Vec<String>>,
    /// Step 5's cursor into `RESOLVE_PARTS`.
    #[serde(default)]
    pub resolve_at: usize,
    /// Step 6: whether the repeat count is worked out yet.
    #[serde(default)]
    pub echo_queued: bool,
    /// Step 6's repeat: answers, `partAt` (#78's Combo draw can pause it), `exitsFrom` (R174, R81, R83).
    #[serde(default)]
    pub repeat: Option<RepeatRecord>,
    /// The open prompt's bucket.
    #[serde(default)]
    pub awaiting: Option<Awaiting>,
    /// R70, R81: a cast's own choices are in (R90).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cast_chosen: Option<bool>,
    /// R70: a cast, entered at step 3 for 0, placed by R64.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cast: Option<bool>,
    /// The face played with, set at step 4 for `cardResolved` (R34, R57).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    /// R214: Gifted Program's verdict, read at step 1 (past a step-2 Death, #22) or a cast's at 3 (R70).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gifted: Option<bool>,
    /// R983: Feng Shui's verdicts (Meditative #40), fixed at step 1 like `gifted`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feng_shui: Option<Vec<FengShuiVerdict>>,
    /// Step 4 placed the card; re-entered at its loop (§10.3, R17).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placed: Option<bool>,
    /// R90, R102: each declaration's `targets` count (`play_choices::DECLARATION_SLICES_KEY`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_slices: Option<Vec<usize>>,
    /// R174: departures at the choices' check (step 1, or a caster's, R70).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exits_from: Option<u32>,
    /// R174: departures at step 3's `hookIds`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hooks_from: Option<u32>,
    /// R174: departures at step 4; a Reborn body (R83) has no Cry (R1, R118), not in play at step 7 (R61).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placed_from: Option<u32>,
    /// R119: the field as the play (or cast, R70) began; a later arrival (step-2 Death, R210; recruit #98;
    /// summon #95; Reborn) or one dormant under a Stack (§3.2, R153) answers none of its events (#38 too).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standing: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standing_from: Option<u32>,
    /// R119: modifiers as the play began; one it installs answers neither it nor its Echo (§10.5 step 6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mods_before: Option<Vec<String>>,
    /// R360: step 2's Tribute took an opponent's unit (#55), read at step 4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enemy_tributed: Option<bool>,
    /// R226, §10.5 step 4, §10.1: the card left its hand (a cast, its resolving zone, R70) first: not played.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost: Option<bool>,
    // play pipeline B (E11, E12; R452–R454)
    /// E11, R454: from the graveyard under a permission (`graveyard_play.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<PlaySource>,
    /// E11, R454: the Plague Counters' part of `costPaid`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plague: Option<PlagueSpend>,
    /// R783013: a play by the card's own Flashback, spent at step 4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flashback: Option<bool>,
    /// E12, R452: a random cast.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub random: Option<bool>,
    /// E12, E39, R452: its target picks narrow to enemies when one is legal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_enemies: Option<bool>,
    /// R1850004: a cast targeting its caster's side alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub friends_only: Option<bool>,
    /// E12, R453: a cast Field Spell or (Field) Trap found no zone: played (R70, R138), resolving nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fizzled: Option<bool>,
    /// Mana before step 2 paid: `ctx.manaBeforePlay` (#22).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mana_before: Option<i32>,
    /// R453: a cast X card's chosen X, until set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cast_x: Option<i32>,
    /// R3554004: the half this Spell is cast on, until stamped (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub half: Option<Half>,
    /// R5482004: a both-halves cast's (`GameState.both_halves`) second half, still to run (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other_half: Option<Half>,
    // play pipeline A (E1, E5, Devil's Pact)
    /// B5 E1, R448: announced; the card waits in the resolving zone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub announced: Option<bool>,
    /// R448: a Counter canceled the play; only step 8 follows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub countered: Option<bool>,
    /// R449: step 3 replaced the card (#23); the new one chooses as a cast (R70), placed by R64.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced: Option<bool>,
    /// R10232002: what step 3 swaps a play made as `RevealAt::Replaced` for, fixed with the play; it lands in `zone`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replacement: Option<crate::play_rules::PlayReplacement>,
    /// R58: a cast-on-draw card's draw id, its `drawn` hold released once resolved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawn_as: Option<String>,
    /// R3920001: a deck cast (`deck_cast.rs`), as a cast on draw.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_deck: Option<bool>,
    /// R5865010: a Cast on Discard (`discard_cast.rs`), as a cast on draw.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_discard: Option<bool>,
    /// R5237005: `cardPlayed.fromHand`; only with a Felinors vs Humans card (`recursion_log::fvh_kept`, D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_hand: Option<crate::wire::HandPlace>,
    /// R1086: an Equip play's host (ME-EQUIP), read at step 1 (D14); R4834000: cleared if handed over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equip_host: Option<String>,
    // B5 E14 (Classic #57 Echo; R399, R546)
    /// A copier's Spell text, fixed at step 1 (null: none yet), written at the announce (`fix_copied_text`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub copied: Option<Option<PlayRecord>>,
    // Meditative (ME-TRIG)
    /// R822, R823: extra Cry runs (Meditative #10), absent with none (docs/meditative-set.md D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra_cries: Option<u32>,
    /// MD-B22, R946: an aimed cast's first pick, taken when legal (Meditative #98).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aim_at: Option<String>,
    // Meditative+ (issue #1180)
    /// R1180004 (Meditative+ #6 Bloodbloom): the health paid instead of mana, lost at step 2 (D9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health_price: Option<i32>,
    /// R1180004: the health price's Echo, queued at step 4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health_echo: Option<i32>,
    // Meditative+ (issue #1181)
    /// R1181002 (Meditative+ #22): a Garden embiggens it at step 3; never a cast (R545) or replacement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garden: Option<bool>,
}

/// Every cursor at rest, every option absent.
fn blank_run(instance_id: String, def_id: String, player: PlayerId) -> PlayRun {
    PlayRun {
        instance_id,
        def_id,
        player,
        cost_paid: 0,
        zone: None,
        giga_zones: None,
        targets: Vec::new(),
        modes: Vec::new(),
        tributes: Vec::new(),
        targeting_owed: 0,
        at: 0,
        hook_at: 0,
        hook_ids: None,
        resolve_at: 0,
        echo_queued: false,
        repeat: None,
        awaiting: None,
        cast_chosen: None,
        cast: None,
        radiant: None,
        gifted: None,
        feng_shui: None,
        placed: None,
        target_slices: None,
        exits_from: None,
        hooks_from: None,
        placed_from: None,
        standing: None,
        standing_from: None,
        mods_before: None,
        enemy_tributed: None,
        lost: None,
        source: None,
        plague: None,
        flashback: None,
        random: None,
        target_enemies: None,
        friends_only: None,
        fizzled: None,
        mana_before: None,
        cast_x: None,
        half: None,
        other_half: None,
        announced: None,
        countered: None,
        replaced: None,
        replacement: None,
        drawn_as: None,
        from_deck: None,
        from_discard: None,
        from_hand: None,
        copied: None,
        extra_cries: None,
        aim_at: None,
        equip_host: None,
        health_price: None,
        health_echo: None,
        garden: None,
    }
}

// The owed record

fn resume_for(run: &PlayRun, at: usize) -> Resume {
    let mut record = run.clone();
    record.at = at;
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert(
        RUN_KEY.to_string(),
        serde_json::to_value(&record).expect("a play run is plain JSON (§10.1)"),
    );
    Resume {
        def_id: run.def_id.clone(),
        hook: PLAY_WORK_KIND.to_string(),
        step: PLAY_STEPS
            .get(at)
            .map_or(PlayStepName::Settle.as_str(), |step| step.as_str())
            .to_string(),
        radiant: false,
        instance_id: Some(run.instance_id.clone()),
        data,
    }
}

/// Whether this continuation is an owed play pipeline.
pub fn is_play_resume(resume: &Resume) -> bool {
    resume.hook == PLAY_WORK_KIND
}

/// The run record a continuation carries, if ours.
pub fn run_of(resume: &Resume) -> Option<PlayRun> {
    let raw = resume.data.get(RUN_KEY)?;
    if !raw.is_object() {
        return None;
    }
    if !raw.get("instanceId").is_some_and(Value::is_string) || !raw.get("at").is_some_and(Value::is_number) {
        return None;
    }
    serde_json::from_value(raw.clone()).ok()
}

// Step 1 — validate (§10.5 step 1)

fn hand_card<'a>(state: &'a GameState, player: PlayerId, instance_id: &str) -> Option<&'a CardInstance> {
    state.players[player]
        .hand
        .iter()
        .find(|card| card.id == instance_id)
}

/// Where a play takes its card from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlayFrom {
    Hand,
    Graveyard,
}

/// E11, R454: the hand (Resources too, R2250000) or, by permission, the graveyard (`graveyard_play.rs`).
fn play_source_of(
    state: &GameState,
    player: PlayerId,
    instance_id: &str,
) -> Option<(CardInstance, PlayFrom)> {
    if let Some(in_hand) = hand_card(state, player, instance_id) {
        return Some((in_hand.clone(), PlayFrom::Hand));
    }
    let in_graveyard = state.players[player]
        .graveyard
        .iter()
        .find(|card| card.id == instance_id)?;
    if in_own_graveyard(state, player, in_graveyard) {
        Some((in_graveyard.clone(), PlayFrom::Graveyard))
    } else {
        None
    }
}

pub fn is_permanent(state: &GameState, card: &CardInstance) -> bool {
    card_type_of(state, card) != CardType::Spell
}

/// R119: what a play answers against.
struct PlayBegins {
    standing: Vec<String>,
    standing_from: u32,
    mods_before: Vec<String>,
}

/// §10.5 step 1: cost (`mana.rs`) and default zone (R64); choices are `play_choices.rs`'s (R90). X and
/// embiggen are stamped on the live instance before the cost is read (R65); a refusal leaves nothing only
/// because `reduce` throws its clone away (§9.3).
pub fn validate_play(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    action: &PlayAction,
) -> Result<PlayRun, EngineError> {
    let Some((card, from)) = play_source_of(sink.state, player, &action.instance_id) else {
        return Err(EngineError::new(format!(
            "no card {} in {}'s hand",
            action.instance_id, player
        )));
    };
    // R2533000: a tutorial-only seat plays, sets and casts no other card.
    if crate::state::barred_from_play(sink.state, player, &card) {
        return Err(EngineError::new(format!(
            "{player} plays only Training Grounds cards that are not Legendary or Mythic (R2533000), and {} is not one",
            card.def_id
        )));
    }
    // R454: Plague Counters pay only for a permitted graveyard play.
    if from != PlayFrom::Graveyard && action.plague.is_some() {
        return Err(EngineError::new(
            "only a play from your graveyard can spend Plague Counters",
        ));
    }

    // R1200: under a Mayor, or for a Spell a random-targets modifier or Jailbreaker (R4590001), targets are
    // drawn before payment (MD-E9); a face-down play (ME-ALTPLAY, R1044) draws none.
    let mut owned = action.clone();
    // R348: checked before R1200's draw reads the X-stamped face (S #99 multiplies by X); Plague's below.
    crate::play_choices::refuse_x(sink.state, player, &card, owned.x)?;
    // R1181002: a face-up play's embiggen (a face-down one's is the stamped card's, `why_face_down_refused`).
    if owned.face_down.is_none() {
        crate::play_choices::refuse_embiggen(sink.state, &card, owned.embiggen)?;
    }
    if crate::random_targets::play_targets_random(sink.state, player, &card) && owned.face_down.is_none() {
        let face = crate::play_choices::face_for_action(sink.state, player, &card, &owned);
        let given = owned.targets.clone().unwrap_or_default();
        let modes = owned.modes.clone().unwrap_or_default();
        let decls = crate::play_choices::declared_targets(sink.state, &face);
        let drawn = crate::play_choices::with_drawn_target_picks(
            sink.state,
            &mut *sink.rng,
            player,
            &face,
            &decls,
            &given,
            &modes,
        )?;
        owned.targets = Some(drawn);
    }
    let action: &PlayAction = &owned;
    why_choices_refused(sink.state, player, &card, action)?;

    // R7203032: stamped like a chosen X.
    let chooses = chooses_x(sink.state, &card) || crate::play_choices::chooses_tribute_x(sink.state, &card);
    // R5865400: a Heroic card's Mighty terms stamp it as an embiggen price does.
    let embiggens = matches!(
        def_of(Some(&*sink.state), &card.def_id).cost,
        CardCost::Embiggen { .. }
    ) || crate::heroic::has_mighty_terms(sink.state, &card);
    // R1563004: a one-price card on Garden's Radiant price carries it to §10.5 step 3 (`garden_step`).
    let garden_radiant =
        action.embiggen == Some(true) && crate::mana::garden_offers_radiant(sink.state, &card);
    // R783004, R783005: face-down form before the price; Radiant Paranoia's Echo is read on reveal (R1045).
    let face_down_stamp: Option<(RevealAt, i32, Option<i32>)> = action
        .face_down
        .filter(|way| *way != RevealAt::Replaced)
        .map(|reveal| (reveal, sink.state.turn, None));
    // R1848003: an X-cost card with X set plays for that X.
    let fixed_x = card.fixed_x.filter(|_| is_x_cost(sink.state, &card));
    if let Some(stamped) = find_instance_mut(sink.state, &card.id) {
        if chooses {
            stamped.x = Some(action.x.unwrap_or(0));
        } else if let Some(fixed) = fixed_x {
            stamped.x = Some(fixed);
        }
        if embiggens {
            stamped.embiggened = Some(action.embiggen == Some(true));
        } else if garden_radiant {
            stamped.embiggened = Some(true);
        }
        if let Some((reveal, turn, echo)) = face_down_stamp {
            stamped.set_as = Some(crate::state::SetAs {
                reveal,
                set_turn: turn,
                echo,
                revealing: None,
            });
        }
    }
    let card = live_or(sink.state, &card);
    let state: &GameState = sink.state;

    // R65, R454, R455: the price, the player's rules included.
    let cost = play_cost(state, &card);
    why_play_banned(state, player, &card, cost)?;
    if from == PlayFrom::Graveyard {
        why_graveyard_play_refused(state, player, &card, cost, action.plague.as_ref())?;
    // R1223: refused by the one affordability function, as `legal_actions` is.
    } else {
        // R979000: so reducer and view refuse alike.
        crate::credit::why_unaffordable(state, &card, cost)?;
    }

    // Unnamed: the leftmost free zone, or one its own Tribute empties (R391); none for R4665000's stackers.
    let tributes: Vec<String> = action.tributes.clone().unwrap_or_default();
    let mut zone: Option<ZoneSlot> = None;
    // R10232002: the replacement, and the backrow zone it lands in.
    let mut replacement = None;
    if action.face_down == Some(RevealAt::Replaced) {
        replacement = crate::play_rules::offered_replacement(state, player, &card);
        zone = action
            .zone
            .or_else(|| {
                crate::alt_play::face_down_zones(state, player, &card, RevealAt::Replaced)
                    .into_iter()
                    .next()
            })
            .map(|named| ZoneSlot {
                player,
                row: named.row,
                lane: named.lane,
            });
        if zone.is_none() {
            return Err(EngineError::new("no free zone"));
        }
    } else if is_permanent(state, &card) && crate::play_choices::needs_zone(state, &card) {
        zone = match &action.zone {
            None => default_zone_for(state, player, &card, &tributes),
            // R5238002: the placement giving the zone's side control (`zones::place_on_field`).
            Some(named) => Some(ZoneSlot {
                player: named.player.unwrap_or(player),
                row: named.row,
                lane: named.lane,
            }),
        };
        if zone.is_none() {
            return Err(EngineError::new("no free zone"));
        }
    }

    let modes: Vec<String> = action.modes.clone().unwrap_or_default();
    let declared: Vec<Selection> = action.targets.clone().unwrap_or_default();
    // R221, R90: each declaration's picks in offered order, whatever the listing; step 5's face (R214).
    let face = resolving_face(state, player, &card, cost);
    let targets = in_declared_order(state, player, &face, &declared, &modes, None);

    let mut run = blank_run(card.id.clone(), card.def_id.clone(), player);
    run.cost_paid = cost;
    // R1180004: `multiple` times this cost in health, plus its Echo.
    if let Some((multiple, echo)) = crate::mana::health_price_rule(state, &card) {
        run.health_price = Some(multiple.saturating_mul(cost.max(0)));
        run.health_echo = echo.filter(|echo| *echo > 0);
    }
    run.zone = zone;
    run.replacement = replacement;
    // R1086: an Equip play's host.
    if action.equip == Some(true) {
        run.equip_host = zone.and_then(|slot| equip_host_at(state, player, &slot, &tributes));
    }
    // B5 E5, R450, R682: before an interception moves any pick.
    run.targeting_owed = targeting_discards_required(state, player, &face, &targets, &modes, None);
    run.targets = targets;
    run.modes = modes;
    run.tributes = tributes;
    run.at = 1;
    run.gifted = Some(play_made_radiant(state, player, &card, cost, false));
    // R1181002: a Garden's embiggen, fixed like `gifted` (R214); R1563004: or a one-price Radiant price.
    run.garden = (crate::mana::garden_reaches(state, &card) || garden_radiant).then_some(true);
    // R983: Feng Shui's verdicts, fixed like `gifted` (R214).
    let fixed = crate::subsystems::feng_shui::verdicts(state, player, &card);
    run.feng_shui = (!fixed.is_empty()).then_some(fixed);
    run.target_slices = slices_for(state, player, &card, cost, &run.targets, &run.modes);
    run.exits_from = Some(exit_mark(state));
    let begins = play_begins(state, player);
    run.standing = Some(begins.standing);
    run.standing_from = Some(begins.standing_from);
    run.mods_before = Some(begins.mods_before);
    run.mana_before = Some(state.players[player].mana.current);
    // B5 E14, R546: a copier's copy is fixed with the check, and its choices.
    if copies_text(&card) {
        run.copied = Some(copied_text_of(state, &card));
    }
    if from == PlayFrom::Graveyard {
        run.source = Some(PlaySource::Graveyard);
        // R783013: a Flashback-only play spends it; read now, as a step-2 Tribute may end the permission.
        if crate::graveyard_play::spends_flashback(state, player, &card, cost, action.plague.as_ref()) {
            run.flashback = Some(true);
        }
    }
    if let Some(plague) = &action.plague {
        run.plague = Some(PlagueSpend {
            from: plague.from.clone(),
            tokens: plague.tokens,
        });
    }
    Ok(run)
}

/// R119: the board and modifiers as a play or cast begins.
fn play_begins(state: &GameState, player: PlayerId) -> PlayBegins {
    PlayBegins {
        standing: field_card_ids(state),
        standing_from: exit_mark(state),
        mods_before: state.players[player]
            .mods
            .iter()
            .map(|modifier| modifier.id.clone())
            .collect(),
    }
}

/// R90, R102: step 1's split for a fused Cry (`subsystems/fuse.rs`); step 5's face (R214).
fn slices_for(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    cost: i32,
    targets: &[Selection],
    modes: &[String],
) -> Option<Vec<usize>> {
    if !state.transient_defs.contains_key(&card.def_id) {
        return None;
    }
    let face = resolving_face(state, player, card, cost);
    Some(declaration_slices(state, player, &face, targets, modes))
}

// Step 2 — pay (§10.5 step 2)

/// §6.3 Tribute: judged at step 1 (#55, Sheep), the units die together, hooks in R68's order.
fn pay_tributes(sink: &mut EngineSink<'_>, run: &PlayRun) {
    if run.tributes.is_empty() {
        return;
    }
    let units: Vec<CardInstance> = run
        .tributes
        .iter()
        .filter_map(|id| find_instance(sink.state, id))
        .filter(|unit| matches!(unit.zone, Zone::Field { .. }))
        .cloned()
        .collect();
    sacrifice_together(sink, &units);
}

/// R360: whether the Tribute takes an opponent's unit, read before it dies.
fn tributes_an_enemy(state: &GameState, run: &PlayRun) -> bool {
    run.tributes.iter().any(|id| {
        find_instance(state, id)
            .is_some_and(|unit| matches!(unit.zone, Zone::Field { .. }) && unit.controller != run.player)
    })
}

/// Summoned for the opponent: #52's base face (§8) to their leftmost unit zone (R3837000, R64), a GIGA one to
/// their leftmost anchor with four open zones (R6383000), else stays (R3837001); #55's, tributing theirs, their
/// named lane, else leftmost (R360, R15); GIGA needs four zones (R4990000), Flying the unit row (R1081000).
fn handed_over_zone(state: &GameState, run: &PlayRun, card: &CardInstance) -> Option<ZoneSlot> {
    // R4265000: a Cloaked play is set in its own backrow, inert (§6.1 Cloaked), its reveal on its side.
    if card.set_as.is_some() {
        return None;
    }
    let zone = run.zone?;
    let flags = crate::scripts::flags_of(state, card);
    let opponent = opponent_of(run.player);
    // R6383000: a hand-over takes their leftmost fit at its size, never the named lane first (R3837000); with
    // none it stays where the play named (R3837001), its step-1 anchor still in `run.zone`.
    if flags.summon_for_opponent == Some(true) {
        return crate::giga::open_anchor(state, opponent, card, Row::Units);
    }
    if run.enemy_tributed != Some(true) || flags.enemy_tribute_hands_over != Some(true) {
        return None;
    }
    let same_lane = ZoneSlot {
        player: opponent,
        row: Row::Units,
        lane: zone.lane,
    };
    // R4990000: the named lane where it fits at its size, else the leftmost fit, else it stays (R360).
    let size = crate::giga::entry_size(state, card, Row::Units);
    if size.fits(same_lane, |slot| is_open(state, slot)) {
        Some(same_lane)
    } else {
        crate::giga::open_anchor(state, opponent, card, Row::Units)
    }
}

/// §10.5 step 2's next-spell discounts; none for X-cost (R65), and Professor Curvature's is next-turn (R48).
fn consume_used_discounts(sink: &mut EngineSink<'_>, run: &PlayRun, card: &CardInstance) {
    let card = live_or(sink.state, card);
    if is_x_cost(sink.state, &card) {
        return;
    }
    let type_ = crate::alt_play::priced_type_of(sink.state, &card);
    let mods = sink.state.players[run.player].mods.clone();
    for modifier in &mods {
        let ModifierKind::CostDiscount {
            only_type,
            once_per_turn,
            ..
        } = &modifier.kind
        else {
            continue;
        };
        // §2.2's Lunar Eclipse discount is spent on use AND expires at cleanup, no one expiry (`used`
        // survives cleanup for #79's `echoNextSpell`, R30): `oncePerTurn` spends it (§8 row 35).
        if modifier.expiry != ModifierExpiry::Used && *once_per_turn != Some(true) {
            continue;
        }
        if !modifier_is_live(sink.state, modifier) {
            continue;
        }
        if let Some(only) = only_type
            && *only != type_
        {
            continue;
        }
        remove_modifier(sink, run.player, &modifier.id);
    }
}

/// R1180004: a health-priced play spends every `HealthPrice`.
fn spend_health_prices(sink: &mut EngineSink<'_>, player: PlayerId) {
    let ids: Vec<String> = sink.state.players[player]
        .mods
        .iter()
        .filter(|modifier| matches!(modifier.kind, ModifierKind::HealthPrice { .. }))
        .map(|modifier| modifier.id.clone())
        .collect();
    for id in &ids {
        remove_modifier(sink, player, id);
    }
}

/// §6.2 Echo, R30: queued once: the card's, R30's grant (`queue_echo_repeats`), R1180004's health price's.
fn queue_play_echo(sink: &mut EngineSink<'_>, run: &PlayRun, card: &CardInstance) {
    queue_echo_repeats(sink, card, run.player);
    if let Some(echo) = run.health_echo {
        add_echo_repeats(sink, card, run.player, echo);
    }
}

fn pay_step(sink: &mut EngineSink<'_>, run: &mut PlayRun) {
    let Some(card) = snapshot(sink.state, &run.instance_id) else {
        return;
    };
    // R455: "until used" price rules, read before a Tribute changes the board.
    let spent_rules = cost_rules_spent_by(sink.state, &card);

    // R454: Plague Counters then mana, R1223 borrowing to the credit limit; R1180004: health-priced, none.
    let due = if run.health_price.is_some() {
        0
    } else {
        mana_due(run.cost_paid, run.plague.as_ref())
    };
    let before = sink.state.players[run.player].mana.current;
    let borrowed = crate::credit::pay_mana(sink.state, run.player, due);
    let changed = mana_event(run.player, &sink.state.players[run.player]);
    sink.events.push(changed);
    // MD-D26: for `manaSpent`.
    let taken = before - sink.state.players[run.player].mana.current + borrowed;
    push_mana_spent(sink, run.player, taken, ManaSpentFor::Play);
    if let Some(plague) = run.plague.clone()
        && let Some(holder) = snapshot(sink.state, &plague.from)
    {
        spend_plague_tokens(sink, &holder, plague.tokens);
    }
    // R1180004, R18: lost, not dealt (no Armor, cap or hit); a hero at 0 loses at the next check.
    if let Some(lost) = run.health_price {
        crate::damage::lose_health(sink, run.player, lost);
        spend_health_prices(sink, run.player);
    }
    // B5 E5, R450, R682: random hand cards, never the card or its picks, step 1's count (Classic #89).
    if run.targeting_owed > 0 {
        let keep = play_uses(&card, &run.targets);
        pay_targeting_discards(sink, run.player, run.targeting_owed, &keep);
    }
    // R5865400: a Mighty premium of the whole hand.
    if crate::heroic::mighty_discards_hand(sink.state, &card) {
        crate::heroic::pay_mighty_discard(sink, run.player, &play_uses(&card, &run.targets));
    }
    // R9131002
    if crate::heroic::mighty_discards_deck(sink.state, &card) {
        let pile = sink.state.players[run.player].library.clone();
        crate::effects::library::discard_from_library(sink, pile);
    }
    // R210: held to step 4 like a Reborn zone (R64): a tributed Death (#22, #86) lands cards by R64 and R15.
    if let Some(zone) = run.zone
        && !run.tributes.is_empty()
    {
        reserve_zone(sink.state, zone);
        // R3546003, R9762001: every other zone a GIGA or a wide Unit fills (R210).
        let size = crate::giga::entry_size(sink.state, &card, zone.row);
        if run.replacement.is_none()
            && size != crate::giga::Size::One
            && let Some(span) = size.slots(zone)
        {
            let rest: Vec<ZoneSlot> = span.into_iter().filter(|slot| *slot != zone).collect();
            for slot in &rest {
                reserve_zone(sink.state, *slot);
            }
            run.giga_zones = Some(rest);
        }
    }
    if tributes_an_enemy(sink.state, run) {
        run.enemy_tributed = Some(true);
    }
    pay_tributes(sink, run);
    consume_used_discounts(sink, run, &card);
    // R7767001: a Trace's text lasts until its card is played.
    crate::trace::end_trace_on_play(sink.state, &run.instance_id);
    for id in &spent_rules {
        remove_modifier(sink, run.player, id);
    }
}

// Step 3 — the Gifted Program hook (§10.5 step 3)

/// §10.5 step 3: #64 Gifted Program first (R213; step 1 needs the face, R214), then each `onPlayHook` in
/// R68's order, the cursor advancing first so a prompt reruns none.
fn gifted_hook_step(sink: &mut EngineSink<'_>, run: &mut PlayRun) {
    // R213: once, before the hooks; step 1 reads it too (R214).
    if run.hook_ids.is_none() {
        // R449: replace first, so the card played is made Radiant.
        replace_played_card(sink, run);
        // R983: Feng Shui judges it before Radiant.
        feng_shui_step(sink, run);
        gifted_program_step(sink, run);
        garden_step(sink, run);
        // R1845001: hidden Nerfs, after replacement, face set.
        crate::effects::hidden_nerfs::land_hidden_nerfs(sink, &run.instance_id);
        run.hook_ids = Some(
            trigger_holders_with_hook(sink.state, HookName::OnPlayHook, None)
                .into_iter()
                .map(|holder| holder.card.id.clone())
                .collect(),
        );
        run.hooks_from = Some(exit_mark(sink.state));
    }
    let ids = run.hook_ids.clone().unwrap_or_default();
    for at in run.hook_at..ids.len() {
        run.hook_at = at + 1;
        // Re-read: one an earlier hook moved runs nothing (R153, R174), nor one gone, Reborn or not (R83).
        let Some((holder_card, holder_controller)) =
            holder_with_on_play_hook(sink.state, ids.get(at).map(String::as_str), run.hooks_from)
                .map(|holder| (holder.card.clone(), holder.controller))
        else {
            continue;
        };
        let mut data: IndexMap<String, Value> = IndexMap::new();
        data.insert("playedId".to_string(), json!(run.instance_id));
        data.insert("playedBy".to_string(), json!(run.player));
        data.insert("costPaid".to_string(), json!(run.cost_paid));
        run_hook_resumable(
            sink,
            &holder_card,
            "onPlayHook",
            HookResumableOptions {
                controller: Some(holder_controller),
                targets: Some(vec![Selection::Instance {
                    instance_id: run.instance_id.clone(),
                }]),
                modes: None,
                data: Some(data),
                exits_from: None,
                parent: None,
            },
        );
        if paused(sink) {
            return;
        }
    }
}

/// The card's `onPlayHook` holder, or `None` if none or it left since `from` (R174).
fn holder_with_on_play_hook(state: &GameState, id: Option<&str>, from: Option<u32>) -> Option<TriggerHolder> {
    let card = find_instance(state, id?)?;
    if !matches!(card.zone, Zone::Field { .. }) {
        return None;
    }
    if let Some(from) = from
        && left_field_after(state, from, &card.id)
    {
        return None;
    }
    let holder = trigger_holder_for(state, card)?;
    if holder.script.on_play_hook.is_none() {
        None
    } else {
        Some(holder)
    }
}

/// R983, Meditative #40 Feng Shui: judged after R449's replacement, before Radiant (a cast off the board,
/// R70); a punished play takes Brittle (`effects/brittle.rs`).
fn feng_shui_step(sink: &mut EngineSink<'_>, run: &mut PlayRun) {
    let Some(card) = snapshot(sink.state, &run.instance_id) else {
        return;
    };
    let verdicts = match run.gifted {
        Some(_) => run.feng_shui.clone().unwrap_or_default(),
        None => crate::subsystems::feng_shui::verdicts(sink.state, run.player, &card),
    };
    if verdicts.is_empty() {
        return;
    }
    run.feng_shui = Some(verdicts.clone());
    for verdict in &verdicts {
        sink.events.push(GameEvent::FengShui {
            instance_id: card.id.clone(),
            source_id: verdict.source_id.clone(),
            player: run.player,
            outcome: verdict.outcome,
        });
    }
    if !verdicts
        .iter()
        .any(|verdict| verdict.outcome == FengShuiOutcome::Negative)
    {
        return;
    }
    let mut copy = card.clone();
    crate::brittle_count::give_brittle_count(sink.state, &mut copy, FENG_SHUI_BRITTLE);
    if let Some(live) = find_instance_mut(sink.state, &card.id) {
        live.brittle = copy.brittle;
    }
    sink.events.push(GameEvent::CounterChanged {
        instance_id: card.id.clone(),
        counter: CounterKind::Brittle,
        value: FENG_SHUI_BRITTLE,
        placed: None,
    });
}

/// §8 #64 Gifted Program: a static flag (`play_choices::gifted_makes_radiant`, R213; step 1 needs the face,
/// R214); §6.3's Make Radiant swaps stats and text on the next read (§5.2, R74).
fn gifted_program_step(sink: &mut EngineSink<'_>, run: &mut PlayRun) {
    // R2179002: a cast on draw is no card played.
    if cast_on_draw(run) {
        return;
    }
    let Some(card) = snapshot(sink.state, &run.instance_id) else {
        return;
    };
    let cast = run.cast == Some(true);
    let gifted = match run.gifted {
        Some(gifted) => gifted,
        // A cast, or a play whose card was replaced.
        None => play_made_radiant(sink.state, run.player, &card, run.cost_paid, cast),
    };
    // R831005: spends Prestige's "next card you play", Radiant or not, as `stamp_next_spell` does Forever&'s.
    let mods = sink.state.players[run.player].mods.clone();
    for modifier in &mods {
        if matches!(modifier.kind, ModifierKind::RadiantNextPlay) && modifier_is_live(sink.state, modifier) {
            remove_modifier(sink, run.player, &modifier.id);
        }
    }
    if !gifted {
        return;
    }
    // R9067000, R9994005: a Radiant card played face-up is no news; one set face-down is cued as below.
    if card.radiant
        && !cast
        && (radiant_plays(sink.state, run.player) || radiant_first_plays(sink.state, run.player))
        && !crate::catalog::TRAP_TYPES.contains(&card_type_of(sink.state, &card))
    {
        return;
    }
    // R177: reported even if already Radiant, or redacted events (R97, R33) would leak a trap's face.
    let event = {
        let Some(made) = find_instance_mut(sink.state, &card.id) else {
            return;
        };
        made.radiant = true;
        GameEvent::RadiantSet {
            instance_id: made.id.clone(),
            def_id: made.def_id.clone(),
            zone: made.zone.clone(),
        }
    };
    sink.events.push(event);
}

/// Classic #23 Devil's Pact, R449: each live `replacePlays` modifier, in creation order, swaps the card for a
/// new one in the resolving zone that chooses as a cast (R70); the old ceases, paid (R35, R454); then R7772005.
fn replace_played_card(sink: &mut EngineSink<'_>, run: &mut PlayRun) {
    let mods = sink.state.players[run.player].mods.clone();
    for modifier in &mods {
        let ModifierKind::ReplacePlays { def_id, radiant } = &modifier.kind else {
            continue;
        };
        if !modifier_is_live(sink.state, modifier) {
            continue;
        }
        if !swap_played_card(sink, run, def_id, *radiant, &[]) {
            return;
        }
    }
    let Some(played) = snapshot(sink.state, &run.instance_id) else {
        return;
    };
    if let Some(replacement) = run.replacement.clone() {
        let radiant = replacement.radiant == Some(true);
        swap_played_card(sink, run, &replacement.def_id, radiant, &replacement.keywords);
        return;
    }
    let replacements =
        crate::play_rules::play_replacements_for(sink.state, run.player, &played, run.cast == Some(true));
    for replacement in replacements {
        let radiant = replacement.radiant == Some(true);
        if !swap_played_card(sink, run, &replacement.def_id, radiant, &replacement.keywords) {
            return;
        }
    }
}

/// R449: swap the played card; `false` when it is gone (R226).
fn swap_played_card(
    sink: &mut EngineSink<'_>,
    run: &mut PlayRun,
    def_id: &str,
    radiant: bool,
    keywords: &[crate::wire::Keyword],
) -> bool {
    let Some(old) = snapshot(sink.state, &run.instance_id) else {
        return false;
    };
    if old.def_id == def_id && old.radiant == radiant {
        return true;
    }
    // R226: one out of hand (or resolving zone) is not played; R454: a graveyard one is replaced there.
    let zone = old.zone.clone();
    if run.source == Some(PlaySource::Graveyard) {
        if !in_own_graveyard(sink.state, run.player, &old) {
            return false;
        }
    } else {
        match zone {
            Zone::Hand { player } => {
                if player != run.player {
                    return false;
                }
            }
            Zone::Resolving { .. } => {}
            _ => return false,
        }
    }
    // R177: one replaced in a hand was never public.
    let hidden_from: Vec<PlayerId> = match zone {
        Zone::Hand { player } => vec![opponent_of(player)],
        _ => Vec::new(),
    };

    let mut fresh = new_instance(
        &mut *sink.state,
        def_id,
        run.player,
        Zone::Resolving { player: run.player },
    );
    fresh.radiant = radiant;
    fresh.granted_keywords.extend(keywords.iter().cloned());
    cease_to_exist(sink.state, &mut old.clone());
    sink.state.players[run.player].resolving.push(fresh.clone());
    sink.events.push(GameEvent::Transformed {
        instance_id: old.id.clone(),
        from_def_id: old.def_id.clone(),
        to_def_id: fresh.def_id.clone(),
        new_instance_id: fresh.id.clone(),
        hidden_from: if hidden_from.is_empty() {
            None
        } else {
            Some(hidden_from)
        },
        creator: None,
    });

    run.instance_id = fresh.id.clone();
    run.def_id = fresh.def_id.clone();
    run.targets = Vec::new();
    run.modes = Vec::new();
    run.replaced = Some(true);
    // R454: from the resolving zone now.
    run.source = None;
    run.target_slices = None;
    run.cast_chosen = None;
    // R214: Radiance read for the new card.
    run.gifted = None;
    // R983: likewise Feng Shui.
    run.feng_shui = None;
    // R1181002: the Garden reached the old card.
    run.garden = None;
    true
}

/// R1181002: step 1's Garden stamps Embiggened before the hooks and announce; a card gone is not played
/// (R226). R1563004: a one-price card's Radiant-price stamp comes off (`gifted` made it Radiant).
fn garden_step(sink: &mut EngineSink<'_>, run: &PlayRun) {
    if run.garden != Some(true) {
        return;
    }
    let Some(card) = snapshot(sink.state, &run.instance_id) else {
        return;
    };
    let playing = match run.source {
        Some(PlaySource::Graveyard) => in_own_graveyard(sink.state, run.player, &card),
        None => card.zone == (Zone::Hand { player: run.player }),
    };
    let embiggen_card = crate::play_choices::has_embiggen_price(sink.state, &card);
    if playing && let Some(live) = find_instance_mut(sink.state, &card.id) {
        live.embiggened = embiggen_card.then_some(true);
    }
}

// The announce (B5 E1, R448): between §10.5 steps 3 and 4

/// B5 E1: a card by id, a hero as `hero-<player>`.
fn announced_targets(targets: &[Selection]) -> Vec<String> {
    targets
        .iter()
        .filter_map(|selection| match selection {
            Selection::Instance { instance_id } => Some(instance_id.clone()),
            Selection::Hero { player } => Some(format!("hero-{player}")),
            _ => None,
        })
        .collect()
}

/// The announced zone: step 1's, or R64's now for a cast or replacement (step 4 rereads it).
fn announced_zone(state: &GameState, run: &PlayRun, card: &CardInstance) -> Option<ZoneSlot> {
    if run.replacement.is_some() || (run.cast != Some(true) && run.replaced != Some(true)) {
        return run.zone;
    }
    // R449: read as step 4 lands it, step 2's held zones released (`place_card`).
    let held: Vec<ZoneSlot> = run
        .zone
        .into_iter()
        .chain(run.giga_zones.iter().flatten().copied())
        .collect();
    if held.is_empty() {
        return cast_zone(state, run.player, card);
    }
    let mut landing = state.clone();
    for slot in held {
        release_zone(&mut landing, slot);
    }
    cast_zone(&landing, run.player, card)
}

/// R70, R64, R3546000: where a cast or replacing card lands, read by its announce and its landing (R5966000).
fn cast_zone(state: &GameState, player: PlayerId, card: &CardInstance) -> Option<ZoneSlot> {
    let row = match card_type_of(state, card) {
        CardType::Spell => return None,
        CardType::Unit => Row::Units,
        _ => Row::Backrow,
    };
    crate::giga::open_anchor(state, player, card, row)
}

/// R4665000: a stacker's zone: its first target's while that tops it (§3.2).
fn stack_target_zone(state: &GameState, run: &PlayRun) -> Option<ZoneSlot> {
    let target = standing_targets(run)
        .into_iter()
        .find_map(|selection| match selection {
            Selection::Instance { instance_id } => Some(instance_id),
            _ => None,
        })?;
    let named = find_instance(state, &target)?;
    let slot = crate::zones::slot_of(state, named)?;
    card_at(state, slot)
        .is_some_and(|top| top.id == named.id)
        .then_some(slot)
}

/// R448: to the resolving zone from hand (or graveyard, R454), `cardAnnounced` out as `cardPlayed` would be
/// (face-down: zone only, `view_for`); false if it left (R226).
fn announce_play(sink: &mut EngineSink<'_>, run: &PlayRun) -> bool {
    let Some(mut card) = snapshot(sink.state, &run.instance_id) else {
        return false;
    };
    if run.cast == Some(true) || run.replaced == Some(true) {
        if !matches!(card.zone, Zone::Resolving { .. }) {
            return false;
        }
    } else {
        // E11, R454: hand, or permitted graveyard.
        if !take_from_play_source(sink.state, run, &mut card) {
            return false;
        }
        card.zone = Zone::Resolving { player: run.player };
        sink.state.players[run.player].resolving.push(card.clone());
        // B5 E14, R546: the copy step 1 checked against.
        if let Some(copied) = &run.copied {
            fix_copied_text(sink.state, &card.id, Some(copied.clone()));
            card = live_or(sink.state, &card);
        }
    }

    let type_ = card_type_of(sink.state, &card);
    let face_down = crate::catalog::TRAP_TYPES.contains(&type_);
    begin_announce(
        sink.state,
        AnnounceRecord {
            instance_id: card.id.clone(),
            player: run.player,
            face_down: if face_down { Some(true) } else { None },
            countered: None,
        },
    );
    let zone = announced_zone(sink.state, run, &card);
    sink.events.push(GameEvent::CardAnnounced {
        player: run.player,
        instance_id: card.id.clone(),
        def_id: card.def_id.clone(),
        card_type: type_,
        cost_paid: run.cost_paid,
        targets: announced_targets(&run.targets),
        row: zone.map(|zone| zone.row),
        lane: zone.map(|zone| zone.lane),
        face_down: if face_down { Some(true) } else { None },
    });
    true
}

/// Whether a queued trigger answers this announce (not an owed trap dispatch).
fn answers_announce(entry: &QueuedTrigger, instance_id: &str) -> bool {
    if entry.hook == OWED_TO_TRAPS {
        return false;
    }
    matches!(
        event_of_queued(entry),
        Some(GameEvent::CardAnnounced { instance_id: announced, .. }) if announced == instance_id
    )
}

/// B5 E1, R448: traps respond (`dispatch_pending`), then the other triggers it woke in order (R68), each
/// checked (R59); others wait (R70, R117). A Counter leaves them no card (`is_announce_live`,
/// `traps::standing_event`).
fn run_announce_window(sink: &mut EngineSink<'_>, run: &PlayRun) {
    for pass in 0..SETTLE_PASS_CAP {
        // R3925000: the loop cap closes the window.
        if crate::loop_cap::halted(sink, pass) {
            crate::loop_cap::offer_nothing(sink);
            return;
        }
        dispatch_pending(sink);
        if paused(sink) {
            return;
        }
        let Some(at) = sink
            .state
            .trigger_queue
            .iter()
            .position(|entry| answers_announce(entry, &run.instance_id))
        else {
            return;
        };
        let entry = sink.state.trigger_queue.remove(at);
        if !is_announce_live(sink.state, &run.instance_id) {
            continue;
        }
        run_queued_trigger(sink, &entry);
        if paused(sink) {
            return;
        }
        state_check(sink);
        if paused(sink) {
            return;
        }
    }
    panic!("the announce window did not close in {SETTLE_PASS_CAP} passes (§10.3)");
}

/// B5 E1, R448: a cast's (or R449 replacement's) choices first (R70, R90); a paused window re-enters
/// (`PlayRun.announced`) after the owed check (R59); then a countered play stops, a card gone is lost (R226).
fn announce_step(sink: &mut EngineSink<'_>, run: &mut PlayRun) {
    if run.announced != Some(true) {
        if (run.cast == Some(true) || run.replaced == Some(true))
            && !cast_choices_made(sink, run, PlayStepName::Announce)
        {
            return;
        }
        // R5237005: noted only with a Felinors vs Humans card (`fvh_kept`), so other games hash as before.
        if run.cast != Some(true)
            && run.replaced != Some(true)
            && run.source.is_none()
            && crate::recursion_log::fvh_kept(sink.state)
        {
            run.from_hand = crate::query::hand_place_of(sink.state, run.player, &run.instance_id);
        }
        if !announce_play(sink, run) {
            run.lost = Some(true);
            return;
        }
        run.announced = Some(true);
    } else {
        state_check(sink);
        if paused(sink) {
            return;
        }
    }
    run_announce_window(sink, run);
    if paused(sink) {
        return;
    }
    let record = end_announce(sink.state, &run.instance_id);
    if record.is_some_and(|record| record.countered == Some(true)) {
        run.countered = Some(true);
        return;
    }
    let resolving = find_instance(sink.state, &run.instance_id)
        .is_some_and(|card| matches!(card.zone, Zone::Resolving { .. }));
    if !resolving {
        run.lost = Some(true);
    }
}

// Step 4 — move the card and announce the play (§10.5 step 4)

/// R1870000: a card's carried win (`effects::WIN_ON_PLAY_KEY`) to its player's won flag, naming its maker.
fn claim_win_on_play(sink: &mut EngineSink<'_>, player: PlayerId, instance_id: &str) {
    let Some(card) = find_instance_mut(sink.state, instance_id) else {
        return;
    };
    if card.memory.shift_remove(crate::effects::WIN_ON_PLAY_KEY) != Some(Value::Bool(true)) {
        return;
    }
    let played = card.def_id.clone();
    let fresh = sink.state.players[player].won_by_effect != Some(true);
    sink.state.players[player].won_by_effect = Some(true);
    if fresh {
        let giver = sink
            .state
            .makers
            .get(instance_id)
            .map_or(played, |made| made.card.clone());
        crate::win_conditions::record_win_card(
            sink.state,
            crate::win_conditions::ClaimKey::WonByEffect(player),
            Some(giver),
        );
    }
}

/// R2179002: §2.4's cast on draw (`PlayRun.drawn_as`), R3920001's deck cast (`PlayRun.from_deck`) or
/// R5865010's Cast on Discard (`PlayRun.from_discard`): no play.
pub(crate) fn cast_on_draw(run: &PlayRun) -> bool {
    run.drawn_as.is_some() || run.from_deck == Some(true) || run.from_discard == Some(true)
}

fn played_events(sink: &mut EngineSink<'_>, run: &PlayRun, card: &CardInstance, former_id: Option<String>) {
    // R119: what arrived during the play (a step-2 Death) doesn't answer it, here as at step 7.
    let arrived = arrived_during(sink.state, run);
    let arrivals = if arrived.is_empty() {
        None
    } else {
        Some(arrived.clone())
    };
    // R174, R212: the announce's stays, for a response handed the pair later.
    let exits_from = exit_mark(sink.state);
    // I32: what the `cardPlayed` does not say, for the fuzz monitor (R70, R5865401).
    #[cfg(feature = "testkit")]
    crate::testkit::seams::record_play_facts(sink, card, run.cast == Some(true));
    // R8517000: its Cry and Echo runs answer it.
    let played_at = sink.events.len();
    crate::causes::note_played(sink, &card.id, played_at);
    sink.events.push(GameEvent::CardPlayed {
        player: run.player,
        instance_id: card.id.clone(),
        def_id: card.def_id.clone(),
        cost_paid: run.cost_paid,
        x: card.x,
        embiggened: card.embiggened,
        // R4672000: one entry per declaration (`play_choices::refuse_modes`, R81).
        modes: (!run.modes.is_empty()).then(|| run.modes.clone()),
        former_id: former_id.clone(),
        // R454: public, for the client's animation.
        from: run.source.map(|PlaySource::Graveyard| PlayedFrom::Graveyard),
        arrived_during: arrivals.clone(),
        exits_from: Some(exits_from),
        on_draw: cast_on_draw(run).then_some(true),
        // R5237005: the hand place.
        from_hand: run.from_hand,
        // R7600000: a played Smoothie's Fruits are public.
        runs: crate::subsystems::unit_text::gained_parts(sink.state, card),
    });
    // R2250001: a Resource pays its Credits; not on a cast.
    if run.cast != Some(true) {
        crate::resources::pay_resource_credits(sink, run.player, card);
    }
    if let Some(zone) = run.zone {
        sink.events.push(GameEvent::Summoned {
            // The player's, unless R360 hands it over.
            player: zone.player,
            instance_id: card.id.clone(),
            def_id: card.def_id.clone(),
            row: zone.row,
            lane: zone.lane,
            former_id,
            source_id: None,
            arrived_during: arrivals,
            exits_from: Some(exits_from),
            creator: None,
            via: None,
        });
    }
}

/// §10.5 step 4: move, `cardPlayed`, count (R55); the loop resolves Sheepish before the Cry (R17), holding
/// the check (§4.5, `SettleOptions.holdCheck`) so a 0-health card reaches its Cry (R118).
fn place_step(sink: &mut EngineSink<'_>, run: &mut PlayRun) {
    // On re-entry the owed check comes first (§4.5, R59), before the Cry counts the board (R118, R113).
    let resumed = run.placed == Some(true);
    if !resumed {
        // R70, R90: casts choose at `cast_choices_step`; a run owed from before that step chooses here.
        if run.cast == Some(true) && !cast_choices_made(sink, run, PlayStepName::CastChoices) {
            return;
        }
        run.placed = Some(true);
        if !place_card(sink, run) {
            run.lost = Some(true);
        }
        land_frozen(sink, &run.instance_id);
    }
    // R17's step-4 window, holding §4.5's check (R118); an asking trap pauses with events owed
    // (`triggers::OWED_TO_TRAPS`), resolves first (§10.3) and returns here: Sheepish precedes the Cry.
    if run.cast != Some(true) {
        settle(
            sink,
            SettleOptions {
                hold_check: Some(!resumed),
            },
        );
        return;
    }
    // R70: a cast's step 4 is a window in its caster's loop (§2.4's draw, #95): only traps fire
    // (`dispatch_pending`), the rest wait (R117); after a trap's question the owed check first (R59).
    if resumed {
        state_check(sink);
        if paused(sink) {
            return;
        }
    }
    dispatch_pending(sink);
}

fn land_frozen(sink: &mut EngineSink<'_>, id: &str) {
    let marked = find_instance(sink.state, id).is_some_and(|card| {
        card.zone.z() == crate::wire::ZoneName::Field
            && card.memory.get(crate::effects::FREEZE_ON_LANDING) == Some(&serde_json::Value::Bool(true))
    });
    if !marked {
        return;
    }
    if let Some(live) = find_instance_mut(sink.state, id) {
        live.memory.shift_remove(crate::effects::FREEZE_ON_LANDING);
    }
    // The mark names no player to count this Freeze for (R7759003).
    let _ = crate::freeze::freeze_unit(sink, id);
}

/// Every card acting on the field: Stack pile tops and the backrow; one dormant under a pile is off it (§3.2,
/// R13, R153), arriving for R119 like a Reborn body if it resumes mid-play.
fn field_card_ids(state: &GameState) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for player in PLAYER_IDS {
        let side = &state.players[player];
        for pile in &side.units {
            if let Some(top) = pile.as_ref().and_then(|pile| pile.first()) {
                out.push(top.id.clone());
            }
        }
        for card in side.backrow.iter().flatten() {
            out.push(card.id.clone());
        }
        // R446: carried Units too.
        for card in side.carried.iter().flatten().flatten() {
            out.push(card.id.clone());
        }
    }
    out
}

/// R119: permanents new since the play began (Reborn too, R83); the played card: `traps::is_own_arrival`.
fn arrived_during(state: &GameState, run: &PlayRun) -> Vec<String> {
    let Some(standing) = run.standing.as_ref() else {
        return Vec::new();
    };
    let standing: IndexSet<&String> = standing.iter().collect();
    let from = run.standing_from;
    field_card_ids(state)
        .into_iter()
        .filter(|id| {
            *id != run.instance_id
                && (!standing.contains(id) || from.is_some_and(|from| left_field_after(state, from, id)))
        })
        .collect()
}

/// Step 4's placement and announcement, once; false when the card is gone (`PlayRun.lost`).
fn place_card(sink: &mut EngineSink<'_>, run: &mut PlayRun) -> bool {
    // R210: step 2's held zone is released.
    if let Some(zone) = run.zone {
        release_zone(sink.state, zone);
    }
    // R3546003: and a GIGA's other three.
    if let Some(zones) = run.giga_zones.take() {
        for slot in zones {
            release_zone(sink.state, slot);
        }
    }
    let Some(mut card) = snapshot(sink.state, &run.instance_id) else {
        return false;
    };

    // R448, R70, R226: a card gone from the resolving zone stays where it went (§10.1), unplayed: pulling it
    // back would undo a final §6.3 move. `move_to_zone` would reset it (R78).
    if !matches!(card.zone, Zone::Resolving { .. }) {
        return false;
    }
    remove_from_any_zone(sink.state, &mut card);
    if run.cast == Some(true) || (run.replaced == Some(true) && run.replacement.is_none()) {
        // R70, R449.
        run.zone = cast_zone(sink.state, run.player, &card);
    } else {
        // R360: #55's base face, paid with their unit, lands in their zone and control (`place_on_field`),
        // still this player's play (§3.2); R4834000: an Equip play then fuses nothing (`fuse_equip`).
        if let Some(theirs) = handed_over_zone(sink.state, run, &card) {
            run.zone = Some(theirs);
            run.equip_host = None;
        }
        // R4665000: a stacker (S #9) takes its target's zone, either side's, else goes to graveyard (R138).
        if crate::play_choices::stacks_on_target(sink.state, &card) {
            run.zone = stack_target_zone(sink.state, run);
        }
    }

    // R227: a set (Field) Trap gets a fresh id unlinkable to its public one (R177); events name `formerId`.
    let mut former_id: Option<String> = None;
    if let Some(zone) = run.zone
        && lands_face_down(sink.state, &card, zone.row)
    {
        former_id = Some(fresh_face_down_id(sink.state, &mut card));
        run.instance_id = card.id.clone();
        // MD-D28, R1125: the judgement follows the fresh id.
        if sink
            .state
            .play_judgement
            .as_ref()
            .is_some_and(|judgement| Some(&judgement.instance_id) == former_id.as_ref())
            && let Some(judgement) = sink.state.play_judgement.as_mut()
        {
            judgement.instance_id = card.id.clone();
        }
    }

    // §3.2/§6.2 Stack: a Stack card builds the pile (R13); others need the zone empty, which R210 keeps, so a
    // refusal is a broken invariant, the card graveyarded at step 7 as R138's (§10.1).
    let base = if run.cast != Some(true) {
        run.zone
            .as_ref()
            .filter(|zone| crate::zones::stack_base_at(sink.state, run.player, zone))
            .and_then(|zone| card_at(sink.state, *zone).cloned())
    } else {
        None
    };
    let landing_buffs = base.as_ref().and_then(|b| {
        crate::scripts::flags_of(sink.state, b)
            .stack_base_buffs
            .map(|n| crate::params::declared_or(sink.state, b, "buffs", n))
    });
    // R7770003: and the damage the base deals the Unit as it lands.
    let landing_damage = base.as_ref().and_then(|b| {
        crate::scripts::flags_of(sink.state, b)
            .stack_base_damage
            .map(|n| crate::params::declared_or(sink.state, b, "damage", n))
    });

    // R1852007: a Dormant Starship under it, read first.
    let onto_starship = run
        .zone
        .and_then(|zone| card_at(sink.state, zone))
        .is_some_and(crate::starship::exiles_stacked_play);
    let placed = match run.zone {
        Some(zone) => {
            // R1086: an Equip play stacks atop its host, R4665000's atop its target.
            let stack = plays_on_stack(sink.state, &card)
                || base.is_some()
                || run.equip_host.is_some()
                || crate::play_choices::stacks_on_target(sink.state, &card);
            let options = PlaceOnFieldOptions { stack: Some(stack) };
            if zone.row == Row::Backrow {
                // R1081000: vetted Flexible (R3543000) in hand or carried (`play_choices::flies`), it stands.
                place_standing_on_field(sink.state, &mut card, zone, options)
            } else {
                place_on_field(sink.state, &mut card, zone, options)
            }
        }
        None => false,
    };
    if placed {
        // R4665000: on a unit zone it lies there, no Unit.
        if crate::play_choices::stacks_on_target(sink.state, &card) {
            crate::zones::lie_down(sink.state, &card.id);
        }
        let turn = sink.state.turn;
        if let Some(on_field) = find_instance_mut(sink.state, &card.id) {
            on_field.summoned_turn = Some(turn);
        }
        run.placed_from = Some(exit_mark(sink.state));
    } else {
        run.zone = None;
        card.zone = Zone::Resolving { player: run.player };
        sink.state.players[run.player].resolving.push(card.clone());
    }
    let card = live_or(sink.state, &card);
    // R453: a zoneless cast (Field) Spell or Trap fizzles; a cast permanent drops Classic #56's Spell rider.
    if run.cast == Some(true) {
        settle_cast_placement(sink.state, run, &card);
    }

    // R119: a run owed from before the marks reads the announce's board.
    if run.standing.is_none() {
        run.standing = Some(field_card_ids(sink.state));
        run.standing_from = Some(exit_mark(sink.state));
    }

    // R2179002: a cast on draw counts as no play.
    if !cast_on_draw(run) {
        {
            let in_the_end = sink.state.phase == Phase::End;
            let side = &mut sink.state.players[run.player];
            // R3800003: the end's first play notes the plays before it (unset otherwise: hash kept, R767000).
            if in_the_end && side.turn_log.played_before_end.is_none() {
                side.turn_log.played_before_end = i32::try_from(side.turn_log.played_ids.len()).ok();
            }
            side.turn_log.played_ids.push(card.id.clone());
            side.turn_log.cards_played += 1;
            // R213: what was paid, for the next Gifted Program check (R56, R70).
            let mut costs = side.turn_log.costs_paid.clone().unwrap_or_default();
            costs.push(run.cost_paid);
            side.turn_log.costs_paid = Some(costs);
        }
        // R9663070: and for the game's different Costs.
        crate::play_counts::record_played_cost(sink.state, run.player, run.cost_paid);
        sink.state.counters.played += 1;
        // R429: its own play count.
        crate::times_played::count_play(sink.state, &card);
    }
    let card = live_or(sink.state, &card);
    // R673: a "… in the System" card by either player raises the Glitch odds.
    if run.cast != Some(true) {
        count_system_play(sink.state, &card);
    }
    run.radiant = Some(card.radiant);
    // B5 E4, R451: per-turn types, per-game tags, "last" records.
    if !cast_on_draw(run) {
        record_play(sink.state, run.player, &card);
        // R7619003: a play from a hand, paid in mana, logs its discount.
        if run.cast != Some(true) && run.health_price.is_none() {
            crate::play_counts::record_discount(sink.state, run.player, &card, run.cost_paid);
        }
    }
    // R5865401: a play, not a cast, may open a letters Mighty.
    if run.cast != Some(true) && !cast_on_draw(run) {
        let face_down = card.set_as.is_some() || former_id.is_some();
        crate::heroic::note_play(sink.state, run.player, &card, face_down);
    }
    // R3548001: the live Woozy stamp, read before its own Woozy counts.
    if let Some(stamp) = crate::woozy::stamp_for(sink.state, run.player)
        && let Some(live) = crate::state::find_instance_mut(sink.state, &card.id)
    {
        live.woozy = Some(stamp);
    }
    // R3548000: its Woozy X raises the counter.
    crate::woozy::add_on_play(sink, run.player, &card);

    played_events(sink, run, &card, former_id);
    // R1870000: a card carrying the win wins as played, cast too (R70), after a hero at 0 loses (R850).
    claim_win_on_play(sink, run.player, &card.id);
    // R1852007: a Stack card onto a Dormant Starship counts, then is exiled unresolved (Cry lost, R17).
    if placed && onto_starship {
        if let Some(on_top) = find_instance(sink.state, &card.id).cloned() {
            crate::zones::exile_to_pile(sink, on_top);
        }
        run.echo_queued = true;
        return true;
    }
    // R783010: a Crater Unit Locks its zone before its Cry.
    crate::crater::lock_on_arrival(sink, &card.id);
    // R7770008: a tripwire across its row Locks the zone it was played into.
    if placed && run.cast != Some(true) {
        crate::effects::lanes::trip_on_play(sink, run.player, &card.id);
    }
    if placed
        && let Some(times) = landing_buffs
        && times > 0
    {
        let mut ctx = crate::resolve::make_context(
            sink,
            base.as_ref(),
            crate::resolve::HookOptions {
                controller: Some(run.player),
                ..Default::default()
            },
        );
        crate::resolve::apply_effects(
            &[crate::effects::upgrade(crate::effects::TuneArgs {
                instance_id: Some(card.id.clone()),
                times: Some(times),
                ..Default::default()
            })],
            &mut ctx,
        );
    }
    // R7770003: the base's damage, after its Buffs, before the Cry; a Unit it kills dies at the next check.
    if placed
        && let Some(amount) = landing_damage
        && amount > 0
    {
        let mut ctx = crate::resolve::make_context(
            sink,
            base.as_ref(),
            crate::resolve::HookOptions {
                controller: Some(run.player),
                ..Default::default()
            },
        );
        crate::resolve::apply_effects(
            &[crate::effects::damage(crate::effects::DamageEffectArgs {
                to: crate::effects::TargetSpec::Instance {
                    instance_id: card.id.clone(),
                },
                amount,
                flags: crate::effects::DamageFlagArgs::default(),
            })],
            &mut ctx,
        );
    }
    let card = live_or(sink.state, &card);
    // B3.1 rule 4 (R383): Animated Field Spells, and "Animated on your turn" on its turn, animate on entry.
    animate_on_entry(sink, &card);
    // §6.2 Echo, R30: granted as played, not at step 6 after the text (#87's Twinspell swap would take none).
    run.echo_queued = true;
    let card = live_or(sink.state, &card);
    queue_play_echo(sink, run, &card);
    // E39 (Classic+ #14): "the next Spell you play gains …" as played, like Echo (R178).
    let card = live_or(sink.state, &card);
    stamp_next_spell(sink, &card, run.player);
    // R1848002: so is Poisonous for the next Spell.
    let card = live_or(sink.state, &card);
    give_next_spell_keywords(sink, &card, run.player);
    // R5865301: the next face-up card from hand takes Lucky.
    let card = live_or(sink.state, &card);
    give_next_card_lucky(sink, &card, run.player, run.cast == Some(true));
    // R4590001: random-drawn targets spend one modifier.
    let card = live_or(sink.state, &card);
    spend_random_targets_next_spell(sink, &card, run.player, run.cast == Some(true));
    true
}

/// R4590001 (IA #130 Prompt Injection): spend one `RandomTargetsNextSpell` for a face-up Spell's random-drawn
/// targets; not a cast (R70), face-down set (R783005) or countered play (R90).
fn spend_random_targets_next_spell(
    sink: &mut EngineSink<'_>,
    card: &CardInstance,
    player: PlayerId,
    cast: bool,
) {
    if cast {
        return;
    }
    if card_type_of(sink.state, card) != CardType::Spell || card.set_as.is_some() {
        return;
    }
    let id = sink.state.players[player]
        .mods
        .iter()
        .find(|modifier| {
            matches!(modifier.kind, ModifierKind::RandomTargetsNextSpell)
                && modifier_is_live(sink.state, modifier)
        })
        .map(|modifier| modifier.id.clone());
    if let Some(id) = id {
        remove_modifier(sink, player, &id);
    }
}

/// E11, R454, §10.5 step 4: take `card` from hand or graveyard (E1's announce too); false if gone (R226).
pub fn take_from_play_source(state: &mut GameState, run: &PlayRun, card: &mut CardInstance) -> bool {
    if run.source == Some(PlaySource::Graveyard) {
        if !in_own_graveyard(state, run.player, card) {
            return false;
        }
        remove_from_any_zone(state, card);
        // R155: spends §5.1's return landing (§10.5 step 7).
        card.return_to_hand_at_end_of_turn = None;
        // R783013: the Flashback is spent here.
        if run.flashback == Some(true) {
            card.flashback_spent = Some(true);
        }
        return true;
    }
    let side = &mut state.players[run.player];
    let Some(at) = side.hand.iter().position(|held| held.id == card.id) else {
        return false;
    };
    side.hand.remove(at);
    // R1140: its hand stay ends.
    crate::zones::forget_hand_watch(state, &card.id);
    crate::heroic::end_hand_stay(card);
    true
}

/// R453: a cast permanent fizzles with no zone and drops the Spell rider.
fn settle_cast_placement(state: &mut GameState, run: &mut PlayRun, card: &CardInstance) {
    if run.zone.is_some() {
        if let Some(placed) = find_instance_mut(state, &card.id) {
            placed.memory.shift_remove(EXILE_ON_LANDING);
        }
        return;
    }
    let type_ = card_type_of(state, card);
    if type_ != CardType::Spell && type_ != CardType::Unit {
        run.fizzled = Some(true);
    }
}

/// E39, R455 (Classic+ #14): each `enchantNextSpell` enchants and is spent; casts too (R70), not countered
/// plays.
fn stamp_next_spell(sink: &mut EngineSink<'_>, card: &CardInstance, player: PlayerId) {
    if card_type_of(sink.state, card) != CardType::Spell {
        return;
    }
    let mods = sink.state.players[player].mods.clone();
    for modifier in &mods {
        let ModifierKind::EnchantNextSpell { enchantment } = &modifier.kind else {
            continue;
        };
        if !modifier_is_live(sink.state, modifier) {
            continue;
        }
        if let Some(stamped) = find_instance_mut(sink.state, &card.id) {
            let mut list = stamped.enchantments.clone().unwrap_or_default();
            list.push(enchantment.clone());
            stamped.enchantments = Some(list);
        }
        remove_modifier(sink, player, &modifier.id);
    }
}

/// R1848002 (Stinkyscape #13): each `keywordNextSpell` grants its keyword to the face-up Spell, spent (§4.4
/// step 7, R346; R78's reset ends it); casts take it (R70), face-down (R783005) or countered plays don't.
fn give_next_spell_keywords(sink: &mut EngineSink<'_>, card: &CardInstance, player: PlayerId) {
    if card_type_of(sink.state, card) != CardType::Spell || card.set_as.is_some() {
        return;
    }
    let mods = sink.state.players[player].mods.clone();
    for modifier in &mods {
        let ModifierKind::KeywordNextSpell { keyword } = &modifier.kind else {
            continue;
        };
        if !modifier_is_live(sink.state, modifier) {
            continue;
        }
        let given = find_instance_mut(sink.state, &card.id).is_some_and(|stamped| {
            let had = stamped
                .granted_keywords
                .iter()
                .any(|held| held.kind() == keyword.kind());
            if !had {
                stamped.granted_keywords.push(keyword.clone());
            }
            !had
        });
        if given {
            // R6554000: a given Lucky or Unlucky cancels its opposite at once.
            crate::luck::settle(sink.state, &card.id);
            sink.events.push(GameEvent::KeywordGranted {
                instance_id: card.id.clone(),
                keyword: keyword.clone(),
                lost: None,
            });
        }
        remove_modifier(sink, player, &modifier.id);
    }
}

/// R5865301 (VG #19): every live `luckyNextCard` goes, summed, to a face-up play from hand (not a cast, R70,
/// nor a face-down set, R783005) as one granted Lucky (R78's reset ends it).
fn give_next_card_lucky(sink: &mut EngineSink<'_>, card: &CardInstance, player: PlayerId, cast: bool) {
    if cast || card.set_as.is_some() {
        return;
    }
    let spent: Vec<(String, i32)> = sink.state.players[player]
        .mods
        .iter()
        .filter(|modifier| modifier_is_live(sink.state, modifier))
        .filter_map(|modifier| match modifier.kind {
            ModifierKind::LuckyNextCard { amount } => Some((modifier.id.clone(), amount)),
            _ => None,
        })
        .collect();
    let total: i32 = spent.iter().map(|(_, amount)| amount).sum();
    if spent.is_empty() || total <= 0 {
        return;
    }
    let keyword = crate::wire::Keyword::Lucky { n: total };
    if let Some(stamped) = find_instance_mut(sink.state, &card.id) {
        stamped.granted_keywords.push(keyword.clone());
        sink.events.push(GameEvent::KeywordGranted {
            instance_id: card.id.clone(),
            keyword,
            lost: None,
        });
    }
    for (id, _) in spent {
        remove_modifier(sink, player, &id);
    }
}

// Step 5 — resolve the card (§10.5 step 5)

/// The card as step 4 left it, else `None`: transformed, countered or ceased (R11), its Cry lost (R17).
fn still_resolving(state: &GameState, run: &PlayRun) -> Option<CardInstance> {
    let card = find_instance(state, &run.instance_id)?;
    if card.def_id != run.def_id {
        return None;
    }
    match card.zone {
        Zone::Resolving { .. } => Some(card.clone()),
        Zone::Field { .. } => {
            // R174, R118: step 4's stay; a Reborn body's "Cry does not fire" (§4.5 step 4, R1).
            if run
                .placed_from
                .is_some_and(|from| left_field_after(state, from, &card.id))
            {
                None
            } else {
                Some(card.clone())
            }
        }
        _ => None,
    }
}

/// #38 Quickstriker's grants on this side, X times its face's multiple each (`QUICKSTRIKER_COMBO_MULTIPLE`,
/// R281; fused: both, R102); not from the played card, an arrival (R119) or face-down (R1487000); carried
/// Units too (R446, R1824000).
fn quickstriker_grants(state: &GameState, run: &PlayRun, played: &CardInstance) -> Vec<i32> {
    let arrived: IndexSet<String> = arrived_during(state, run).into_iter().collect();
    let mut multiples: Vec<i32> = Vec::new();
    for held in crate::zones::acting_with(
        state,
        run.player,
        crate::zones::StandingAt::ItsLane,
        crate::texts::Feature::quickstriker,
    ) {
        // R1487000: face-down text sleeps until revealed.
        if held.id == played.id || arrived.contains(&held.id) || crate::preview::lasting_text_off(state, held)
        {
            continue;
        }
        let grants = match crate::scripts::flags_of(state, held).quickstriker {
            Some(FlagOrCount::Flag(true)) => 1,
            Some(FlagOrCount::Count(count)) => count.max(0),
            _ => 0,
        };
        let multiple = QUICKSTRIKER_COMBO_MULTIPLE.on(held.radiant);
        for _ in 0..grants {
            multiples.push(multiple);
        }
    }
    multiples
}

/// #38 Quickstriker's Combo off the field, as a cast's events wait for its caster (R70). R281: each grant is
/// ONE damage instance of X times its multiple (§4.4), board order; `quickstrikerDamage` adds a grant of X.
fn quickstriker_combo(sink: &mut EngineSink<'_>, run: &PlayRun, card: &CardInstance) {
    let amount = played_earlier(sink.state, run.player, &run.instance_id);
    if amount <= 0 {
        return;
    }
    let riders = sink.state.players[run.player]
        .mods
        .iter()
        .filter(|modifier| {
            matches!(modifier.kind, ModifierKind::QuickstrikerDamage)
                && modifier_is_live(sink.state, modifier)
                && in_place_before(run, &modifier.id)
        })
        .count();
    let mut multiples = quickstriker_grants(sink.state, run, card);
    multiples.extend(std::iter::repeat_n(QUICKSTRIKER_COMBO_MULTIPLE.base, riders));
    for multiple in multiples {
        let source = live_or(sink.state, card);
        deal_damage(
            sink,
            DamageArgs {
                source: Some(source),
                target: DamageTarget::Hero {
                    player: opponent_of(run.player),
                },
                amount: amount * multiple,
                flags: None,
            },
        );
    }
}

/// #78 /fullsend's "Combo: draw 1" (Combo 1, §6.2): one `draw` of the total ("draw N", §2.4, R58), so a pause
/// owes the rest (R113) and a game's end stops it (R216).
fn combo_draw_step(sink: &mut EngineSink<'_>, run: &PlayRun) {
    if played_earlier(sink.state, run.player, &run.instance_id) < 1 {
        return;
    }
    let mut draws = 0;
    for modifier in &sink.state.players[run.player].mods {
        if let ModifierKind::ComboDraw { amount } = modifier.kind
            && modifier_is_live(sink.state, modifier)
            && in_place_before(run, &modifier.id)
        {
            draws += amount.max(0);
        }
    }
    if draws > 0 {
        draw(sink, run.player, draws);
    }
}

/// R119: whether a modifier predates the play (`PlayRun.modsBefore`).
fn in_place_before(run: &PlayRun, id: &str) -> bool {
    run.mods_before
        .as_ref()
        .is_none_or(|before| before.iter().any(|known| known == id))
}

/// R174: the script's targets. Step 1 checks targets and Tribute apart (R90), so a unit may be both (#55 onto
/// #68): sacrificed, its slot fizzles (§8 Conventions) as `none`, later declarations reading their own.
fn standing_targets(run: &PlayRun) -> Vec<Selection> {
    if run.tributes.is_empty() {
        return run.targets.clone();
    }
    run.targets
        .iter()
        .map(|selection| match selection {
            Selection::Instance { instance_id } if run.tributes.contains(instance_id) => Selection::None,
            other => other.clone(),
        })
        .collect()
}

/// The Cry's data: fused slices (R90, R102), `EffectContext.mana_before_play` (Classic #22).
fn cry_data(run: &PlayRun) -> IndexMap<String, Value> {
    let mut data: IndexMap<String, Value> = IndexMap::new();
    if let Some(slices) = &run.target_slices {
        data.insert(DECLARATION_SLICES_KEY.to_string(), json!(slices));
    }
    if let Some(mana) = run.mana_before {
        data.insert(MANA_BEFORE_PLAY_KEY.to_string(), json!(mana));
    }
    data
}

/// §10.5 step 5: the granted Combos (Quickstriker, /fullsend), then the script (`query::played_earlier`).
fn resolve_step(sink: &mut EngineSink<'_>, run: &mut PlayRun) {
    if run.cast == Some(true) && !cast_choices_made(sink, run, PlayStepName::Resolve) {
        return;
    }
    // R453: a zoneless cast resolves nothing.
    if run.fizzled == Some(true) {
        return;
    }
    // R3554004: a slashed board's half.
    if !cast_half_chosen(sink, run) {
        return;
    }
    for (at, part) in RESOLVE_PARTS.iter().enumerate().skip(run.resolve_at) {
        run.resolve_at = at + 1;
        let Some(card) = still_resolving(sink.state, run) else {
            return;
        };
        // R8341006: an Overload enchantment, once, at the play's text step.
        if matches!(part, ResolvePart::Script) {
            crate::effects::mana::pay_enchanted_overload(sink, &card, run.player);
        }

        match part {
            ResolvePart::Quickstriker => quickstriker_combo(sink, run, &card),
            ResolvePart::ComboDraw => combo_draw_step(sink, run),
            // R783004, R3806000: a face-down Trap play runs no Cry; a Paranoia Spell resolves, staying set.
            ResolvePart::Script if card.set_as.is_some() => crate::alt_play::resolve_at_set(sink, &card),
            // R5239006: a "without its Cry" Flashback play (R783013) runs no Cry; a Spell's isn't one (R822).
            ResolvePart::Script if flashback_skips_cry(sink.state, run, &card) => {}
            ResolvePart::Script => {
                // B5 E14, R399: a copier runs the copied script as "this".
                let face = text_face_of(sink.state, &card);
                // R822, R823: a permanent's Cry reruns under a Cry multiplier; a Spell's is no Cry.
                if is_permanent(sink.state, &card)
                    && crate::scripts::script_of(sink.state, &face).cry.is_some()
                {
                    let extra = extra_runs(sink.state, run.player, Multiplied::CryAndDeath);
                    if extra > 0 {
                        run.extra_cries = Some(extra as u32);
                    }
                }
                // R6216002: a gained text's Overload, once, as it resolves.
                crate::effects::mana::pay_gained_overload(sink, &card, run.player);
                run_script_cry(sink, run, &face);
            }
        }

        if paused(sink) {
            return;
        }
    }
    resolve_extra_cries(sink, run);
    if paused(sink) {
        return;
    }
    resolve_other_half(sink, run);
}

/// R5482004: a both-halves Spell reruns on the other half after a check (`resolve_extra_cries`).
fn resolve_other_half(sink: &mut EngineSink<'_>, run: &mut PlayRun) {
    let Some(half) = run.other_half else {
        return;
    };
    state_check(sink);
    if paused(sink) {
        return;
    }
    run.other_half = None;
    let Some(card) = still_resolving(sink.state, run) else {
        return;
    };
    set_half(sink.state, &card.id, half);
    let face = text_face_of(sink.state, &card);
    run_script_cry(sink, run, &face);
}

/// R5239006: a Flashback play (`PlayRun.flashback`) of a permanent saying "Flashback (without its Cry)"
/// (`StaticFlags.flashback_without_cry`) skips the Cry; a Spell is no Cry (R822).
fn flashback_skips_cry(state: &GameState, run: &PlayRun, card: &CardInstance) -> bool {
    run.flashback == Some(true)
        && is_permanent(state, card)
        && crate::scripts::flags_of(state, card).flashback_without_cry == Some(true)
}

/// Step 5's script, with the play's choices.
fn run_script_cry(sink: &mut EngineSink<'_>, run: &PlayRun, face: &CardInstance) {
    // R1180005: a Spell's declared or cast-chosen targets.
    crate::targeted::note_spell_targets(sink.state, &run.instance_id, &run.targets);
    crate::heroic::record_options(sink.state, &run.instance_id, &run.modes);
    run_hook_resumable(
        sink,
        face,
        "cry",
        HookResumableOptions {
            controller: Some(run.player),
            targets: Some(cry_targets(sink, run)),
            modes: Some(run.modes.clone()),
            data: Some(cry_data(run)),
            // R174: step 1's stays (or the cast's).
            exits_from: run.exits_from,
            // R8517000: the Cry answers its play's `cardPlayed`.
            parent: crate::causes::played_at(sink, &run.instance_id),
        },
    );
}

/// R5382016: standing targets minus off-field picks graveyarded or exiled since the announce, as by a trap
/// (§10.5 step 4; Felinors vs Humans #129 on Stinkyscape+ #23), like R3806001 for the run's own effect. Field
/// picks are R174's; the play's own costs move none (R450; Tributes: `standing_targets`). Resumed in a later
/// action, it keeps its picks.
fn cry_targets(sink: &EngineSink<'_>, run: &PlayRun) -> Vec<Selection> {
    let mut targets = standing_targets(run);
    let Some(announced) = sink.events.iter().position(|event| {
        matches!(event, GameEvent::CardAnnounced { instance_id, .. } if *instance_id == run.instance_id)
    }) else {
        return targets;
    };
    let put_away: Vec<&str> = sink.events[announced..]
        .iter()
        .filter_map(|event| match event {
            GameEvent::EnteredGraveyard { instance_id, .. } | GameEvent::Exiled { instance_id, .. } => {
                Some(instance_id.as_str())
            }
            _ => None,
        })
        .collect();
    for selection in &mut targets {
        let Selection::Instance { instance_id } = selection else {
            continue;
        };
        let gone = put_away.contains(&instance_id.as_str())
            && find_instance(sink.state, instance_id)
                .is_some_and(|card| matches!(card.zone, Zone::Graveyard { .. } | Zone::Exile { .. }))
            && run
                .exits_from
                .is_none_or(|from| !left_field_after(sink.state, from, instance_id));
        if gone {
            *selection = Selection::None;
        }
    }
    targets
}

/// R822, R823: extra Cries on the play's choices (R174), each checked (R59), while the card stays (R118); a
/// prompt parks the play behind the tail (`extra_cries`, R113, R117). Echo repeats aren't multiplied.
fn resolve_extra_cries(sink: &mut EngineSink<'_>, run: &mut PlayRun) {
    while let Some(left) = run.extra_cries {
        state_check(sink);
        if paused(sink) {
            return;
        }
        let Some(card) = still_resolving(sink.state, run) else {
            run.extra_cries = None;
            return;
        };
        run.extra_cries = if left > 1 { Some(left - 1) } else { None };
        let face = text_face_of(sink.state, &card);
        run_script_cry(sink, run, &face);
        if paused(sink) {
            return;
        }
    }
}

/// R70, R81: a cast's targets and modes by prompt, as an Echo repeat (§10.6), for step 3's face (R214),
/// before placing (R90), so a cast Unit is never its own Cry's target; named ones kept; false while waiting.
fn cast_choices_made(sink: &mut EngineSink<'_>, run: &mut PlayRun, step: PlayStepName) -> bool {
    if run.cast_chosen == Some(true) {
        return true;
    }
    let Some(card) = still_resolving(sink.state, run) else {
        return true;
    };
    // R453: X first, so the rest are asked of the resolving card.
    if !cast_x_chosen(sink, run, &card, step) {
        return false;
    }
    let card = live_or(sink.state, &card);
    if run.repeat.is_none() {
        // B5 E14, R399: a copier's choices are its copied text's.
        let face = text_face_of(sink.state, &card);
        let declares =
            !declared_targets(sink.state, &face).is_empty() || !declared_modes(sink.state, &face).is_empty();
        let rolls = run.from_discard == Some(true)
            && declared_targets(sink.state, &face).is_empty()
            && crate::scripts::flags_of(sink.state, &face).discard_cast_rolls_modes == Some(true);
        if !declares || rolls || !run.targets.is_empty() || !run.modes.is_empty() {
            run.cast_chosen = Some(true);
            return true;
        }
        run.repeat = Some(RepeatRecord::default());
    }
    if !ask_repeat_choices(sink, run, &card, step) {
        return false;
    }
    let chosen = run.repeat.take();
    run.cast_chosen = Some(true);
    let Some(chosen) = chosen else {
        return true;
    };
    run.targets = chosen.targets;
    run.modes = chosen.modes;
    // R174: the board as answered.
    run.exits_from = Some(exit_mark(sink.state));
    // A fused Cry splits choices by ingredient (R90, R102).
    let card = live_or(sink.state, &card);
    if let Some(slices) = slices_for(
        sink.state,
        run.player,
        &card,
        run.cost_paid,
        &run.targets,
        &run.modes,
    ) {
        run.target_slices = Some(slices);
    }
    true
}

/// R453: a cast X card's X, asked first (R70, R81): a `number` from MIN_CHOSEN_X (R348) to their mana, stored
/// for the script and R396 (random casts: `cast_through_pipeline`); false while waiting.
fn cast_x_chosen(
    sink: &mut EngineSink<'_>,
    run: &mut PlayRun,
    card: &CardInstance,
    step: PlayStepName,
) -> bool {
    if !chooses_x(sink.state, card) || card.x.is_some() {
        return true;
    }
    // R5482005: from the card's least X.
    let least = crate::play_choices::least_x(sink.state, card);
    let most = least.max(sink.state.players[run.player].mana.current.min(X_CEILING));
    if let Some(cast_x) = run.cast_x {
        set_x(sink.state, &card.id, least.max(most.min(cast_x)));
        return true;
    }
    if run.random == Some(true) || random_cast_of(sink.state, run.player).is_some() {
        set_x(sink.state, &card.id, most);
        return true;
    }
    let values: Vec<String> = (least..=most).map(|value| value.to_string()).collect();
    let name = def_of(Some(&*sink.state), &card.def_id).name.clone();
    let prompt = format!("{}: choose X", ask_label(step, &name, None));
    if ask_mode_options(
        sink,
        run,
        step,
        Awaiting::CastX,
        PromptKind::Number,
        prompt,
        &values,
    ) {
        return false;
    }
    set_x(sink.state, &card.id, most);
    true
}

/// R3554004: a Spell's half, chosen at resolution: the run's answer, an on-field target's half, both for a
/// caster a Radiant slash marked (R5482004), a random cast's draw, else a `mode` prompt; false while waiting.
fn cast_half_chosen(sink: &mut EngineSink<'_>, run: &mut PlayRun) -> bool {
    if sink.state.slashed_lane.is_none() {
        return true;
    }
    // R3561001: settled as resolution begins, so its own Cry's slash (S+ #78) asks none.
    if run.resolve_at > 0 {
        return true;
    }
    let Some(card) = still_resolving(sink.state, run) else {
        return true;
    };
    // A permanent takes its zone's half; a stamped card keeps it.
    if is_permanent(sink.state, &card) || card.half.is_some() {
        return true;
    }
    if let Some(half) = run.half {
        set_half(sink.state, &card.id, half);
        return true;
    }
    // A targeted Spell takes its target's half.
    for selection in run.targets.clone() {
        let Selection::Instance { instance_id } = selection else {
            continue;
        };
        if let Some(target) = find_instance(sink.state, &instance_id)
            && matches!(target.zone, Zone::Field { .. })
            && let Some(half) = crate::geometry::half_of_card(sink.state, target)
        {
            set_half(sink.state, &card.id, half);
            return true;
        }
    }
    // R5482004: both halves: Left now, Right after (`resolve_other_half`).
    if crate::geometry::casts_on_both_halves(sink.state, run.player) {
        set_half(sink.state, &card.id, Half::Left);
        run.other_half = Some(Half::Right);
        return true;
    }
    if run.random == Some(true) || random_cast_of(sink.state, run.player).is_some() {
        let halves = [Half::Left, Half::Right];
        let half = sink.rng.pick(&halves).copied().unwrap_or(Half::Left);
        set_half(sink.state, &card.id, half);
        return true;
    }
    run.awaiting = Some(Awaiting::Half);
    let name = def_of(Some(&*sink.state), &card.def_id).name.clone();
    let opened = open_prompt(
        sink,
        OpenPromptArgs {
            player: run.player,
            kind: PromptKind::Mode,
            aim: None,
            prompt: format!("{name}: choose the half to cast on"),
            options: [Half::Left, Half::Right]
                .iter()
                .map(|half| {
                    let option = half.option().to_string();
                    PromptOption {
                        key: format!("mode:{option}"),
                        label: match half {
                            Half::Left => "Left half".to_string(),
                            Half::Right => "Right half".to_string(),
                        },
                        selection: Selection::Mode { option },
                        cost: None,
                        radiant: None,
                    }
                })
                .collect(),
            min: None,
            max: None,
            budget: None,
            owner: None,
            resume: resume_for(run, step_index(PlayStepName::Resolve)),
        },
    );
    if opened.is_some() {
        return false;
    }
    run.awaiting = None;
    set_half(sink.state, &card.id, Half::Left);
    true
}

// Step 6 — Echo (§10.5 step 6, R30)

fn label_of(selection: &Selection, chooser: PlayerId) -> String {
    match selection {
        Selection::Instance { instance_id } => instance_id.clone(),
        Selection::Hero { player } => hero_option_label(*player, chooser),
        Selection::Zone { player, row, lane } => cell_option_label(*player, *row, *lane, chooser),
        Selection::Mode { option } => option.clone(),
        Selection::Craft { recipe } => recipe.name(),
        Selection::None => "nothing".to_string(),
    }
}

/// R81: choices come once in the `play` action, so a repeat asks again (§10.6; none if it keeps its targets,
/// R3048002); true once answered, unsatisfiable ones fizzling (R90, §8's conventions).
fn ask_repeat_choices(
    sink: &mut EngineSink<'_>,
    run: &mut PlayRun,
    played: &CardInstance,
    step: PlayStepName,
) -> bool {
    if run.repeat.is_none() {
        return false;
    }
    // B5 E14, R399: a copier asks its copied text's.
    let card = text_face_of(sink.state, played);
    // A `forModes` declaration (#24) waits on its mode: modes first.
    if targets_follow_modes(&declared_targets(sink.state, &card)) {
        return ask_repeat_modes(sink, run, &card, step) && ask_repeat_targets(sink, run, &card, step);
    }
    ask_repeat_targets(sink, run, &card, step) && ask_repeat_modes(sink, run, &card, step)
}

/// A pipeline prompt's label: Echo repeat or cast (R70).
fn ask_label(step: PlayStepName, name: &str, run: Option<&PlayRun>) -> String {
    if step == PlayStepName::Echo {
        return format!("Echo: {name}");
    }
    // R449: a replacement asks as a cast does.
    let replacement = run.is_some_and(|run| run.cast != Some(true) && run.replaced == Some(true));
    if replacement {
        format!("Play: {name}")
    } else {
        format!("Cast: {name}")
    }
}

/// R70, R452: a cast's own choices, after step 3's face (R214), before it moves (R90), for E1's announce.
fn cast_choices_step(sink: &mut EngineSink<'_>, run: &mut PlayRun) {
    if run.cast != Some(true) {
        return;
    }
    cast_choices_made(sink, run, PlayStepName::CastChoices);
}

/// Repeat or cast options (R81, R70): enemies when so aimed and legal (R452), friends if beneficial (R656).
fn cast_target_options(
    state: &GameState,
    run: &PlayRun,
    card: &CardInstance,
    decl: &TargetDecl,
) -> Vec<Selection> {
    let options = legal_selections_for(state, run.player, card, decl);
    // R1850004: friends-only targets its own side or passes; hand, pile and zone picks are no target.
    if run.friends_only == Some(true) && decl.kind == PromptKind::Target {
        return crate::random_cast::friends_only(state, run.player, &options, |selection: &Selection| {
            selection.clone()
        });
    }
    if run.target_enemies != Some(true) {
        return options;
    }
    let required = decl.min.min(options.len() as i32);
    if target_aim(decl) == TargetAim::Help {
        prefer_friends(
            state,
            run.player,
            &options,
            |selection: &Selection| selection.clone(),
            required,
        )
    } else {
        prefer_enemies(
            state,
            run.player,
            &options,
            |selection: &Selection| selection.clone(),
            required,
        )
    }
}

/// R3048002: an Echo repeat's kept picks (`Script.echo_keeps_targets`): those still offered and not off the
/// field since (R174; Reborn is new, R83); none left fizzles (R76, R90).
fn kept_picks(
    state: &GameState,
    run: &PlayRun,
    first: &[Selection],
    options: &[Selection],
) -> Vec<Selection> {
    first
        .iter()
        .filter(|pick| options.contains(pick))
        .filter(|pick| match (pick, run.exits_from) {
            (Selection::Instance { instance_id }, Some(from)) => !left_field_after(state, from, instance_id),
            _ => true,
        })
        .cloned()
        .collect()
}

/// The repeat's target declarations in turn; false while one waits (R81); none if kept (R3048002).
fn ask_repeat_targets(
    sink: &mut EngineSink<'_>,
    run: &mut PlayRun,
    card: &CardInstance,
    step: PlayStepName,
) -> bool {
    let name = def_of(Some(&*sink.state), &card.def_id).name.clone();
    let chosen_modes: Vec<String> = run
        .repeat
        .as_ref()
        .map(|repeat| repeat.modes.clone())
        .unwrap_or_default();
    let targets = active_target_decls(&declared_targets(sink.state, card), &chosen_modes);
    let start = run.repeat.as_ref().map_or(0, |repeat| repeat.decl_at);
    // R3048002: per the copied Spell (`card` is the text it runs).
    let keeps = step == PlayStepName::Echo && crate::scripts::script_of(sink.state, card).echo_keeps_targets;
    let first_picks = if keeps {
        selections_per_declaration(sink.state, run.player, card, &targets, &run.targets)
    } else {
        Vec::new()
    };
    for (at, decl) in targets.iter().enumerate().skip(start) {
        if let Some(repeat) = run.repeat.as_mut() {
            repeat.decl_at = at + 1;
        }
        if keeps {
            let options = legal_selections_for(sink.state, run.player, card, decl);
            let first: &[Selection] = first_picks.get(at).map_or(&[], Vec::as_slice);
            let picks = kept_picks(sink.state, run, first, &options);
            if let Some(repeat) = run.repeat.as_mut() {
                repeat.targets.extend(picks);
            }
            continue;
        }
        let options = cast_target_options(sink.state, run, card, decl);
        if options.is_empty() {
            continue;
        }
        // MD-B22, R946: an aimed cast's named legal pick first; R1180005: heroes by prompt key, cards by id.
        if at == 0
            && run.cast == Some(true)
            && let Some(aimed) = run.aim_at.clone()
            && let Some(pick) = options
                .iter()
                .find(|option| crate::targeted::aims_at_pick(option, &aimed))
        {
            if let Some(repeat) = run.repeat.as_mut() {
                repeat.targets.push(pick.clone());
            }
            continue;
        }
        // R1200: a Mayor draws `target` repeats at random.
        if decl.kind == PromptKind::Target && crate::random_targets::targets_random(sink.state) {
            let picks = crate::random_targets::draw_picks(
                sink.state,
                &mut *sink.rng,
                run.player,
                &options,
                decl.min,
                decl.max,
                crate::targeting::target_aim(decl),
            );
            // I22 (#4540): the fuzz monitor checks this draw (`testkit::seams`).
            #[cfg(feature = "testkit")]
            crate::testkit::seams::record_target_draw(
                sink.state,
                Some(card),
                run.player,
                crate::testkit::seams::TargetDrawBy::Mayor,
                &picks,
            );
            if let Some(repeat) = run.repeat.as_mut() {
                repeat.targets.extend(picks);
            }
            continue;
        }
        // R452: a random cast picks at random.
        if run.random == Some(true) || random_cast_of(sink.state, run.player).is_some() {
            let picks = random_picks(sink.rng, &options, decl.min, decl.max);
            // I22 (#4540): a `target` pick only; a Tribute or a hand pick is no targeting.
            #[cfg(feature = "testkit")]
            if decl.kind == PromptKind::Target {
                crate::testkit::seams::record_target_draw(
                    sink.state,
                    Some(card),
                    run.player,
                    crate::testkit::seams::TargetDrawBy::RandomCast,
                    &picks,
                );
            }
            if let Some(repeat) = run.repeat.as_mut() {
                repeat.targets.extend(picks);
            }
            continue;
        }
        run.awaiting = Some(Awaiting::EchoTarget);
        let prompt = ask_label(step, &name, Some(&*run));
        let offered: Vec<PromptOption> = options
            .iter()
            .map(|selection| PromptOption {
                key: crate::prompts::option_key(selection),
                label: label_of(selection, run.player),
                selection: selection.clone(),
                cost: None,
                radiant: None,
            })
            .collect();
        let opened = open_prompt(
            sink,
            OpenPromptArgs {
                player: run.player,
                kind: decl.kind,
                aim: decl.aim,
                prompt,
                options: offered,
                min: Some(decl.min),
                max: Some(decl.max),
                budget: None,
                owner: None,
                resume: resume_for(run, step_index(step)),
            },
        );
        if opened.is_some() {
            return false;
        }
        run.awaiting = None;
    }
    true
}

/// R81: a fixed-`mode` prompt resumed at `step`; true while it waits, false when nobody can be asked.
fn ask_mode_options(
    sink: &mut EngineSink<'_>,
    run: &mut PlayRun,
    step: PlayStepName,
    awaiting: Awaiting,
    kind: PromptKind,
    prompt: String,
    options: &[String],
) -> bool {
    run.awaiting = Some(awaiting);
    let opened = open_prompt(
        sink,
        OpenPromptArgs {
            player: run.player,
            kind,
            aim: None,
            prompt,
            options: options
                .iter()
                .map(|option| PromptOption {
                    key: format!("mode:{option}"),
                    label: option.clone(),
                    selection: Selection::Mode {
                        option: option.clone(),
                    },
                    cost: None,
                    radiant: None,
                })
                .collect(),
            min: None,
            max: None,
            budget: None,
            owner: None,
            resume: resume_for(run, step_index(step)),
        },
    );
    if opened.is_some() {
        return true;
    }
    run.awaiting = None;
    false
}

/// The repeat's mode declarations in turn; false while one waits (R81).
fn ask_repeat_modes(
    sink: &mut EngineSink<'_>,
    run: &mut PlayRun,
    card: &CardInstance,
    step: PlayStepName,
) -> bool {
    let name = def_of(Some(&*sink.state), &card.def_id).name.clone();
    let modes = declared_modes(sink.state, card);
    let start = run.repeat.as_ref().map_or(0, |repeat| repeat.mode_at);
    for (at, decl) in modes.iter().enumerate().skip(start) {
        if let Some(repeat) = run.repeat.as_mut() {
            repeat.mode_at = at + 1;
        }
        // R831008: options the card's check allows now; none skips it (R90).
        let allowed: Vec<String> = decl
            .options
            .iter()
            .filter(|option| mode_option_allowed(sink.state, run.player, card, option))
            .cloned()
            .collect();
        if allowed.is_empty() {
            continue;
        }
        // R452: a random cast chooses at random.
        if run.random == Some(true) || random_cast_of(sink.state, run.player).is_some() {
            let option = sink.rng.pick(&allowed).cloned();
            if let Some(option) = option
                && let Some(repeat) = run.repeat.as_mut()
            {
                repeat.modes.push(option);
            }
            continue;
        }
        let prompt = ask_label(step, &name, Some(&*run));
        if ask_mode_options(sink, run, step, Awaiting::EchoMode, decl.kind, prompt, &allowed) {
            return false;
        }
    }
    true
}

/// §10.5 step 6: `state.echoQueue`'s repeats one at a time (§6.1), then §4.5's check (R59) so step 7's
/// `cardResolved` (#60, #85) sees kills settled; here, as an asking Death hook pauses this step.
fn echo_step(sink: &mut EngineSink<'_>, run: &mut PlayRun) {
    resolve_echo_repeats(sink, run);
    if paused(sink) {
        return;
    }
    state_check(sink);
}

fn resolve_echo_repeats(sink: &mut EngineSink<'_>, run: &mut PlayRun) {
    let opening = still_resolving(sink.state, run);
    let Some(opening) = opening.filter(|_| run.fizzled != Some(true)) else {
        drop_echo_repeats(sink.state, &run.instance_id);
        return;
    };
    if !run.echo_queued {
        // Once per resolution: `queue_echo_repeats` spends R30's grant (`echo.rs`).
        run.echo_queued = true;
        queue_play_echo(sink, run, &opening);
    }

    loop {
        let Some(card) = still_resolving(sink.state, run) else {
            drop_echo_repeats(sink.state, &run.instance_id);
            return;
        };

        if run.repeat.is_none() {
            if echo_repeats_owed(sink.state, &run.instance_id) <= 0 {
                return;
            }
            // §4.5: checked after each script (R59), before the repeat asks; an asking Death hook waits here.
            state_check(sink);
            if paused(sink) {
                return;
            }
            if still_resolving(sink.state, run).is_none() {
                drop_echo_repeats(sink.state, &run.instance_id);
                return;
            }
            if !take_echo_repeat(sink.state, &run.instance_id) {
                return;
            }
            run.repeat = Some(RepeatRecord::default());
        }

        let card = live_or(sink.state, &card);
        if !ask_repeat_choices(sink, run, &card, PlayStepName::Echo) {
            return;
        }
        if !resolve_repeat(sink, run) {
            return;
        }
    }
}

/// One Echo repeat: step 5 again, keeping its `RESOLVE_PARTS` place for a paused Combo draw; the tail parked
/// by `run_hook_resumable` (R113). False when a prompt or the game's end stopped it.
fn resolve_repeat(sink: &mut EngineSink<'_>, run: &mut PlayRun) -> bool {
    let Some(repeat) = run.repeat.as_mut() else {
        return true;
    };
    // R174: the fresh picks' stays, once answered.
    if repeat.exits_from.is_none() {
        repeat.exits_from = Some(exit_mark(sink.state));
    }
    let start = repeat.part_at.unwrap_or(0);
    for (at, part) in RESOLVE_PARTS.iter().enumerate().skip(start) {
        if let Some(repeat) = run.repeat.as_mut() {
            repeat.part_at = Some(at + 1);
        }
        let Some(card) = still_resolving(sink.state, run) else {
            break;
        };
        match part {
            ResolvePart::Quickstriker => quickstriker_combo(sink, run, &card),
            ResolvePart::ComboDraw => combo_draw_step(sink, run),
            ResolvePart::Script => {
                let repeat = run.repeat.take().unwrap_or_default();
                // R1180005: fresh picks are targeted too.
                crate::targeted::note_spell_targets(sink.state, &run.instance_id, &repeat.targets);
                // B5 E14, R399: a copier repeats its copied text.
                let face = text_face_of(sink.state, &card);
                let data = run.mana_before.map(|mana| {
                    let mut data: IndexMap<String, Value> = IndexMap::new();
                    data.insert(MANA_BEFORE_PLAY_KEY.to_string(), json!(mana));
                    data
                });
                run_hook_resumable(
                    sink,
                    &face,
                    "cry",
                    HookResumableOptions {
                        controller: Some(run.player),
                        targets: Some(repeat.targets),
                        modes: Some(repeat.modes),
                        data,
                        exits_from: repeat.exits_from,
                        // R8517000: so does an Echo repeat.
                        parent: crate::causes::played_at(sink, &run.instance_id),
                    },
                );
            }
        }
        if paused(sink) {
            return false;
        }
    }
    run.repeat = None;
    true
}

// Step 7 — where a Spell lands (§10.5 step 7)

/// §10.5 step 7 (`echo.rs`'s; a cast alike, R70): landing, then `cardResolved` after every repeat (R17);
/// R155's return flag (§5.1, #39) and R429, R766's climb (#31) are written after landing.
fn finish_step(sink: &mut EngineSink<'_>, run: &mut PlayRun) {
    // E39, R410, R455 (Classic+ #14 Forever&): the return, after landing.
    let resolving = find_instance(sink.state, &run.instance_id)
        .filter(|card| matches!(card.zone, Zone::Resolving { .. }));
    let landing = resolving.is_some();
    // R429, R766: the climb, read before landing wipes it (R78); a played-at price stays in `costMod`.
    let played_at = resolving.map_or(0, crate::query::return_price_of);
    let arrived = arrived_during(sink.state, run);
    // R1180005: its targeted enemies, taken before R78's reset.
    let targeted = crate::targeted::take_spell_targets(sink.state, &run.instance_id);
    land_after_resolution(
        sink,
        &ResolvedCard {
            instance_id: run.instance_id.clone(),
            def_id: run.def_id.clone(),
            player: run.player,
            // Step 4's `cardPlayed` number: step 2's mana with R65's X and embiggen; 0 for a cast (R70).
            cost_paid: run.cost_paid,
            radiant: run.radiant.unwrap_or(false),
            // R174, R61: in play per step 4's stay.
            placed_from: run.placed_from,
            arrived_during: Some(arrived),
            targeted,
            on_draw: cast_on_draw(run),
        },
    );
    if landing {
        return_after_resolving(sink, run);
    }
    flag_return_to_hand_at_end_of_turn(sink.state, &run.instance_id);
    note_return_price(sink.state, &run.instance_id, played_at);
    // R983: a punished play's hit after `cardResolved`, from the judge, via §4.4 on the player's hero.
    for verdict in run.feng_shui.clone().unwrap_or_default() {
        if verdict.outcome != FengShuiOutcome::Negative {
            continue;
        }
        if sink.state.result.is_some() {
            break;
        }
        let judge = find_instance(sink.state, &verdict.source_id).cloned();
        // R5344007: the hit is the judge's, a Field Spell's, in the fuzz monitor's run record, not the
        // effect list of a Spell the play is nested in.
        // R8517000
        let frame = crate::causes::open_card(sink, judge.as_ref().map(|card| card.id.clone()), None);
        #[cfg(feature = "testkit")]
        let run_from = crate::testkit::seams::open_span(sink);
        deal_damage(
            sink,
            DamageArgs {
                source: judge.clone(),
                target: DamageTarget::Hero { player: run.player },
                amount: verdict.damage,
                flags: None,
            },
        );
        #[cfg(feature = "testkit")]
        crate::testkit::seams::close_source_span(sink, run_from, judge.as_ref());
        crate::causes::close(sink, frame);
    }
    // R1086: Equip fuses once resolved, no trigger.
    fuse_equip(sink, run);
}

/// R1086 (ME-EQUIP): the top Equip card fuses into its host (zone, damage, exertion, arrival turn kept),
/// ceasing without Death; not if either left or step 4 handed it over (R4834000).
fn fuse_equip(sink: &mut EngineSink<'_>, run: &PlayRun) {
    let Some(host_id) = run.equip_host.clone() else {
        return;
    };
    let top_id = run.instance_id.clone();
    // R174: host per step 1's stay, top card per step 4's.
    if run
        .exits_from
        .is_some_and(|from| left_field_after(sink.state, from, &host_id))
    {
        return;
    }
    if run
        .placed_from
        .is_some_and(|from| left_field_after(sink.state, from, &top_id))
    {
        return;
    }
    let (Some(host), Some(top)) = (
        find_instance(sink.state, &host_id).cloned(),
        find_instance(sink.state, &top_id).cloned(),
    ) else {
        return;
    };
    if !matches!(host.zone, Zone::Field { .. }) || !matches!(top.zone, Zone::Field { .. }) {
        return;
    }
    fuse(
        sink,
        FuseArgs {
            ingredients: vec![top],
            target: Some(host),
            ..FuseArgs::default()
        },
    );
}

/// E39, R410, R455: a resolved `returnAfterResolve` Spell returns to hand, subject to the cap (§2.4).
fn return_after_resolving(sink: &mut EngineSink<'_>, run: &PlayRun) {
    if run.fizzled == Some(true) {
        return;
    }
    let Some(mut card) = snapshot(sink.state, &run.instance_id) else {
        return;
    };
    if !matches!(card.zone, Zone::Graveyard { .. } | Zone::Exile { .. }) {
        return;
    }
    if card_type_of(sink.state, &card) != CardType::Spell
        || !has_enchantment(&card, EnchantmentKind::ReturnAfterResolve)
    {
        return;
    }
    add_to_hand(sink, &mut card);
}

// The driver

type StepRun = fn(&mut EngineSink<'_>, &mut PlayRun);

struct Step {
    name: PlayStepName,
    run: StepRun,
    /// Re-entered at itself, holding its place in state.
    repeats: bool,
}

/// Step 1 runs first (`validate_play`).
fn validate_step(_sink: &mut EngineSink<'_>, _run: &mut PlayRun) {}

/// §10.5 step 8; not for a cast: its effect's loop, or §2.4's chain for a cast on draw, settles (R59).
fn settle_step(sink: &mut EngineSink<'_>, run: &mut PlayRun) {
    if run.cast != Some(true) {
        settle(sink, SettleOptions::default());
    }
}

/// §10.5 steps 2 to 8; step 1 runs first and cannot pause.
const STEP_TABLE: &[Step] = &[
    Step {
        name: PlayStepName::Validate,
        run: validate_step,
        repeats: false,
    },
    Step {
        name: PlayStepName::Pay,
        run: pay_step,
        repeats: false,
    },
    Step {
        name: PlayStepName::GiftedHook,
        run: gifted_hook_step,
        repeats: true,
    },
    Step {
        name: PlayStepName::CastChoices,
        run: cast_choices_step,
        repeats: true,
    },
    Step {
        name: PlayStepName::Announce,
        run: announce_step,
        repeats: true,
    },
    Step {
        name: PlayStepName::Place,
        run: place_step,
        repeats: true,
    },
    Step {
        name: PlayStepName::Resolve,
        run: resolve_step,
        repeats: true,
    },
    Step {
        name: PlayStepName::Echo,
        run: echo_step,
        repeats: true,
    },
    Step {
        name: PlayStepName::Finish,
        run: finish_step,
        repeats: false,
    },
    Step {
        name: PlayStepName::Settle,
        run: settle_step,
        repeats: false,
    },
];

/// Run steps from `run.at` until a prompt opens, only then owing the rest (R117): step 4's nested `settle`
/// drains `state.work`, so a pipeline parked in advance would run steps 5 to 8 twice (R1); R113: a Cry's
/// tail (`state.workCursor`) resumes before step 6. True when finished.
fn drive(sink: &mut EngineSink<'_>, run: &mut PlayRun) -> bool {
    // R452: a random or enemy-targeting cast holds while its steps run.
    let mode = cast_mode_of(run);
    let finished = with_cast_mode(sink, mode, |sink| drive_steps(sink, run));
    // R58: a resolved cast on draw completes its draw.
    if finished && let Some(drawn_as) = &run.drawn_as {
        release_draw(sink.state, drawn_as);
    }
    finished
}

/// R452: a run's cast mode; `None` otherwise.
fn cast_mode_of(run: &PlayRun) -> Option<CastMode> {
    if run.cast != Some(true)
        || (run.random != Some(true) && run.target_enemies != Some(true) && run.friends_only != Some(true))
    {
        return None;
    }
    Some(CastMode {
        instance_id: run.instance_id.clone(),
        player: run.player,
        random: run.random == Some(true),
        target_enemies: run.target_enemies == Some(true),
        casts: 1,
        friends_only: run.friends_only,
    })
}

/// `drive`'s loop from `run.at`; true when finished.
fn drive_steps(sink: &mut EngineSink<'_>, run: &mut PlayRun) -> bool {
    for (at, step) in STEP_TABLE.iter().enumerate().skip(run.at) {
        // Resume point: a `repeats` step at itself (cursor in the record), others at the next.
        let next = if step.repeats { at } else { at + 1 };
        // Lost (R226) or countered (R448): only step 8 runs.
        if (run.lost == Some(true) || run.countered == Some(true)) && step.name != PlayStepName::Settle {
            continue;
        }
        (step.run)(sink, run);

        if sink.state.result.is_some() {
            return true;
        }
        if sink.state.pending.is_some() {
            // Nothing owed at the end or for our own prompt (its `resume` holds the record, §10.5 step 6).
            if run.awaiting.is_none() && next < STEP_TABLE.len() {
                push_work(sink, resume_for(run, next), Some(run.player));
            }
            return false;
        }
    }

    true
}

/// File an answered selection in the awaited bucket (§10.5 step 6).
fn file_selection(run: &mut PlayRun, selection: &[Selection]) {
    let awaiting = run.awaiting.take();
    // R3554004: for `cast_half_chosen` to stamp.
    if awaiting == Some(Awaiting::Half) {
        run.half = selection.iter().find_map(|pick| match pick {
            Selection::Mode { option } => Half::from_option(option),
            _ => None,
        });
        return;
    }
    if awaiting == Some(Awaiting::CastX) {
        // R453: the caster's X (`cast_x_chosen`).
        let picked = selection.iter().find_map(|pick| match pick {
            Selection::Mode { option } => Some(option),
            _ => None,
        });
        if let Some(value) = picked.and_then(|option| parse_int(option)) {
            run.cast_x = Some(value);
        }
        return;
    }
    let Some(repeat) = run.repeat.as_mut() else {
        return;
    };
    if awaiting == Some(Awaiting::EchoTarget) {
        repeat.targets.extend(selection.iter().cloned());
    }
    if awaiting == Some(Awaiting::EchoMode) {
        repeat
            .modes
            .extend(selection.iter().filter_map(|pick| match pick {
                Selection::Mode { option } => Some(option.clone()),
                _ => None,
            }));
    }
}

/// An answered prompt's selection, wherever the continuation carries it (§10.6).
fn selection_in(data: &IndexMap<String, Value>) -> Option<Vec<Selection>> {
    if let Some(parked) = paused_of(data)
        && !parked.targets.is_empty()
    {
        return Some(parked.targets);
    }
    for key in ["selection", "targets"] {
        if let Some(Value::Array(raw)) = data.get(key)
            && !raw.is_empty()
        {
            return serde_json::from_value(Value::Array(raw.clone())).ok();
        }
    }
    None
}

/// `work.rs`'s `"play"` handler; its own prompts' answers go to `answer_play_prompt` instead (R122).
pub fn run_owed_play(sink: &mut EngineSink<'_>, item: &WorkItem) {
    let Some(mut run) = run_of(&item.resume) else {
        return;
    };

    // One continuation per play: the first drops the rest, so an owed and answered play runs its tail once.
    let item_id = item.id.clone();
    let instance_id = run.instance_id.clone();
    drop_work(sink.state, |other: &WorkItem| {
        other.id != item_id
            && is_play_resume(&other.resume)
            && run_of(&other.resume).is_some_and(|owed| owed.instance_id == instance_id)
    });

    if let Some(selection) = selection_in(&item.resume.data) {
        file_selection(&mut run, &selection);
    }
    drive(sink, &mut run);
}

/// R70: a cast is a play, "free … with cost paid 0", run from step 3, Echo gained at step 4 (R178); an asking
/// step parks the rest as a `"play"` item (R113, R117). Called by `resolve::cast_card`.
pub fn cast_through_pipeline(sink: &mut EngineSink<'_>, instance: &CardInstance, options: CastOptions) {
    // In no pile yet (drawn, §2.4; made, #95), a cast waits in the resolving zone (§10.5 step 4, R98).
    let player = instance.controller;
    // R2533000: a seat casts from its hand only what it may play.
    if let Some(Zone::Hand { player: holder }) =
        find_instance(sink.state, &instance.id).map(|held| held.zone.clone())
        && crate::state::barred_from_play(sink.state, holder, instance)
    {
        return;
    }
    let mut card = instance.clone();
    let from_graveyard =
        find_instance(sink.state, &card.id).is_some_and(|held| matches!(held.zone, Zone::Graveyard { .. }));
    remove_from_any_zone(sink.state, &mut card);
    // R155: spends §5.1's end-of-turn return.
    if from_graveyard {
        card.return_to_hand_at_end_of_turn = None;
    }
    card.zone = Zone::Resolving { player };
    sink.state.players[player].resolving.push(card.clone());
    // B5 E14, R546: a copier cast fixes the last Spell as it begins.
    fix_copied_text(sink.state, &card.id, None);
    let mut card = live_or(sink.state, &card);

    // R452: random inside its caster's random cast (counted there); E39's enemy aim holds for anyone.
    let random = options.random == Some(true) || random_cast_of(sink.state, player).is_some();
    let target_enemies =
        options.target_enemies == Some(true) || has_enchantment(&card, EnchantmentKind::TargetEnemies);
    if random {
        count_chain_cast(sink.state, player);
    }
    // R452, R453: a random cast's X is its caster's mana, at least MIN_CHOSEN_X (R348); else `cast_x_chosen`.
    if random && chooses_x(sink.state, &card) && card.x.is_none() {
        let least = crate::play_choices::least_x(sink.state, &card);
        let x = least.max(sink.state.players[player].mana.current.min(X_CEILING));
        set_x(sink.state, &card.id, x);
        card.x = Some(x);
    }
    // R453: "then exile it" (Classic #56, `afterward`): step 7 exiles it (R178's mark).
    if options.afterward.is_some()
        && let Some(resolving) = find_instance_mut(sink.state, &card.id)
    {
        exile_on_landing(resolving);
    }

    let targets: Vec<Selection> = options.targets.unwrap_or_default();
    let modes: Vec<String> = options.modes.unwrap_or_default();
    let drawn_as: Option<String> = options
        .data
        .as_ref()
        .and_then(|data| data.get(CAST_ON_DRAW_KEY))
        .and_then(Value::as_str)
        .map(str::to_string);

    let mut run = blank_run(card.id.clone(), card.def_id.clone(), player);
    run.drawn_as = drawn_as;
    run.from_deck = options.from_deck;
    run.from_discard = options.from_discard;
    run.cost_paid = 0;
    run.zone = None;
    run.target_slices = slices_for(sink.state, player, &card, 0, &targets, &modes);
    run.targets = targets;
    run.modes = modes;
    run.tributes = Vec::new();
    run.at = step_index(PlayStepName::GiftedHook);
    run.hook_at = 0;
    run.resolve_at = 0;
    run.echo_queued = false;
    run.repeat = None;
    run.awaiting = None;
    run.cast = Some(true);
    run.exits_from = Some(exit_mark(sink.state));
    let begins = play_begins(sink.state, player);
    run.standing = Some(begins.standing);
    run.standing_from = Some(begins.standing_from);
    run.mods_before = Some(begins.mods_before);
    if random {
        run.random = Some(true);
    }
    if target_enemies {
        run.target_enemies = Some(true);
    }
    if options.friends_only == Some(true) {
        run.friends_only = Some(true);
    }
    // MD-B22, R946: an aimed cast names its first pick.
    run.aim_at = options.aim_at.clone();
    run.mana_before = Some(sink.state.players[player].mana.current);
    // Past step 2: no targeting cost.
    run.targeting_owed = 0;
    drive(sink, &mut run);
}

// Entry points

/// §10.5: validate, then steps 2 to 8, pausing at any prompt; the refusal, or `Ok` once run or owed.
pub fn run_play_steps(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    action: &PlayAction,
) -> Result<(), EngineError> {
    let mut run = validate_play(sink, player, action)?;
    intercept_declared_targets(sink, &mut run);
    drive(sink, &mut run);
    Ok(())
}

/// B5 E5, E9, R450: step 1's targeting point (§10.5): an interceptor in the targeted player's hand (Classic
/// #33) takes the first legal `target` pick on their unit (`by: "spell"`: Spells only, R651).
fn intercept_declared_targets(sink: &mut EngineSink<'_>, run: &mut PlayRun) {
    if run.targets.is_empty() {
        return;
    }
    let Some(card) = snapshot(sink.state, &run.instance_id) else {
        return;
    };
    // R214: the face whose declarations the picks answer.
    let face = resolving_face(sink.state, run.player, &card, run.cost_paid);
    let decls: Vec<Option<TargetDecl>> =
        targeting_decls_of(sink.state, run.player, &face, &run.targets, &run.modes, None);
    // R651: a `by: "spell"` interceptor (Classic #33 Joro) answers only a Spell.
    let source = card_type_of(sink.state, &card);
    let player = run.player;
    // `accepts` is handed the state, since the sink holds its borrow.
    let targeting = |index: usize| decls.get(index).is_some_and(Option::is_some);
    let accepts = |state: &GameState, interceptor: &CardInstance, index: usize| match decls.get(index) {
        Some(Some(decl)) => interceptor_fits_decl(state, player, &face, decl, interceptor),
        _ => false,
    };
    run.targets = intercept_targeting(
        sink,
        InterceptArgs {
            chooser: player,
            picks: run.targets.clone(),
            targeting: Some(&targeting),
            accepts: Some(&accepts),
            what: None,
            source: Some(source),
        },
    );
}

/// Answer this pipeline's prompt (§10.5 step 6's picks, a cast's choices) and drive on (R122, R113).
pub fn answer_play_prompt(sink: &mut EngineSink<'_>, answer: &AnswerInput) -> Result<(), EngineError> {
    let Some(pending) = sink.state.pending.clone() else {
        return Err(EngineError::new("no prompt is open"));
    };

    let Some(mut run) = run_of(&pending.resume) else {
        return Err(EngineError::new("that prompt is not a play's own"));
    };
    // B5 E5, E9, R450: the pick's targeting point: refusal, random discards, then interception.
    let targeted = take_answer(sink, &pending, answer)?;

    // This run's prompt: a tail owed earlier would repeat this step.
    let instance_id = run.instance_id.clone();
    drop_work(sink.state, |item: &WorkItem| {
        is_play_resume(&item.resume)
            && run_of(&item.resume).is_some_and(|owed| owed.instance_id == instance_id)
    });
    continue_play_answer(sink, &mut run, &targeted);
    Ok(())
}

/// File the pick and drive on, finishing what the prompt interrupted (R113, R122).
fn continue_play_answer(sink: &mut EngineSink<'_>, run: &mut PlayRun, picks: &[Selection]) {
    file_selection(run, picks);
    // R113: resuming resets the cursor, as `prompts::answer_prompt` does.
    begin_work_cascade(sink);
    drive(sink, run);
    // R122: drain the interrupted chain (§2.4) first, as `prompts::answer_prompt` does, before traps answer.
    drain_work(sink);
}
