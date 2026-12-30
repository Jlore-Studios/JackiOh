//! The card-script contract (SPEC §10.9, SURFACE §6.4–§6.6, §7): a card returns `Vec<Effect>`, never touching
//! state (rule 5). Hooks take `&mut EffectContext` as some draw from `ctx.rng`; read-only ones `Copy` refs.

use std::ops::{Deref, DerefMut};
use std::sync::{Arc, OnceLock};

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::query::HandSide;
use crate::rng::Rng;
use crate::state::{CardInstance, CostRule, EventStay, GameState, PlayRecord};
use crate::wire::{
    ActivationSource, AttackHealth, CardType, GameEvent, GameEventType, Keyword, ModeDecl, ModePreview,
    PlayerId, PreviewValue, Rarity, Selection, Tag, TargetDecl, string_union,
};

// The sink and the context

/// SURFACE §6.5: what every mutator that emits events or draws writes to, and the per-call facts.
pub struct EngineSink<'a> {
    pub state: &'a mut GameState,
    pub events: &'a mut Vec<GameEvent>,
    pub rng: &'a mut Rng,
    /// The replacements' re-entrancy counter.
    pub converting: u32,
    /// Set while the scorer or the autopilot dry-runs a line.
    pub dry_running: bool,
    /// Which of the action's events the frontier took; every sink over one event list shares it.
    pub frontier: crate::triggers::FrontierSlot<'a>,
    /// R117: the owed items behind the one a drain is running.
    pub owed_behind: Option<indexmap::IndexSet<String>>,
    /// R1884001: cards whose `resolveFirst` would-die replacement this call is resolving, not asked again.
    pub dying_replaced_by: Vec<String>,
}

impl<'a> EngineSink<'a> {
    /// A sink with both per-call flags at rest.
    pub fn new(state: &'a mut GameState, events: &'a mut Vec<GameEvent>, rng: &'a mut Rng) -> EngineSink<'a> {
        // What a sink holds is about to change.
        let _ = crate::views::stir(state);
        EngineSink {
            state,
            events,
            rng,
            converting: 0,
            dry_running: false,
            frontier: crate::triggers::FrontierSlot::default(),
            owed_behind: None,
            dying_replaced_by: Vec::new(),
        }
    }

    /// A nested call's sink: frontier shared, flags copied (a `converting` change undone on return).
    pub fn reborrow(&mut self) -> EngineSink<'_> {
        EngineSink {
            state: &mut *self.state,
            events: &mut *self.events,
            rng: &mut *self.rng,
            converting: self.converting,
            dry_running: self.dry_running,
            frontier: crate::triggers::FrontierSlot::Shared(self.frontier.get_mut()),
            owed_behind: self.owed_behind.clone(),
            dying_replaced_by: self.dying_replaced_by.clone(),
        }
    }
}

/// What a running script sees: an `EngineSink` plus the facts of this run.
pub struct EffectContext<'a> {
    pub sink: EngineSink<'a>,
    /// R136: where this script's events begin, so no other copy or trap feeds a "what did I just do" card.
    pub events_from: usize,
    /// R174: departures as this run began, kept over a pause to tell old stays from new. Absent: now.
    pub exits_from: Option<u32>,
    /// R174, §10.6: departures as the prompt chose `targets`, for a Reborn body (R83). Absent: `exits_from`.
    pub chosen_from: Option<u32>,
    /// R174, R212: departures as a queued trigger's event happened, judging its cards from then (R59).
    pub event_stay: Option<EventStay>,
    /// R136: units this run summoned before a prompt split it, outside the resumed `events_from` window.
    pub summoned: Option<Vec<String>>,
    /// R3563000: catalog cards this run drew from random pools; fresh per context.
    pub draw_tally: crate::catalog::DrawTally,
    /// R98: the card was resolving at the start (§10.5 step 4), so a resume after it left has no self.
    pub self_resolving: Option<bool>,
    /// Who is resolving this: `self_`'s controller, or the card's caster.
    pub controller: PlayerId,
    /// The running instance as the context was built (a Death hook's is the card as it died, R89).
    pub self_: Option<CardInstance>,
    /// R127: the running definition, naming a re-entered continuation's script once `self_` is `None`.
    pub def_id: Option<String>,
    /// Whether the radiant text is the one running (§5.2).
    pub radiant: bool,
    pub targets: Vec<Selection>,
    pub modes: Vec<String>,
    pub x: i32,
    pub embiggened: bool,
    /// Captured data from a Resume, for chained steps (§10.6).
    pub data: IndexMap<String, Value>,
    /// The mana as the play or cast began (§10.5 step 1), for Classic #22's "If you had 4 or more mana".
    pub mana_before_play: Option<i32>,
    /// R5432000: where this list's span begins in the fuzz monitor's run record, closed as the context drops.
    #[cfg(feature = "testkit")]
    pub(crate) run_from: Option<usize>,
    /// R8517000: `causes::open_card`'s frame, closed as the context drops; `None` when it opened none.
    pub(crate) frame_at: Option<usize>,
}

impl<'a> EffectContext<'a> {
    /// A context at rest, for tests; the engine's is `resolve::make_context`.
    pub fn new(sink: EngineSink<'a>, controller: PlayerId) -> EffectContext<'a> {
        let mut sink = sink;
        let events_from = sink.events.len();
        // R8517000: a test's context names no card.
        let frame_at = crate::causes::open_card(&mut sink, None, None);
        #[cfg(feature = "testkit")]
        let run_from = crate::testkit::seams::open_span(&sink);
        EffectContext {
            sink,
            events_from,
            exits_from: None,
            chosen_from: None,
            event_stay: None,
            summoned: None,
            draw_tally: crate::catalog::DrawTally::new(),
            self_resolving: None,
            controller,
            self_: None,
            def_id: None,
            radiant: false,
            targets: Vec::new(),
            modes: Vec::new(),
            x: 0,
            embiggened: false,
            data: IndexMap::new(),
            mana_before_play: None,
            #[cfg(feature = "testkit")]
            run_from,
            frame_at,
        }
    }

    /// The running card, or once gone its snapshot (R89, R41), never the card R78 reset under its id.
    pub fn live_self(&self) -> Option<&CardInstance> {
        let snapshot = self.self_.as_ref()?;
        if self.data.contains_key(crate::prompts::SELF_KEY) {
            return Some(snapshot);
        }
        crate::state::find_instance(self.sink.state, &snapshot.id).or(Some(snapshot))
    }

    /// R9131025: the running card's id and definition for an event it pushes, a run with no card's too: the
    /// card R3182000 names, `""` where none holds it.
    pub fn named_card(&mut self) -> (String, String) {
        if let Some(card) = self.live_self() {
            return (card.id.clone(), card.def_id.clone());
        }
        let owner = crate::causes::source_named(&mut self.sink, self.frame_at);
        (owner.unwrap_or_default(), self.def_id.clone().unwrap_or_default())
    }
}

/// R5432000: events pushed while the context lived are its card's in the fuzz monitor's run record; R8517000:
/// and in the action's causes.
impl Drop for EffectContext<'_> {
    fn drop(&mut self) {
        #[cfg(feature = "testkit")]
        if let Some(from) = self.run_from.take() {
            crate::testkit::seams::close_card_span(self, from);
        }
        if let Some(frame) = self.frame_at.take() {
            crate::causes::close(&mut self.sink, Some(frame));
        }
    }
}

impl<'a> Deref for EffectContext<'a> {
    type Target = EngineSink<'a>;

    fn deref(&self) -> &EngineSink<'a> {
        &self.sink
    }
}

impl<'a> DerefMut for EffectContext<'a> {
    fn deref_mut(&mut self) -> &mut EngineSink<'a> {
        &mut self.sink
    }
}

// Effects and hooks (SURFACE §6.6)

/// What `Effect::expand` hands each rebuild to build the same part: JSON, as it rides a paused step.
pub type Memo = Option<Value>;

pub type EffectApply = Arc<dyn Fn(&mut EffectContext<'_>) + Send + Sync>;

pub type EffectExpand = Arc<dyn Fn(&mut EffectContext<'_>, &Memo) -> EffectPart + Send + Sync>;

/// One state change from the effects library, built by engine code so a card file using them stays pure.
#[derive(Clone)]
pub struct Effect {
    pub kind: &'static str,
    pub apply: EffectApply,
    /// A composed list's part, built as the list reaches it so a later ingredient reads the board the earlier
    /// left (R77, R102); a prompt there rebuilds only it, from `memo` (R87).
    pub expand: Option<EffectExpand>,
}

impl Effect {
    pub fn new(kind: &'static str, apply: impl Fn(&mut EffectContext<'_>) + Send + Sync + 'static) -> Effect {
        Effect {
            kind,
            apply: Arc::new(apply),
            expand: None,
        }
    }

    /// An effect that is a lazily built part.
    pub fn with_expand(
        kind: &'static str,
        apply: impl Fn(&mut EffectContext<'_>) + Send + Sync + 'static,
        expand: impl Fn(&mut EffectContext<'_>, &Memo) -> EffectPart + Send + Sync + 'static,
    ) -> Effect {
        Effect {
            kind,
            apply: Arc::new(apply),
            expand: Some(Arc::new(expand)),
        }
    }
}

impl std::fmt::Debug for Effect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Effect")
            .field("kind", &self.kind)
            .field("expand", &self.expand.is_some())
            .finish()
    }
}

/// What a part of a composed list builds (`Effect.expand`): its effects and what a rebuild reads.
#[derive(Clone, Debug, Default)]
pub struct EffectPart {
    pub effects: Vec<Effect>,
    pub memo: Memo,
}

pub type Hook = Arc<dyn Fn(&mut EffectContext<'_>) -> Vec<Effect> + Send + Sync>;

/// Builds a `Hook` from a closure: `hook(|ctx| vec![…])` (SURFACE §6.6, §7.2).
pub fn hook(f: impl Fn(&mut EffectContext<'_>) -> Vec<Effect> + Send + Sync + 'static) -> Hook {
    Arc::new(f)
}

/// `TriggerDef.when`: R99's condition; `&mut` as Classic+ #74's writes its card as it declines.
pub type TriggerWhen = Arc<dyn Fn(&mut EffectContext<'_>, &GameEvent) -> bool + Send + Sync>;

pub type TriggerRun = Arc<dyn Fn(&mut EffectContext<'_>, &GameEvent) -> Vec<Effect> + Send + Sync>;

/// A trigger a card registers while it is in a given zone (§10.3).
#[derive(Clone)]
pub struct TriggerDef {
    pub id: String,
    pub on: Vec<GameEventType>,
    /// R99: the condition, out of `run` so a trap declines an event unspent (R61); absent, `on` alone arms
    /// it. Read at dispatch for a trap, else as the queued entry resolves (R2271000).
    pub when: Option<TriggerWhen>,
    pub run: TriggerRun,
    /// R2396000: "Whenever this destroys a Unit" answers a kill (R42) after its card left, as its snapshot.
    pub even_if_gone: bool,
    /// R3695000: "Float reduces cost": its card costs its owner's Float less; the AI reads it.
    pub lowers_cost_on_float: bool,
}

impl TriggerDef {
    pub fn new(
        id: impl Into<String>,
        on: &[GameEventType],
        run: impl Fn(&mut EffectContext<'_>, &GameEvent) -> Vec<Effect> + Send + Sync + 'static,
    ) -> TriggerDef {
        TriggerDef {
            id: id.into(),
            on: on.to_vec(),
            when: None,
            run: Arc::new(run),
            even_if_gone: false,
            lowers_cost_on_float: false,
        }
    }

    pub fn with_when(
        mut self,
        when: impl Fn(&mut EffectContext<'_>, &GameEvent) -> bool + Send + Sync + 'static,
    ) -> TriggerDef {
        self.when = Some(Arc::new(when));
        self
    }

    /// R2396000: the same trigger, answering a kill even once its card is gone.
    pub fn even_if_gone(mut self) -> TriggerDef {
        self.even_if_gone = true;
        self
    }

    /// R3695000: the same trigger, marked "Float reduces cost".
    pub fn lowers_cost_on_float(mut self) -> TriggerDef {
        self.lowers_cost_on_float = true;
        self
    }
}

impl std::fmt::Debug for TriggerDef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TriggerDef")
            .field("id", &self.id)
            .field("on", &self.on)
            .finish()
    }
}

/// The argument of every pure-read hook on the card itself (`aura`, `setStat`, `heroGuard`, …).
#[derive(Clone, Copy)]
pub struct HookArgs<'a> {
    pub state: &'a GameState,
    pub self_: &'a CardInstance,
    pub radiant: bool,
}

/// Builds any `HookArgs` hook whose answer borrows nothing (`read_hook(|a| a.self_.damage > 0)`).
pub fn read_hook<R: 'static>(
    f: impl for<'a> Fn(HookArgs<'a>) -> R + Send + Sync + 'static,
) -> Arc<dyn for<'a> Fn(HookArgs<'a>) -> R + Send + Sync> {
    Arc::new(f)
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct StatMod {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_health: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keywords: Option<Vec<Keyword>>,
    /// §10.4 layer 5: sets attack (Classic #88's Radiant), after every other layer; the last aura holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_attack: Option<i32>,
}

/// One entry an aura returns: the units it touches (`applies` may borrow the hook's arguments), its mod.
pub struct AuraEntry<'a> {
    pub applies: Box<dyn Fn(&CardInstance) -> bool + 'a>,
    pub mod_: StatMod,
}

/// An aura contributes stat and keyword layers while its card is in play (§10.4 layer 5).
pub type AuraHook = Arc<dyn for<'a> Fn(HookArgs<'a>) -> Vec<AuraEntry<'a>> + Send + Sync>;

pub fn aura_hook(f: impl for<'a> Fn(HookArgs<'a>) -> Vec<AuraEntry<'a>> + Send + Sync + 'static) -> AuraHook {
    Arc::new(f)
}

/// R3558001: what a hand card lends a neighbour (Radiance, cost or both), as data a fusion carries (R102).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct HandAura {
    /// Which neighbour takes it: the card to the left takes a `Right` lend, the one to the right a `Left`.
    pub to: HandSide,
    /// The neighbour becomes Radiant while the lender sits beside it.
    pub radiant: bool,
    /// What the neighbour's price moves by, likewise.
    pub cost: i32,
}

/// R3558001: a hand card's aura, as `aura_hook` is on the field.
pub type HandAuraHook = Arc<dyn for<'a> Fn(HookArgs<'a>) -> Vec<HandAura> + Send + Sync>;

pub fn hand_aura_hook(
    f: impl for<'a> Fn(HookArgs<'a>) -> Vec<HandAura> + Send + Sync + 'static,
) -> HandAuraHook {
    Arc::new(f)
}

/// MD-D4, R1120: combat-only attack and Poisonous on a strike at a Unit (§4.4 step 7), unseen by §4.2 step 1.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AttackMod {
    pub attack: i32,
    pub poisonous: bool,
}

/// `Script.attack_mods`' argument: `HookArgs` with the combat's attacker and defender; a PURE READ.
#[derive(Clone, Copy)]
pub struct AttackModArgs<'a> {
    pub state: &'a GameState,
    pub self_: &'a CardInstance,
    pub radiant: bool,
    pub attacker: &'a CardInstance,
    pub defender: &'a CardInstance,
}

/// MD-D4, R1120: what this card adds to an attacker's strike, read only in combat with a Unit.
pub type AttackModHook = Arc<dyn for<'a> Fn(AttackModArgs<'a>) -> AttackMod + Send + Sync>;

pub fn attack_mod_hook(
    f: impl for<'a> Fn(AttackModArgs<'a>) -> AttackMod + Send + Sync + 'static,
) -> AttackModHook {
    Arc::new(f)
}

/// `boolean | number`: a static flag a fused card may carry several times (R102).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(untagged)]
pub enum FlagOrCount {
    Flag(bool),
    Count(i32),
}

impl FlagOrCount {
    pub fn count(self) -> i32 {
        match self {
            FlagOrCount::Flag(true) => 1,
            FlagOrCount::Flag(false) => 0,
            FlagOrCount::Count(n) => n,
        }
    }
}

/// R1160 (Meditative #84, ME-TUNEMULT): Buff (`upgrade`) and Nerf (`degrade`) multipliers on this card.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TuneMultiplier {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upgrade: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub degrade: Option<i32>,
}

/// A card's static flags, as data a card may write as an object literal.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct StaticFlags {
    /// Plays itself on draw, then draws again (§6.2, R58).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cast_on_draw: Option<bool>,
    /// R5865010: cast from its graveyard once it has been discarded (§6.2, `discard_cast.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cast_on_discard: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discard_cast_rolls_modes: Option<bool>,
    /// R7767009 (VG #150 Munion Seed): "Start of turn, even while in hand: gain +A/+H": at the start of its
    /// controller's turn a hand card gains this for good (`hand_growth.rs`, a hand trigger the engine grants),
    /// moved as its declared `growth` is (R8906000);
    /// the field half is the script's own start-of-turn hook.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hand_growth: Option<AttackHealth>,
    /// R8906000, R767000: `hand_growth` ignores the tunes of `growth`, as before #8906; only ever `Some(true)`,
    /// set by the script kept for the versions before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hand_growth_printed: Option<bool>,
    /// R7767000 (VG #155 to #159 Traces): an X cost that can't be paid as itself: no play offers or takes the
    /// card, from any zone (`cost_rules::why_play_banned`), and no Trace becomes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unplayable: Option<bool>,
    /// R5865311 (VG #80.6 Fusatron-3000): "All permanents that cost (N) or less are exiled" while it acts
    /// (`exile_aura.rs`); the declared `exileCost`, else this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exiles_costing_at_most: Option<i32>,
    /// Starts in the opening hand instead of a draw (§6.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quickdraw: Option<bool>,
    /// R3558006: always starts at the bottom of its owner's deck (§2.1, §6.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts_at_bottom: Option<bool>,
    /// R4410000: pays its quote in Credits as it is played or discarded, like a Resource (R2250001).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pays_credits: Option<bool>,
    /// Replaces an empty-library draw with a Rush Token card (#75).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub infinite_reserves: Option<bool>,
    /// R3553002: its controller's first draw each turn is a Warhero Token card instead (S+ #30).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warhero_draws: Option<bool>,
    /// Cannot switch to Defense Position (#65.1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub never_defense: Option<bool>,
    /// R30: this card's own Echo: its play resolves this many extra times.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub echo: Option<i32>,
    /// R30, R209: the Echo this permanent's rider gives the next Spell (R767000: older replays keep it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub echo_grant: Option<i32>,
    /// #38: on the field, its side's cards gain "Combo X: deal X damage to the enemy hero" (one hit, R281);
    /// X's multiple is `QUICKSTRIKER_COMBO_MULTIPLE`, and a number counts grants (R102), `true` one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quickstriker: Option<FlagOrCount>,
    /// #64: on the field, its controller's first play each turn costing this or less is Radiant (§10.5 step
    /// 3, R56, R213).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gifted_program: Option<i32>,
    /// Tribute cost in units, Sheep Tokens counting 2 (§6.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tribute: Option<i32>,
    /// §3.2, §7: its worth toward a Tribute (Sheep Token: 2), absent 1; a fusion takes the most (R102).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tribute_worth: Option<i32>,
    /// R9280004: a permanent that is no Unit, yet pays a Tribute as one (VG #70).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tributed_like_a_unit: Option<bool>,
    /// R101: only a card that says so may pay its Tribute with the opponent's units (§8 #55).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tribute_enemies: Option<bool>,
    /// R9663143: its controller's backrow cards may pay its Tribute too (VG+ #16).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tribute_backrow: Option<bool>,
    /// R360: a play whose Tribute took an opposing unit summons this card for the opponent (§8 #55).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enemy_tribute_hands_over: Option<bool>,
    /// R3837000: every play of this card summons it for the opponent, Tribute or none (§8 #52).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summon_for_opponent: Option<bool>,
    /// R5238002 (FvH #42): its play may also name an open zone on the opponent's side, in their control.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plays_on_either_side: Option<bool>,
    /// Anti-oneshot Armor: caps each hit on this player's hero at ANTI_ONESHOT_CAP (§4.4 step 3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anti_oneshot: Option<bool>,
    /// #84: in a backrow, `HERO_ARMOR` Armor for that hero, taken off at §4.4 step 2. R124: sources add, so
    /// its numbers are a layer's in `config.rs` (BUILD §2); a fused face may hold a count (R102).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hero_armor: Option<FlagOrCount>,
    /// R429: §10.5 step 4 counts each play of this card on its instance, for #31's "times played".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counts_plays: Option<bool>,
    /// R429, R766: this Spell's own end-of-turn return (§5.1, R155) undoes its earlier returns' climb; as
    /// R766 clears the price in the graveyard, §10.5 step 7 notes the climb.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub return_keeps_price: Option<bool>,
    // Static flags: field (B3.1, E20, E21, E22)
    /// B5 E21, R446: "A Unit may be played on top of this": that Unit can't attack or be attacked, this
    /// acting beneath it. No card prints it; `fusesCarried` builds on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carrier: Option<bool>,
    /// R653 (Classic+ #33): a `carrier` fuses the first Unit stacked on it per stay once its play resolved,
    /// none while Immutable (R23).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fuses_carried: Option<bool>,
    // Static flags: play pipeline (E1, E2, E5 targeting, E11, E12, E15)
    /// Classic+ #68: on the field, its side's plays with one of these tags are Radiant (§10.5 step 3, R213).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant_plays_tagged: Option<Vec<Tag>>,
    /// B5 E14, Classic #57, R399, R545–R547: "This has the text of the last Spell either player played".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copies_last_spell: Option<bool>,
    /// R3048000, Classic #57: what `copiesLastSpell` copies before any Spell, and the play records (R399).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_fallback: Option<String>,
    // Static flags: damage and combat (E5, E6, E8, E35)
    /// B5 E35: no attack may be made on this unit, declared or forced (Classic+ #51 J15 Fighter).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cant_be_attacked: Option<bool>,
    /// B5 E35: only units in its lane may attack it; its Taunt binds only them (Classic+ #19.1, §4.2 step 3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attacked_only_from_lane: Option<bool>,
    /// B5 E35: this unit neither attacks nor is attacked, declared or forced.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cant_attack_or_be_attacked: Option<bool>,
    /// R4591002 (IA #152): while it acts, at most this many enemy Units declare attacks a turn; lowest holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent_attack_limit: Option<i32>,
    /// MD-B1, R940: on the field, no harmful tribal-tag filter or defender-tag combat bonus reaches it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub immune_to_tribal_hate: Option<bool>,
    /// R5237009 (FvH #88): tags no harmful filter finds it by, in any zone; helpful ones, counts, pools do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harm_ignores_tags: Option<Vec<Tag>>,
    /// R5237010 (FvH #100.1, #100.2): on the field, no card with this tag affects, targets or damages it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub immune_to_tag: Option<Tag>,
    /// R5237011, R5237012 (FvH #92): on the field, each card's Attack, Health and cost is its bit length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log2_utility: Option<Log2Utility>,
    /// B5 E35: "This can't go Berserk" (Classic+ #19.5's Radiant face).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub never_berserk: Option<bool>,
    /// B5 E8 (Classic+ #22's Radiant): face-up on the field, a heal of X on an enemy deals X Pierce instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heal_to_damage: Option<bool>,
    /// Meditative #86 (ME-RANDOMTARGETS, R1200): on the field, declared, prompt, attack targets are random.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub random_targets: Option<bool>,
    /// Meditative #91 (ME-ATTACKSUMMON, R1202, R831006): a random Unit summoned from hand makes its attack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_from_hand: Option<bool>,
    /// Meditative #91's base face (ME-ATTACKSUMMON, R1202): the substitute returns to hand after its combat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounce_attacker: Option<bool>,
    /// Meditative #91.1 (ME-ATTACKSUMMON, R1203): as this attacks, summoned joiners attack its target first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_joiners: Option<bool>,
    /// MD-D28, R1125: while it acts, each opponent's `play` is judged against their other playable cards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub judges_plays: Option<bool>,
    /// MD-D29, R1127: while it acts, the opponent's emotes reach the engine as `Emote` actions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hears_emotes: Option<bool>,
    /// MD-D31, R1124: a Unit it damages is exiled before deaths at the next check (§4.4 step 7, §4.5 step 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exiles_on_damage: Option<bool>,
    /// MD-F12, R1281: its controller may play any Unit onto its zone as if it had Stack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack_base: Option<bool>,
    /// R4665000 (S #9): "Stack this on a permanent anywhere": it lands atop its declared target's pile,
    /// either side or row, in that side's control (§3.2 Stack); on a unit zone it is no Unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stacks_on_target: Option<bool>,
    /// MD-F12, R1281: how many times the Unit is Upgraded as it lands, read through `buffs`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack_base_buffs: Option<i32>,
    /// R7770001 (VG #149, #189): "End of EITHER player's turn": its End of turn also runs at the end of its
    /// controller's opponent's turn, on the field or in the backrow (`triggers::queue_each_turn_hooks`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_of_each_turn: Option<bool>,
    /// R7770003 (VG #153.1 Ruptured Ground): a Unit played onto this stack base takes this much damage from
    /// it as it lands, read through `damage`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack_base_damage: Option<i32>,
    /// R7770004 (VG #151.1 Goo Puddle): a Unit stacked on this that is attacked gets this much Burn, read
    /// through `burn`, as its combat begins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stacked_attacked_burn: Option<i32>,
    /// R7770005 (VG #188 Ghostwing, #189 Blackclaw): "can only be played in lane N": the lanes its play may
    /// name, read where the card is (`play_choices::bound_lanes`); a summon or a move goes anywhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plays_in_lanes: Option<Vec<i32>>,
    /// MD-F13, R1282: may tribute any permanent costing this or less on either side, read through `cheap`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tribute_cheap: Option<i32>,
    /// MD-F14, R1283: multiplier for attacks across its lane in combat, read through `multiplier`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lane_multiplier: Option<i32>,
    /// R3554008 (S+ #107): its attack hits each enemy Unit in its lane for `sweepLane` times its attack and
    /// in adjacent lanes `sweepAdjacent` times, one damage instance each.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sweep_lane: Option<i32>,
    /// R3554008: the adjacent-lane weight, default 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sweep_adjacent: Option<i32>,
    /// R1160 (Meditative #84, ME-TUNEMULT): Buff and Nerf multipliers, read off its running face in any zone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tune_multiplier: Option<TuneMultiplier>,
    /// R1223 (Meditative #89): while it acts, its controller may spend mana they lack, owing up to this much.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credit_line: Option<i32>,
    /// R1223: how many instalments a debt on this credit line splits into (Jlarna: 4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credit_instalments: Option<i32>,
    /// R1225: this face carries the end-of-turn Tribute for an unused credit line; the view and AI read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credit_lapses: Option<bool>,
    /// MD-B2, R941 (Meditative #26): while it acts face-up atop its pile, no mana comes naturally: a refresh
    /// sets max mana, current mana only to the next-turn rider.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_natural_mana: Option<bool>,
    /// R4440052 (Classic #28): "You have +N mana per turn": while it acts face-up, each refresh gives its
    /// controller N more; N the declared `mana` (R386), else the flag's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mana_per_turn: Option<i32>,
    // Meditative
    /// R4590001 (IA #142): while it acts, the opponent's Spells have random targets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub random_opponent_spell_targets: Option<bool>,
    /// R981–R984, Meditative #40: while it acts, it judges each face-up play at §10.5 step 3 by its element
    /// against its player's last; Radiant rewards only its controller, punishes only the opponent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feng_shui: Option<bool>,
    /// R987, Meditative #40: "You have Luck X": its controller's best-of rolls roll X more times; X the
    /// declared `luck`, else this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub luck: Option<i32>,
    // Meditative+ (#1180)
    /// R1180000 (Meditative+ #9): while it acts, its side (with `both`, either) has Spell Damage +X, summed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spell_damage_aura: Option<SpellDamageAura>,
    /// R1180003 (Meditative+ #7's Radiant): while it acts, heals on its side are `HEAL_MULTIPLIER` times as
    /// large; several multiply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doubles_healing: Option<bool>,
    /// R1180005 (Meditative+ #17): in its owner's hand or deck, it answers their Spells that targeted an
    /// enemy, named on the Spell's `cardResolved` (`answer`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers_targeted_spells: Option<bool>,
    // Meditative+ (#1181)
    /// R1181002 (Meditative+ #22): while it acts, an embiggen card (R1178001) may play Embiggened at its
    /// price, Radiant too for this premium (the declared `premium`, else this); two Gardens apply the least.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embiggen_garden: Option<i32>,
    // Stinkyscape's mechanic (#1839)
    /// R1839000 (SPEC §6.1): "Dormant": it always enters the field Dormant, printing a `SlumberText`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slumber: Option<SlumberText>,
    // Stinkyscape's Starship (#1852)
    /// R1852000, R1852003: a Starship's hull and its fusions; entering as a Unit starts its memory. Dormant,
    /// its one ability is the engine's launch and a Stack card played onto it is exiled unresolved
    /// (R1852007); awakening launches it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starship_hull: Option<bool>,
    /// R3539000 (S+ #80, #155): a hull that can't be launched by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_hand_launch: Option<bool>,
    /// R3539004 (S+ #157): a Dormant hull fuses a random Starship Piece (Radiant if it is) at its turn start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starship_yard: Option<bool>,
    /// R9253000: in a skirmish, its side's waiting Starship launches at this many pieces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launches_starship_at: Option<i32>,
    /// R9253000: in a skirmish, its side's pieces fuse with this many times the stats they gained.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keeps_piece_gains: Option<i32>,
    // Stinkyscape M15 (#1849)
    /// R1849000 (Stinkyscape #74): "Immune to Spell Damage": on the field, a Spell's hit deals it nothing, no
    /// damage instance (§4.4 step 0); Spells may still target it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub immune_to_spell_damage: Option<bool>,
    /// R4154001 (Stinkyscape+ #121.1): "Immune to Toxic": on the field it gains no Toxic from any source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub immune_to_toxic: Option<bool>,
    /// R1849002 (Stinkyscape #105): "Anytime something would be Destroyed, it is Exiled instead": the state
    /// check exiles each permanent it collects, destroyed all the same (§4.5 step 1, R4207000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destroyed_exiled: Option<bool>,
    /// R1849002 (Radiant): the same, for the opponent's permanents only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enemy_destroyed_exiled: Option<bool>,
    /// R1849003 (Stinkyscape #104): "Any damage this takes is dealt to the enemy hero", anew from it after
    /// Lifesteal (§4.4 step 8a).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reflects_damage: Option<bool>,
    /// R1849003 (Radiant): "… and the attacker": an attacker's strike on this Unit is dealt back to it too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reflects_to_attacker: Option<bool>,
    /// R1849004 (Stinkyscape #5): while it acts, damage its controller's hero would take on their own turn
    /// goes to the opponent's hero, up to a cap a turn (§4.4 step 0a).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_turn_redirect: Option<OwnTurnRedirect>,
    /// R1849005 (Stinkyscape #157): while it acts, Units in `GAUNTLET_LANES` fight only one another.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gauntlet: Option<bool>,
    /// R1849006 (Stinkyscape #23): no Unit may go to Defense Position; a state check returns one to Attack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub units_never_defense: Option<bool>,
    /// R1849009 (Stinkyscape #174, #22): "30% chance to Reveal": the chance, rolled per firing, a face-down
    /// trap fires when its triggers admit an event (a miss leaves it set); the declared `chance`, else this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reveal_chance: Option<i32>,
    /// R4586004 (IA #42): while it acts, the opponent's `destroy`, `destroyAll` and `reveal` pass over its
    /// controller's face-down cards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face_down_ward: Option<bool>,
    /// R4592003 (IA #191): while it acts, the opponent's hand is revealed to its controller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reveals_opponents_hand: Option<bool>,
    /// R4594001 (IA #218): while it acts, effects cannot destroy its controller's face-down cards (other
    /// removal can), read at §4.5 step 1 beside Indestructible.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face_down_indestructible: Option<bool>,
    // Stinkyscape (#1844)
    /// R1844000 (Stinkyscape #46): while it acts, the autopilot plays the first this-many R456 actions of its
    /// controller's turns; several take the largest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pilots_actions: Option<i32>,
    /// R1844000 (Stinkyscape #47): while it acts, the autopilot plays its controller's turns whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pilots_turn: Option<bool>,
    /// R1844001 (Stinkyscape #147.2): while it acts, its controller sees the Pareto hint each turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hints_plays: Option<bool>,
    /// R7774010 (VG #114 Scout Trap, #115 Scout Mine): while it stands face-down, its controller sees the
    /// opponent's hand cards the Pareto judge calls optimal, and each opponent play is judged
    /// (`subsystems::pareto::scouting`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scouts_plays: Option<bool>,
    // Stinkyscape S16 (#1869)
    /// R1869000 (Stinkyscape #16): while no fusion, any Unit may be played onto it as an Equip play (R1086).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lends_equip: Option<bool>,
    // Stinkyscape+ E2 (#3540)
    /// R3540002: "Damage also Burns N": a target surviving its hit gains the declared `burns` in Burn (R386).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burns_on_damage: Option<i32>,
    /// R3540002: "Damage also applies Toxic N", as `burns_on_damage`; N the declared `toxic`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toxic_on_damage: Option<i32>,
    /// R3548004 (S+ #56): "When awoken: Gain infinite mana": while it acts, its side pays no mana.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub infinite_mana: Option<bool>,
    /// R3540003: "Damage dealt Burns": a hit it deals, past Armor and the caps, becomes Burn instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage_burns: Option<bool>,
    /// R3540003: "Damage dealt is Toxic", as `damage_burns`; a card with both burns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage_is_toxic: Option<bool>,
    /// R4783001: "Damage dealt also Burns": each hit lands, then a surviving target gains that much Burn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage_also_burns: Option<bool>,
    /// R5239007 (FvH #112.12's Radiant): "Damage dealt also applies Toxic": `damage_also_burns` with Toxic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage_also_toxic: Option<bool>,
    /// R5239006 (FvH #112.1): "Flashback (without its Cry)": a Flashback play runs no Cry (§10.5 step 5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flashback_without_cry: Option<bool>,
    // Stinkyscape+ E6 (#3550)
    /// R3550001: "Can attack N times per turn", read through the declared `attacks`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attacks_per_turn: Option<i32>,
    /// R3550001: "Can only attack the unit directly across from this", never a hero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attacks_only_across: Option<bool>,
    /// R3550002: "Freeze any Unit damaged by this" (§4.4 step 7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub freezes_damaged: Option<bool>,
    /// R7759003 (VG #44): reads its controller's count of Freezes and Vanillas of enemy cards, which a game
    /// holding such a card keeps (`freeze::note_subdued`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counts_subdued: Option<bool>,
    /// R9652003 (S+ #80): reads `starship::launch_count`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counts_launches: Option<bool>,
    /// R10343007 (S+ #89): `cast_from_deck_when` casts it from its owner's hand too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deck_cast_from_hand: Option<bool>,
    /// R10343024 (VG+ #8): an enemy Unit in a Two-Man pair with a card of this id holds at least `burn` Burn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burns_duos_of: Option<String>,
    /// R9663050: reads `heroic::hits_dealt`, or makes a card that does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counts_hits: Option<bool>,
    /// R9686002 (VG #195): reads `play_rules::units_summoned_this_turn`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counts_summons: Option<bool>,
    /// R3550004: "The first N damage allies would take per turn is nullified", N the declared `pool`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage_pool: Option<i32>,
    /// R3550005: "The first N enemy Ranged attacks or Activates per turn are countered", N being `perTurn`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counters_ranged: Option<i32>,
    /// R3550005: "All enemy Ranged attacks or Activates are countered".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counters_ranged_all: Option<bool>,
    /// R3560001 (S+ #120): "May be played from your graveyard for (N)", any number of times.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graveyard_price: Option<i32>,
    /// R3560007 (S+ #121 Toxopid): "Ignores Taunt": no Taunt binds this attacker (§4.2 step 3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ignores_taunt: Option<bool>,
    /// R3556001 (Stinkyscape+ #62, #63): "Spells gain Echo +N": each Spell its side (with `both`, either)
    /// plays or casts resolves N more times; N the declared `spellEcho` (R386).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spell_echo_aura: Option<SpellEchoAura>,
    /// R8566009: "Your Activates +N", N the declared `activateUses` (R386).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activate_uses_aura: Option<i32>,
    /// R8566013: its side may Disenchant a Unit token too (R7760021).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disenchants_unit_tokens: Option<bool>,
    // Felinors vs Humans E1 (#5236)
    /// R5236030: Endless Evolve: it evolves each time its condition is met, multiplier as ever (R3536003).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endless_evolve: Option<bool>,
    /// R7619003 (S+ #163 Accelerationist): while a card with it is anywhere, each play from a hand logs its
    /// discount (`GameLog.mana_discounted`, `play_counts::record_discount`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reads_play_discounts: Option<bool>,
    /// R9663070: reads `GameLog.played_costs`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reads_played_costs: Option<bool>,
    /// R7780006.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reads_play_before: Option<bool>,
    /// R5482005 (FvH #112): "X can be 0": its least X is `LEAST_X_CAN_BE_ZERO`, not `MIN_CHOSEN_X` (R348).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_can_be_zero: Option<bool>,
    /// R7203032 (S #86): "Tribute X", an X picked on the play and tributed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tribute_x: Option<bool>,
    // Vainglorious E4 (#5865, `items.rs`).
    /// R5865200: a hit cap, percent of max health (declared `hitCap`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hit_cap_percent: Option<i32>,
    /// R5865201: its controller's hero takes this percent less from each hit (declared `damageCut`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hero_damage_cut_percent: Option<i32>,
    /// R5865203: its controller's hero has this much more health while it acts (declared `heroHealth`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hero_health_aura: Option<i32>,
    /// R5865204: its controller's hero is Immune to Spells while it acts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hero_immune_to_spells: Option<bool>,
    /// R5865206: heals on its side are this percent larger, rounded down (declared `healBonus`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heal_bonus_percent: Option<i32>,
    /// R5865207: only an attacker of one of these catalog rarities may attack it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attackable_only_by: Option<Vec<Rarity>>,
    /// R5865202: it reads the damaged-on-turn record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reads_damage_turns: Option<bool>,
    /// R5865211: enemy Units are chained, the echo declared `chainEcho`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chains_enemies: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spreads_enemies: Option<i32>,
    /// R5865212: friendly Units are chained: a hit on one is split among them, rounded down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chains_allies: Option<AllySplit>,
    /// R5865213: its attacks' damage is set aside and dealt at its controller's next turn start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delays_attack_damage: Option<bool>,
    /// R5865214: its attack's damage chains.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chains_attack_damage: Option<bool>,
    /// R5865217: the first attack its controller declares each turn takes this rider.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_attack_rider: Option<FirstAttackRider>,
    /// R5865218: a Unit its crit damages is Frozen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crits_freeze: Option<bool>,
    /// R5865219: its hits are raised by its controller's Spell Damage, as a Spell's are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub affected_by_spell_damage: Option<bool>,
    /// R5865215: it stands in three neighbouring unit zones (`giga::is_wide`). R10308000: the keyword Wide's
    /// now; only the scripts kept for games before it set this (R767000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stands_wide: Option<bool>,
    /// R5865400, R5865401: a Heroic face's Mighty terms beyond a mana premium.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mighty: Option<crate::heroic::MightyTerms>,
    /// R7769000 (VG #120 Rivershop's Radiant face): while it acts, each Credits gain of its controller's is
    /// this percent larger, rounded down (the declared `creditBonus`, R386).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credit_bonus_percent: Option<i32>,
    /// R7769003 (VG #120 Rivershop): while it acts, the Marketplace's offers to the players it reaches roll
    /// this way (`market_auras::market_shape_for`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub market_shape: Option<crate::market_auras::MarketShape>,
    /// R7772000: Credits per hold (declared `credits`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holds_at_half: Option<i32>,
    /// R7772001.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lane_ward: Option<bool>,
    /// R9131000: a Field Spell's Indestructible makes it Immutable too, as a Unit's does (R4353000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub indestructible_is_immutable: Option<bool>,
    /// R9663010 (VG+ #22.3): it takes other friendly Units' damage, gaining this many times it as stats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takes_friendly_damage: Option<i32>,
    /// R767000: its gain has no cap, as before R9966009.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gains_past_stat_cap: Option<bool>,
    /// R7772002 (declared `nearArmor`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub near_attack_armor: Option<i32>,
    /// R7772005.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces_plays: Option<crate::play_rules::PlayReplacement>,
    /// R7781000: "Can't be Frozen".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cant_be_frozen: Option<bool>,
    /// R7781010: "Can't be Exiled".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cant_be_exiled: Option<bool>,
    /// R9234000: see `query::first_of_name_to_die`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub death_name: Option<String>,
    /// R9983002: while it acts, each `destroyed` tells where the card stood (`fell`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tells_death_places: Option<bool>,
    /// R9983001 (PB #27 Weighted Coin): while it acts, it decides coins before they are flipped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weighs_coins: Option<CoinWeight>,
    /// R9983004 (PB #30 The Floor Is Lava): its `ally_attack` hook answers the opponent's Units too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hears_enemy_attacks: Option<bool>,
}

string_union! {
    /// R9983001: how a card weighs coins: every coin heads and tails in turn, or its controller's heads.
    pub enum CoinWeight {
        InTurns = "inTurns",
        YoursHeads = "yoursHeads",
    }
}

string_union! {
    /// R5865212: how a chained ally's hit is split.
    pub enum AllySplit {
        Even = "even",
        ArmorFirst = "armorFirst",
    }
}

/// R5865217: "your first attack each turn": `damage` more, a sure crit, and `keywords` for that combat.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct FirstAttackRider {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub damage: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub crit: Option<bool>,
    #[serde(default)]
    pub keywords: Vec<Keyword>,
}

string_union! {
    /// R5237011, R5237012: `log2_utility`'s reach. `All`: every card's Attack, max Health and own cost (never
    /// X); `Helpful`: only its controller's costs and the enemy's Attack and Health. Several transform once.
    pub enum Log2Utility {
        All = "all",
        Helpful = "helpful",
    }
}

/// R1849004 (Stinkyscape #5): the damage redirect's `cap` a turn per card (the declared `cap`) and
/// `multiplier`, the times it is dealt (Radiant: 2), absent 1.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct OwnTurnRedirect {
    pub cap: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multiplier: Option<i32>,
}

/// R1839000–R1839002: a printed "Dormant": `turns` is "for N turns" (R1839001), absent until awakened;
/// `wakesBy` the one Activate it keeps (R1839002). Not a buried Stack card's "dormant" (§3.2, R13).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SlumberText {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wakes_by: Option<String>,
}

/// R1180000 (Meditative+ #9): an aura's Spell Damage, `amount` to its controller and the opponent when
/// `both`; the declared `spellDamage`, moved by Nerfs and Buffs (R386).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SpellDamageAura {
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub both: Option<bool>,
}

/// R3556001 (Stinkyscape+ #62, #63): an aura's Echo, `amount` more repeats to each Spell its controller (with
/// `both`, either player) plays or casts; the declared `spellEcho` (R386).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SpellEchoAura {
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub both: Option<bool>,
}

string_union! {
    /// R195, R280: where `view_for` is asking about a card.
    pub enum ConditionZone {
        Hand = "hand",
        Field = "field",
    }
}

/// R195, R280, §10.9: the argument of `view_for`'s read-only hooks (`conditionMet`, `preview`): PURE READS
/// that must agree with what resolving now would do.
#[derive(Clone, Copy)]
pub struct ConditionContext<'a> {
    pub state: &'a GameState,
    pub self_: &'a CardInstance,
    /// The card's controller, not the viewer: R195 asks only of the viewer's cards, R280 of any it may read.
    pub controller: PlayerId,
    pub radiant: bool,
    /// "hand": as if played now; "field": as the card on the field reads it now.
    pub zone: ConditionZone,
    /// `state.active == controller`, so a card file never reads `state.active`.
    pub your_turn: bool,
}

pub type ConditionHook = Arc<dyn for<'a> Fn(ConditionContext<'a>) -> bool + Send + Sync>;

/// R280, §10.9: a card's formula's labeled numbers now, each `label` a substring of its text (§10.10): a PURE
/// READ on the resolution's function of only what its controller may read (§9.1), alike for each viewer it answers.
pub type PreviewHook = Arc<dyn for<'a> Fn(ConditionContext<'a>) -> Vec<PreviewValue> + Send + Sync>;

/// R2321000, §10.8: one count a field card keeps toward what it will do to a Unit: `value` of `goal`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitTally {
    pub instance_id: String,
    pub value: i32,
    pub goal: i32,
}

/// R2321000: the counts a card keeps on the field's Units (`UnitView.tallies`): a PURE READ of its memory and
/// the board, so a count it would forget (R174) is not shown.
pub type TallyHook = Arc<dyn for<'a> Fn(ConditionContext<'a>) -> Vec<UnitTally> + Send + Sync>;

/// R7203050: the boards a hand card's declared choices would leave (`CardView.mode_preview`): a PURE READ
/// that works each out on a copy of the state, showing only what both seats see.
pub type ModePreviewHook = Arc<dyn for<'a> Fn(ConditionContext<'a>) -> Vec<ModePreview> + Send + Sync>;

/// Builds a `ConditionHook`, a `PreviewHook`, a `ModePreviewHook` or a `TallyHook`.
pub fn condition_hook<R: 'static>(
    f: impl for<'a> Fn(ConditionContext<'a>) -> R + Send + Sync + 'static,
) -> Arc<dyn for<'a> Fn(ConditionContext<'a>) -> R + Send + Sync> {
    Arc::new(f)
}

/// `Script.cost`'s argument.
#[derive(Clone, Copy)]
pub struct CostArgs<'a> {
    pub state: &'a GameState,
    pub instance: &'a CardInstance,
}

pub type CostHook = Arc<dyn for<'a> Fn(CostArgs<'a>) -> i32 + Send + Sync>;

pub fn cost_hook(f: impl for<'a> Fn(CostArgs<'a>) -> i32 + Send + Sync + 'static) -> CostHook {
    Arc::new(f)
}

/// `Script.setStat`'s answer.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SetStat {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_health: Option<i32>,
}

pub type SetStatHook = Arc<dyn for<'a> Fn(HookArgs<'a>) -> SetStat + Send + Sync>;

string_union! {
    /// Whose cards a cost aura reaches, relative to the aura card's controller.
    pub enum CostAuraWhose {
        Yours = "yours",
        Opponents = "opponents",
        All = "all",
    }
}

/// E15: the price rules a card lays while it acts. A `ban: true` rule ("can't play") prices nothing and
/// refuses a play (not a cast, R70) of a card it reaches priced `minCost` or more (Classic #68 Radiant).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CostAura {
    #[serde(flatten)]
    pub rule: CostRule,
    pub whose: CostAuraWhose,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ban: Option<bool>,
}

/// `Script.costAura`'s argument, as `Script.aura`'s: a pure read of the board.
pub type CostAuraArgs<'a> = HookArgs<'a>;

pub type CostAuraHook = Arc<dyn for<'a> Fn(CostAuraArgs<'a>) -> Vec<CostAura> + Send + Sync>;

/// E11, R454: what one card on the field lets its controller play from their graveyard.
///
/// - `units`: Units only (Classic #74); absent, any type.
/// - `minPrice`: the least price after every discount (Classic #28 Radiant: (1), stopping a (0) loop).
/// - `plague`: pay with the granting card's Plague Counters (Classic #74), PLAGUE_TOKEN_MANA each, at least
///   MIN_PLAGUE_PAYMENT and at most the tokens there and the price, the rest in mana.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GraveyardPlayPermission {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub units: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_price: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plague: Option<bool>,
}

pub type GraveyardPlayHook =
    Arc<dyn for<'a> Fn(CostAuraArgs<'a>) -> Vec<GraveyardPlayPermission> + Send + Sync>;

/// R1045: the Echo this card adds to each Spell its controller reveals while it acts (Radiant Paranoia).
pub type RevealEchoHook = Arc<dyn for<'a> Fn(HookArgs<'a>) -> i32 + Send + Sync>;

pub type TradesPerTurnHook = Arc<dyn for<'a> Fn(HookArgs<'a>) -> i32 + Send + Sync>;

pub type TargetingDiscardsHook = Arc<dyn for<'a> Fn(HookArgs<'a>) -> i32 + Send + Sync>;

pub type RecordsPlayAsHook = Arc<dyn for<'a> Fn(HookArgs<'a>) -> Option<PlayRecord> + Send + Sync>;

/// One guard `Script.heroGuard` returns: a per-hit cap and a divisor after Armor.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct HeroGuard {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub divisor: Option<i32>,
    /// R2179005: the cap holds on hits on the guarding Unit too, at §4.4 step 3 after its Armor (C+ #11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guards_self: Option<bool>,
    /// R5865454 (VG #54 Viola's Immune): on the guarding Unit alone, never its hero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub self_only: Option<bool>,
}

pub type HeroGuardHook = Arc<dyn for<'a> Fn(HookArgs<'a>) -> Vec<HeroGuard> + Send + Sync>;

pub type ConditionalKeywordsHook = Arc<dyn for<'a> Fn(HookArgs<'a>) -> Vec<Keyword> + Send + Sync>;

pub type PlagueMultiplierHook = Arc<dyn for<'a> Fn(HookArgs<'a>) -> i32 + Send + Sync>;

pub type EchoXHook = Arc<dyn for<'a> Fn(HookArgs<'a>) -> i32 + Send + Sync>;

/// ME-TRIG, R820: how many extra times this card runs its controller's hooks of one kind.
pub type TriggerExtraHook = Arc<dyn for<'a> Fn(HookArgs<'a>) -> i32 + Send + Sync>;

pub type TributeWhenHook = Arc<dyn for<'a> Fn(HookArgs<'a>) -> bool + Send + Sync>;

/// `Script.wouldCounter`'s argument.
#[derive(Clone, Copy)]
pub struct WouldCounterArgs<'a> {
    pub state: &'a GameState,
    pub self_: &'a CardInstance,
    pub controller: PlayerId,
    pub player: PlayerId,
    pub cost_paid: i32,
}

pub type WouldCounterHook = Arc<dyn for<'a> Fn(WouldCounterArgs<'a>) -> bool + Send + Sync>;

pub fn would_counter_hook(
    f: impl for<'a> Fn(WouldCounterArgs<'a>) -> bool + Send + Sync + 'static,
) -> WouldCounterHook {
    Arc::new(f)
}

/// `Script.wouldAllure`'s argument.
#[derive(Clone, Copy)]
pub struct WouldAllureArgs<'a> {
    pub state: &'a GameState,
    pub self_: &'a CardInstance,
    pub controller: PlayerId,
    pub player: PlayerId,
    /// The card played, or the hand card that could be.
    pub card: &'a CardInstance,
    pub cost_paid: i32,
}

pub type WouldAllureHook = Arc<dyn for<'a> Fn(WouldAllureArgs<'a>) -> bool + Send + Sync>;

pub fn would_allure_hook(
    f: impl for<'a> Fn(WouldAllureArgs<'a>) -> bool + Send + Sync + 'static,
) -> WouldAllureHook {
    Arc::new(f)
}

pub type ModeAllowedHook = Arc<dyn Fn(&GameState, PlayerId, &str) -> bool + Send + Sync>;

pub fn mode_allowed_hook(
    f: impl Fn(&GameState, PlayerId, &str) -> bool + Send + Sync + 'static,
) -> ModeAllowedHook {
    Arc::new(f)
}

pub type PlayAllowedHook = Arc<dyn Fn(&GameState, PlayerId) -> bool + Send + Sync>;

pub fn play_allowed_hook(
    f: impl Fn(&GameState, PlayerId) -> bool + Send + Sync + 'static,
) -> PlayAllowedHook {
    Arc::new(f)
}

pub type HasHook = Arc<dyn for<'a> Fn(HookArgs<'a>) -> bool + Send + Sync>;

/// R8688001: a Choose one option and the card it stands for, drawn Radiant with a Radiant asking face
/// unless `plain`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModeCard {
    pub mode: &'static str,
    pub card: &'static str,
    pub plain: bool,
}

impl ModeCard {
    pub const fn new(mode: &'static str, card: &'static str) -> Self {
        Self {
            mode,
            card,
            plain: false,
        }
    }

    /// A card the mode makes plain on either face (VG #80.5's Fusatron-3000).
    pub const fn plain(mode: &'static str, card: &'static str) -> Self {
        Self {
            mode,
            card,
            plain: true,
        }
    }
}

/// A card face's hooks and declarations. A hook given no `rng` is a PURE READ, so a declared number it reads
/// follows Nerfs and Buffs (B3.4); a list lets a fusion carry each ingredient's (R102).
#[derive(Clone, Default)]
pub struct Script {
    /// A computed cost (Ceaseless Void, R55); absent, the printed cost.
    pub cost: Option<CostHook>,
    pub cry: Option<Hook>,
    /// R4590000 (IA #134): "When this is revealed": run as its controller once a Unit its Cloaked set
    /// face-down came out and its Cry ran; never on a face-up play.
    pub revealed: Option<Hook>,
    pub death: Option<Hook>,
    /// R8394000: a card whose `death` hook is always there but whose text has a Death only while this holds
    /// (a "gain Death: …" it has taken, kept in its memory); `None` is a Death the text always has.
    pub death_when: Option<HasHook>,
    /// After the mulligan, before turn 1: only Heroic Power uses it (§6.2, R43).
    pub start_of_game: Option<Hook>,
    /// MD-B18, R925 (Meditative #37): "When this enters your hand", after R151's start-of-game clause.
    pub enters_hand: Option<Hook>,
    /// R781004: run on the card a Fuse keeps once this text fuses into it, as R43's roll is.
    pub fused_into: Option<Hook>,
    /// Named continuations a prompt answer re-enters (§10.6, R81).
    pub resume: IndexMap<&'static str, Hook>,
    /// A delayed effect this card scheduled, resolved at its R62 point.
    pub delayed: Option<Hook>,
    /// §10.4 layer 2: a card setting its own stats from the board (#92 Felinor Fiender, R39).
    pub set_stat: Option<SetStatHook>,
    pub start_of_turn: Option<Hook>,
    pub end_of_turn: Option<Hook>,
    /// ME-GRANT (MD-D13): the Death abilities this card grants, by key so state stays plain data; a key names
    /// its definition, so a fusion's never collide.
    pub grants: IndexMap<&'static str, Hook>,
    pub aura: Option<AuraHook>,
    pub triggers: Vec<TriggerDef>,
    pub on_play_hook: Option<Hook>,
    pub hand_triggers: Vec<TriggerDef>,
    pub static_flags: Option<StaticFlags>,
    /// The play-time choices this card declares (R81).
    pub targets: Vec<TargetDecl>,
    pub modes: Vec<ModeDecl>,
    /// R831008 (Meditative #98): modes choosable now, asked by `legalActions`, the refusal and a cast.
    pub mode_allowed: Option<ModeAllowedHook>,
    /// R1851000: whether a card needing the board but declaring no target (R703) may be played now, by what
    /// its player sees (§9.1) on the face the play resolves (R214, R399); for `legalActions` and a set
    /// Spell's Reveal (R783006), not a cast (R70, R1851001). A fusion holds each ingredient's (R1851002).
    pub play_allowed: Option<PlayAllowedHook>,
    /// R865: secret modes: filed as a secret record, off the play's events, blanked in the other seat's view.
    pub secret_modes: bool,
    /// R2739000: its prompts read a zone the other seat cannot, so `view_for` hides `optionCount` from it.
    pub secret_option_counts: bool,
    /// R5698000: the Call to Chaos table the card rolls, which its statistics read each rolled entry's group from.
    pub chaos_table: Option<&'static [crate::subsystems::ChaosEffectDef]>,
    /// R195: the condition `view_for` surfaces as `conditionActive` (§10.8).
    pub condition_met: Option<ConditionHook>,
    /// R280: the card's formula's numbers now, which `view_for` shows as `preview` (§10.8).
    pub preview: Option<PreviewHook>,
    /// R8855000, R9023000: `preview` may tell what is hidden, so its controller alone reads it.
    pub preview_private: bool,
    /// R7203050: the board each set of choices declared with the play would leave, which `view_for` shows on
    /// the viewer's own hand card as `modePreview` (§10.8).
    pub mode_preview: Option<ModePreviewHook>,
    /// R2321000: the counts the card keeps on the field's Units, shown on them as `tallies` (§10.8).
    pub tallies: Option<TallyHook>,
    /// R8688001: the card each Choose one option stands for, for `view_for` alone.
    pub mode_cards: Vec<ModeCard>,
    /// B3.2, R384: the card's Activate abilities, for the `activate` action while it acts on the field.
    pub activations: Vec<ActivationDecl>,
    /// R3291000: a fused script's ingredient printing each of `activations` (`ActivationView.printed_on`).
    pub activation_sources: Vec<ActivationSource>,
    /// §10.6: named predicates `TargetFilter.check` points at, for filters data can't say (Classic #32, #48).
    pub target_checks: IndexMap<&'static str, TargetCheck>,
    // Play pipeline B (E11, E15): hooks, not flags, as a Degrade or Upgrade moves a grant reading state.
    /// E15, R455: the price rules this card lays on cards while it acts (`cost_rules.rs`).
    pub cost_aura: Option<CostAuraHook>,
    /// E11, R454: the permissions this card gives its controller to play cards from their graveyard.
    pub graveyard_play: Option<GraveyardPlayHook>,
    pub reveal_echo: Option<RevealEchoHook>,
    /// R3806000 (Meditative #99): while it acts, its side's Spells set face-down resolve as set and on
    /// reveal; a fusion has it if an ingredient does.
    pub resolves_set_spells: bool,
    /// B5 E5, Classic #89: "to target this with anything but an attack, a player must also discard N cards",
    /// random at pay time (R682), so a play (§10.5 step 2), activation or prompt answer pays them.
    pub targeting_discards: Option<TargetingDiscardsHook>,
    /// B5 E4, R451: what this card's play records as the last Spell and its player's last face-up play;
    /// absent, itself (Classic #57: the Spell it copied, or `None`).
    pub records_play_as: Option<RecordsPlayAsHook>,
    // Hooks: activate and turn (E27, E28)
    /// B5 E3, R457: the draw limits this card sets while it acts (Classic #4, #49); the lowest holds.
    pub draw_limit: Option<DrawLimitHook>,
    /// R800 (Meditative #1): whose hand, relative to its controller, it guards from effect discards off-turn.
    pub discard_guard: Option<DiscardGuardHook>,
    // Hooks: damage and combat (E5, E6, E8, E9, E35)
    /// B5 E5, R460: the events this card changes before they happen, as data decided synchronously, never an
    /// effect list; "targeted" is any targeting: attack, play, cast, activation and prompt pick.
    pub replacements: Vec<ReplacementDef>,
    /// B5 E6: what this card does to hits on its controller's hero while it acts: a per-hit cap (the lowest
    /// wins, Classic+ #11) and a divisor after Armor (several multiply, rounded up once, Classic #75).
    pub hero_guard: Option<HeroGuardHook>,
    /// MD-D4, R1120: the combat-only attack modifiers this card lays while it acts.
    pub attack_mods: Option<AttackModHook>,
    /// B5 E35: keywords the card has while a condition holds (Classic #69), read in the layers with its
    /// printed ones (§10.4); a PURE READ that must never call `unit_view`, or the layers recurse.
    pub conditional_keywords: Option<ConditionalKeywordsHook>,
    /// R3778000 (M #65): the declared number an "Aura: Has {number} random combat keywords" follows, drawing
    /// new keywords as a raise resolves, never in the layers; `None` elsewhere and on v0.6.0c's (R767000).
    pub combat_keywords_follow: Option<&'static str>,
    /// "When this attacks": run before each attack's damage, a declared one's once its trap window closed
    /// (before the defender's `allyAttacked`), a forced one's before its combat (R2285000); parkable (R113).
    /// An attacker or target gone after it does not fight (R220).
    pub when_attacks: Option<Hook>,
    /// "After this attacks": run after each of its combats' closing state check, only while on the stay it
    /// attacked from (R2285001) unless `after_attack_even_if_gone`; not for one called off unfought (R44).
    pub after_attack: Option<Hook>,
    /// R2396000 (Core #32): "Whenever this attacks": `after_attack` runs also for an attacker gone in that
    /// combat, as its snapshot, `survived` false.
    pub after_attack_even_if_gone: bool,
    /// "After this is attacked" (Meditative #49.3): run after the closing state check of each combat it was
    /// the target of, on its snapshot if it died there (R78, R89); not for a Cleave splash or an attack on
    /// the hero (MD-C26, R1026).
    pub after_attacked: Option<Hook>,
    /// R1849001, R3536000: "Evolve: X", run only when an effect evolves it, resumably like `fusedInto`; once
    /// per instance.
    pub evolve: Option<Hook>,
    /// R3536001: "Evolves when …" as a standing condition, read at every settled state check.
    pub evolves_when: Option<HasHook>,
    /// R3536003: "Your evolutions trigger twice/thrice": N more runs of its side's Evolves; highest holds.
    pub evolve_extra: Option<TriggerExtraHook>,
    /// R3542000 (S+ #87): a stat line this card's own text gives it while this holds.
    pub stat_line_when: Option<HasHook>,
    /// R5237004 (FvH #37): while this holds the Unit is summoning sick; only Rush or Charge lets it attack.
    pub stays_sick: Option<HasHook>,
    /// R1849008 (Stinkyscape #14): "When one of your Units is attacked": run for each card acting on the
    /// defender's side, in R68's order, once a declared attack on its Unit passes §4.2 step 4's trap window,
    /// before combat; never for one on the hero or a forced one (R121).
    pub ally_attacked: Option<Hook>,
    /// R2199000 (TG #31): "After one of your Units attacks": run for each card acting on the attacker's side,
    /// it included, in R68's order, after each combat's closing state check, `afterAttack` and
    /// `afterAttacked`; not for an attack called off before it fought (R44).
    pub ally_attack: Option<Hook>,
    /// R7759004 (VG #24): "When one of your Units attacks": run for each card acting on the attacker's side,
    /// it included, in R68's order, as an attack goes ahead and before its own `whenAttacks` and any damage,
    /// declared or forced; run all at once (`combat::run_ally_attacks`), so its effects ask nothing.
    pub ally_attacks: Option<Hook>,
    // Hooks: prompts and generation (E13, E19, E26)
    /// B5 E19, R471 (Classic #27): multiplies each Plague Counter placed on this (floor 1); fusions multiply.
    pub plague_multiplier: Option<PlagueMultiplierHook>,
    /// R802: a computed Echo X (Meditative #5), read once on play (§10.5 step 4) so X stays fixed; the larger
    /// of it and `staticFlags.echo` is the printed Echo.
    pub echo_x: Option<EchoXHook>,
    /// R3048002 (Meditative #5): Echo repeats reuse the first resolution's picks (§6.2 Echo, R81), a gone or
    /// unreachable one dropped to fizzle (R76, R90); modes are still asked. A fusion has it if one part does.
    pub echo_keeps_targets: bool,
    /// B5 E26, R464: triggers this card answers in its owner's library (Classic+ #37). Hidden (§9.1), so
    /// their queue entries take no number (R177) and within a side go after the hand's, before the
    /// graveyard's, never in library order.
    pub deck_triggers: Vec<TriggerDef>,
    /// B5 E26: triggers it answers in a graveyard (Classic #47); R153's end-of-turn return is `endOfTurn`'s.
    pub graveyard_triggers: Vec<TriggerDef>,
    /// B5 E33, R404: the card's quest tree (Classic #90) as data, opened as the card enters.
    pub quests: Option<QuestBook>,
    /// R1854000: a staged quest's stages in order (Stinkyscape #7, #112), for a card with no `quests`: one
    /// public stage open at a time, the first on entry.
    pub stages: Vec<QuestStage>,
    // Hooks: Classic #46–#90 (card-specific, cards-classic-b)
    /// Classic #88, R403: "When …, Tribute this": a condition every state check reads (§4.5), the first after
    /// it arrives included; while it holds, the card acting on the field (face-down too) is sacrificed.
    pub tribute_when: Option<TributeWhenHook>,
    /// Classic #87, R667: whether its trigger now counters `player`'s play paying `costPaid`; a PURE READ the
    /// trigger asks too, so they agree. It warns the viewer off a hand card (`counteredOnPlay`, §10.8).
    pub would_counter: Option<WouldCounterHook>,
    /// Stinkyscape #37, R10176000: likewise whether it would Allure `card` (`alluredOnPlay`).
    pub would_allure: Option<WouldAllureHook>,
    /// Classic #62, R400: "At the start of your opponent's turn": queued right after the active player's
    /// `startOfTurn` at R62's point, so R68's order holds.
    pub start_of_opponent_turn: Option<Hook>,
    // Meditative (R1420)
    /// ME-TRIG, R820, R821 (Meditative #9): N more runs of its side's start/end-of-turn hooks; max holds.
    pub turn_hook_extra: Option<TriggerExtraHook>,
    /// ME-TRIG, R822, R823 (Meditative #10): N more runs of its side's Cry and Death; the highest holds.
    pub cry_death_extra: Option<TriggerExtraHook>,
    /// R4589003 (IA #118): N more Death runs (no Cry); the highest holds with `cry_death_extra`'s (R820).
    pub death_extra: Option<TriggerExtraHook>,
    /// R4589003 (IA #118): extra runs of its controller's Reborns; the highest holds.
    pub reborn_extra: Option<TriggerExtraHook>,
    /// R7619002 (S+ #3 High Evolutionary): N more times each stat gain a buff gives a card in its side's
    /// hand; the highest holds (R820).
    pub hand_buff_extra: Option<TriggerExtraHook>,
    /// R1487000, R767000: its lasting text works while set face-down, as R403's first reading had it; only a
    /// kept script sets it (C #88's v0.3.7b), so its replays fold as they played.
    pub live_face_down: bool,
    // Card-on-card verbs (#1850)
    /// R1850002: lasting "Exile all …": while it acts face-up, state checks exile each field card it reaches.
    pub exile_auras: Vec<ExileAura>,
    /// R1850005: "When this has N or more keywords, make it Radiant": N keyword kinds, read each state check.
    pub radiant_at_keywords: Option<i32>,
    // Stinkyscape's trade cards (#1864)
    /// R1864004: the Trades a turn this card gives its controller while it acts; the most holds.
    pub trades_per_turn: Option<TradesPerTurnHook>,
    /// R7203031 (C #60 Pile On): how much each Trade of this card lowers its own cost for the rest of the
    /// game, adding up across Trades and never below 0.
    pub cost_drop_when_traded: Option<i32>,
    // Stinkyscape+ E8 (#3558)
    /// R3558001: what this card lends its hand neighbours while in a hand (`hand_order`).
    pub hand_aura: Option<HandAuraHook>,
    /// R3558007: casts this card from its owner's library when it holds at a settled state check.
    pub cast_from_deck_when: Option<HasHook>,
    // Vainglorious's ranks (#7771, E29)
    /// R7771000: a ranked Field Spell's rank text ("Cards are affected by Vainglorious Rank system"), read while
    /// it stands (`ranks.rs`).
    pub ranks: Option<crate::ranks::RankText>,
}

/// R1850002: one exile aura: the field cards it reaches (`scope`, read as an enemy's harm, so Stealth and
/// Immune keep theirs), the cost they must pass (`cost`, read as R66's sweeps) and the keywords that spare
/// one (`not_keywords`, R1852000, R1852003); never itself or a face-down card.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ExileAura {
    pub scope: crate::effects::BoardScope,
    pub cost: Option<crate::effects::CostFilter>,
    pub not_keywords: Vec<crate::wire::KeywordKind>,
}

impl Script {
    /// R8445000: whether this face does nothing but its own Cry and what declares its play: no other hook, no
    /// flag and no declaration, so a card with it on the field or in a hand does only what its keywords and
    /// numbers do. Every field is named, so a new one does not compile until it is judged here.
    pub fn is_quiet(&self) -> bool {
        let Script {
            cost,
            cry: _,
            revealed,
            death,
            death_when,
            start_of_game,
            enters_hand,
            fused_into,
            resume,
            delayed,
            set_stat,
            start_of_turn,
            end_of_turn,
            grants,
            aura,
            triggers,
            on_play_hook,
            hand_triggers,
            static_flags,
            targets: _,
            modes: _,
            mode_allowed: _,
            play_allowed,
            secret_modes,
            secret_option_counts,
            chaos_table,
            condition_met,
            preview: _,
            preview_private: _,
            mode_preview: _,
            tallies,
            mode_cards,
            activations,
            activation_sources,
            target_checks: _,
            cost_aura,
            graveyard_play,
            reveal_echo,
            resolves_set_spells,
            targeting_discards,
            records_play_as,
            draw_limit,
            discard_guard,
            replacements,
            hero_guard,
            attack_mods,
            conditional_keywords,
            combat_keywords_follow,
            when_attacks,
            after_attack,
            after_attack_even_if_gone,
            after_attacked,
            evolve,
            evolves_when,
            evolve_extra,
            stat_line_when,
            stays_sick,
            ally_attacked,
            ally_attack,
            ally_attacks,
            plague_multiplier,
            echo_x,
            echo_keeps_targets,
            deck_triggers,
            graveyard_triggers,
            quests,
            stages,
            tribute_when,
            would_counter,
            would_allure,
            start_of_opponent_turn,
            turn_hook_extra,
            cry_death_extra,
            death_extra,
            reborn_extra,
            hand_buff_extra,
            live_face_down,
            exile_auras,
            radiant_at_keywords,
            trades_per_turn,
            cost_drop_when_traded,
            hand_aura,
            cast_from_deck_when,
            ranks,
        } = self;
        cost.is_none()
            && revealed.is_none()
            && death.is_none()
            && death_when.is_none()
            && start_of_game.is_none()
            && enters_hand.is_none()
            && fused_into.is_none()
            && resume.is_empty()
            && delayed.is_none()
            && set_stat.is_none()
            && start_of_turn.is_none()
            && end_of_turn.is_none()
            && grants.is_empty()
            && aura.is_none()
            && triggers.is_empty()
            && on_play_hook.is_none()
            && hand_triggers.is_empty()
            && static_flags.is_none()
            && play_allowed.is_none()
            && !secret_modes
            && !secret_option_counts
            && chaos_table.is_none()
            && condition_met.is_none()
            && tallies.is_none()
            && mode_cards.is_empty()
            && activations.is_empty()
            && activation_sources.is_empty()
            && cost_aura.is_none()
            && graveyard_play.is_none()
            && reveal_echo.is_none()
            && !resolves_set_spells
            && targeting_discards.is_none()
            && records_play_as.is_none()
            && draw_limit.is_none()
            && discard_guard.is_none()
            && replacements.is_empty()
            && hero_guard.is_none()
            && attack_mods.is_none()
            && conditional_keywords.is_none()
            && combat_keywords_follow.is_none()
            && when_attacks.is_none()
            && after_attack.is_none()
            && !after_attack_even_if_gone
            && after_attacked.is_none()
            && evolve.is_none()
            && evolves_when.is_none()
            && evolve_extra.is_none()
            && stat_line_when.is_none()
            && stays_sick.is_none()
            && ally_attacked.is_none()
            && ally_attack.is_none()
            && ally_attacks.is_none()
            && plague_multiplier.is_none()
            && echo_x.is_none()
            && !echo_keeps_targets
            && deck_triggers.is_empty()
            && graveyard_triggers.is_empty()
            && quests.is_none()
            && stages.is_empty()
            && tribute_when.is_none()
            && would_counter.is_none()
            && would_allure.is_none()
            && start_of_opponent_turn.is_none()
            && turn_hook_extra.is_none()
            && cry_death_extra.is_none()
            && death_extra.is_none()
            && reborn_extra.is_none()
            && hand_buff_extra.is_none()
            && !live_face_down
            && exile_auras.is_empty()
            && radiant_at_keywords.is_none()
            && trades_per_turn.is_none()
            && cost_drop_when_traded.is_none()
            && hand_aura.is_none()
            && cast_from_deck_when.is_none()
            && ranks.is_none()
    }

    /// The effect-list hook whose field's camelCase name is `name`; `None` for any other.
    pub fn hook_named(&self, name: &str) -> Option<&Hook> {
        match name {
            "cry" => self.cry.as_ref(),
            "revealed" => self.revealed.as_ref(),
            "death" => self.death.as_ref(),
            "startOfGame" => self.start_of_game.as_ref(),
            "entersHand" => self.enters_hand.as_ref(),
            "fusedInto" => self.fused_into.as_ref(),
            "delayed" => self.delayed.as_ref(),
            "startOfTurn" => self.start_of_turn.as_ref(),
            "endOfTurn" => self.end_of_turn.as_ref(),
            "onPlayHook" => self.on_play_hook.as_ref(),
            "whenAttacks" => self.when_attacks.as_ref(),
            "afterAttack" => self.after_attack.as_ref(),
            "afterAttacked" => self.after_attacked.as_ref(),
            "evolve" => self.evolve.as_ref(),
            "allyAttacked" => self.ally_attacked.as_ref(),
            "allyAttack" => self.ally_attack.as_ref(),
            "allyAttacks" => self.ally_attacks.as_ref(),
            "startOfOpponentTurn" => self.start_of_opponent_turn.as_ref(),
            _ => None,
        }
    }

    /// The static flags, all unset when the script declares none.
    pub fn flags(&self) -> &StaticFlags {
        static UNSET: OnceLock<StaticFlags> = OnceLock::new();
        self.static_flags
            .as_ref()
            .unwrap_or_else(|| UNSET.get_or_init(StaticFlags::default))
    }
}

/// `ActivationDecl.uses`: "Activate" (1), "Activate N" (N) or "Activate ♾️" ("unlimited").
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(untagged)]
pub enum ActivationUses {
    Count(i32),
    #[serde(with = "unlimited")]
    Unlimited,
}

mod unlimited {
    //! `"unlimited"` as a unit variant inside an untagged enum.
    use serde::de::Error as _;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str("unlimited")
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<(), D::Error> {
        let text = String::deserialize(deserializer)?;
        if text == "unlimited" {
            Ok(())
        } else {
            Err(D::Error::custom("expected \"unlimited\""))
        }
    }
}

/// `ActivationDecl.cost`: what the ability pays as it is activated.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ActivationCost {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mana: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discard_random: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tribute: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tribute_self: Option<bool>,
    /// A Tribute cost that may not take the card itself (Classic #21; R683).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tribute_excludes_self: Option<bool>,
    /// MD-D9 (Meditative #54): either player may activate it, the non-controller in their own main phase with
    /// their own mana; absent, the controller alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub either_player: Option<bool>,
    /// R1841000: "has an extra turn cooldown": unusable on its user's next turn after a use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra_turn_cooldown: Option<bool>,
    /// R3550003: usable once, then not for N of its controller's turns (N sits out N-1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cooldown_turns: Option<i32>,
    /// R5865208: "Alt-Attack": used in place of an attack, it needs one and spends one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack: Option<bool>,
    /// R7774000 (VG #152 Lorelai's "Activate (2 Durability)"): the Durability one use spends, in place of
    /// `DURABILITY_PER_USE`; the Activate is refused with less left. Absent, one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub durability: Option<i32>,
    /// The declared number the mana price reads, so a Buffed price reaches the cost (B3.4); data, not JSON.
    #[serde(skip)]
    pub mana_param: Option<&'static str>,
}

/// B3.2, R384: one Activate ability. "unlimited" `uses` caps at `ACTIVATE_UNLIMITED_CAP`; the tuning key
/// "Activate" moves a number (B3.4). `targets` and `modes` travel as a play's (R81); `canActivate` is a pure
/// read. `cost.tribute` counts units, not a play's worth (§6.3); `tributeSelf` bypasses Indestructible.
#[derive(Clone)]
pub struct ActivationDecl {
    pub id: String,
    pub label: String,
    pub uses: ActivationUses,
    pub cost: Option<ActivationCost>,
    pub targets: Vec<TargetDecl>,
    pub modes: Vec<ModeDecl>,
    pub can_activate: Option<ConditionHook>,
    /// Whether the card has it now (absent: always); else it is not listed, shown or accepted (B3.2 rule 10).
    pub has: Option<HasHook>,
    pub run: Hook,
}

/// R384: the `Resume.hook` an ability's list runs under, so a parked tail returns; no `Script` key has it.
pub const ACTIVATION_HOOK_PREFIX: &str = "activation:";

pub fn activation_hook(id: &str) -> String {
    format!("{ACTIVATION_HOOK_PREFIX}{id}")
}

/// R384, R102: a face's abilities in order, unique ids (`power#2`) so action, view and resumed tail agree.
pub fn activation_decls(script: &Script) -> Vec<ActivationDecl> {
    let mut seen: IndexMap<String, i32> = IndexMap::new();
    script
        .activations
        .iter()
        .map(|decl| {
            let count = seen.get(&decl.id).copied().unwrap_or(0) + 1;
            seen.insert(decl.id.clone(), count);
            if count == 1 {
                decl.clone()
            } else {
                ActivationDecl {
                    id: format!("{}#{count}", decl.id),
                    ..decl.clone()
                }
            }
        })
        .collect()
}

string_union! {
    /// `DrawLimit.player`, relative to the card's controller.
    pub enum DrawLimitPlayer {
        SelfSide = "self",
        Enemy = "enemy",
        Both = "both",
    }
}

/// B5 E3, R457: one draw limit: `player`'s draws each turn, whoever's, relative to the card's controller
/// ("enemy" Classic #4, "both" Classic #49).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DrawLimit {
    pub player: DrawLimitPlayer,
    pub count: i32,
}

pub type DrawLimitHook = Arc<dyn for<'a> Fn(HookArgs<'a>) -> Vec<DrawLimit> + Send + Sync>;

pub type DiscardGuardHook = Arc<dyn for<'a> Fn(HookArgs<'a>) -> Vec<DrawLimitPlayer> + Send + Sync>;

/// `TargetCheck`'s argument: `candidate` (`None`: a hero or zone), the declaring `self_`, chooser `player`.
#[derive(Clone, Copy)]
pub struct TargetCheckArgs<'a> {
    pub state: &'a GameState,
    pub self_: &'a CardInstance,
    pub player: PlayerId,
    pub radiant: bool,
    pub candidate: Option<&'a CardInstance>,
    pub selection: &'a Selection,
}

/// §10.6: a card-specific target predicate (`TargetFilter.check`); a pure read.
pub type TargetCheck = Arc<dyn for<'a> Fn(TargetCheckArgs<'a>) -> bool + Send + Sync>;

pub fn target_check(f: impl for<'a> Fn(TargetCheckArgs<'a>) -> bool + Send + Sync + 'static) -> TargetCheck {
    Arc::new(f)
}

// B5 E5, E9 (damage and combat): what `Script.replacements` holds.

string_union! {
    /// The five points an event can be replaced at.
    pub enum ReplacementMoment {
        LethalHit = "lethalHit",
        Healed = "healed",
        WouldDie = "wouldDie",
        ToGraveyard = "toGraveyard",
        Targeted = "targeted",
    }
}

/// A heal's target by id, so a replaced event is plain JSON (§10.1).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum HealedRef {
    Hero {
        player: PlayerId,
    },
    Unit {
        instance_id: String,
        controller: PlayerId,
    },
}

/// One unit a `wouldDie` event names.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DyingUnit {
    pub instance_id: String,
    pub controller: PlayerId,
    /// R1875006 (Stinkyscape #138): "would die in combat": a hit killed it (R42) and its last hit this action
    /// was combat damage (§4.3); only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub combat: Option<bool>,
}

string_union! {
    /// `ReplacedEvent::Targeted.what`.
    pub enum TargetedWhat {
        Attack = "attack",
        Target = "target",
    }
}

/// The event a replacement is offered, as plain JSON the follow-up step reads back (R113).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "moment", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ReplacedEvent {
    /// A hit of `amount` (after Armor, divisor and caps) would bring `player`'s hero, or with ME-LETHALGUARD
    /// (R1204) the Unit `instance_id`, to 0 or less.
    LethalHit {
        player: PlayerId,
        amount: i32,
        source_id: Option<String>,
        /// The Unit the hit would kill; absent for a hero's.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        instance_id: Option<String>,
    },
    /// A heal of `amount` (its stated amount, R462) would land on `target`.
    Healed { target: HealedRef, amount: i32 },
    /// §4.5 step 1 collected these units, which would now die.
    WouldDie { units: Vec<DyingUnit> },
    /// This card would go to its owner's graveyard, from `from`.
    ToGraveyard {
        instance_id: String,
        def_id: String,
        owner: PlayerId,
        from: String,
    },
    /// `by` chose this unit of `controller`'s as an attack's target or a pick; `source` is the targeting
    /// card's type, none for an attack (R651).
    Targeted {
        instance_id: String,
        controller: PlayerId,
        by: PlayerId,
        what: TargetedWhat,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<CardType>,
    },
}

impl ReplacedEvent {
    pub fn moment(&self) -> ReplacementMoment {
        match self {
            ReplacedEvent::LethalHit { .. } => ReplacementMoment::LethalHit,
            ReplacedEvent::Healed { .. } => ReplacementMoment::Healed,
            ReplacedEvent::WouldDie { .. } => ReplacementMoment::WouldDie,
            ReplacedEvent::ToGraveyard { .. } => ReplacementMoment::ToGraveyard,
            ReplacedEvent::Targeted { .. } => ReplacementMoment::Targeted,
        }
    }
}

string_union! {
    /// Where the card must stand to replace: acting on the field, in its controller's hand (Classic #33), or
    /// anywhere for an event about itself (Classic #60).
    pub enum ReplacementWhere {
        Field = "field",
        Hand = "hand",
        SelfCard = "self",
    }
}

/// What a replacement's `when` reads: a PURE READ.
#[derive(Clone, Copy)]
pub struct ReplacementContext<'a> {
    pub state: &'a GameState,
    pub self_: &'a CardInstance,
    /// The card's controller: "your" in its text (§8 Conventions).
    pub controller: PlayerId,
    pub radiant: bool,
    /// Always the moment the declaration is `on`.
    pub event: &'a ReplacedEvent,
}

/// `ReplacementDef.when`.
pub type ReplacementWhen = Arc<dyn for<'a> Fn(ReplacementContext<'a>) -> bool + Send + Sync>;

pub fn replacement_when(
    f: impl for<'a> Fn(ReplacementContext<'a>) -> bool + Send + Sync + 'static,
) -> ReplacementWhen {
    Arc::new(f)
}

string_union! {
    /// `instead.redirect` (on `lethalHit`).
    pub enum InsteadRedirect {
        EnemyHero = "enemyHero",
        /// ME-LETHALGUARD (R1204, Meditative #92): the replacing card takes the hit, anew from its source.
        SelfCard = "self",
    }
}

string_union! {
    /// `instead.damage` (on `healed`).
    pub enum InsteadDamage {
        Pierce = "pierce",
    }
}

string_union! {
    /// `instead.lasting` (on `healed`).
    pub enum InsteadLasting {
        ThisTurn = "thisTurn",
    }
}

string_union! {
    /// `instead.flicker` (on `wouldDie`).
    pub enum InsteadFlicker {
        Yours = "yours",
    }
}

string_union! {
    /// `instead.to` (on `toGraveyard`).
    pub enum InsteadTo {
        Exile = "exile",
        BottomOfLibrary = "bottomOfLibrary",
    }
}

string_union! {
    /// R651: `by` on a `targeted` replacement.
    pub enum ReplacementBy {
        Spell = "spell",
    }
}

/// What a replacement does instead; the moment fixes which keys it may set. Data, writable as a literal.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ReplacementInstead {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub redirect: Option<InsteadRedirect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage: Option<InsteadDamage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lasting: Option<InsteadLasting>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flicker: Option<InsteadFlicker>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<InsteadTo>,
    /// Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interpose: Option<bool>,
    /// R1704001 (on `lethalHit`): only ever `Some(true)`, the hit is canceled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancel: Option<bool>,
    /// R1875006 (on `wouldDie`): only ever `Some(true)`: the card's `then` resolves at once, before any card
    /// moves, and the state check starts over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolve_first: Option<bool>,
}

/// One replacement a card makes; the moment fixes what `instead` may say:
///  - `lethalHit`: `redirect: "enemyHero"` (E9) moves the hit anew through the enemy hero's Armor and caps;
///    it and `cancel` (Classic #52, R1704001) answer only for its own hero, `redirect: "self"` (R1204) for
///    its controller's hero and other Units, once each per hit.
///  - `healed`: `damage: "pierce"` turns a heal on its enemies into its Pierce damage (E8); `lasting:
///    "thisTurn"` every later one this turn.
///  - `wouldDie`: `flicker: "yours"` (E22) returns its controller's dying units to their zones, reset and
///    summoning sick, no Death or Reborn; or `resolveFirst` (#138, R1875006, R460).
///  - `toGraveyard`: `to`, exile or the bottom of the owner's library.
///  - `targeted`: `interpose: true` summons it from hand to the leftmost open unit zone, summoning sick, to
///    take the attack or pick; only for its controller's unit the other player targets, narrowed by `by`
///    (Classic #33, R651).
#[derive(Clone)]
pub struct ReplacementDef {
    pub id: String,
    pub on: ReplacementMoment,
    /// Default "field".
    pub where_: Option<ReplacementWhere>,
    /// Whether it replaces this event; absent, the moment alone arms it. Declining leaves a Trap set (R99).
    pub when: Option<ReplacementWhen>,
    pub instead: ReplacementInstead,
    /// A step of the card's `resume` table resolved after the replaced event, owed on `state.work`.
    pub then: Option<String>,
    /// R651 (on `targeted` only): when present, it answers only a targeting by this kind of card.
    pub by: Option<ReplacementBy>,
}

/// B5 E5, E9: THE "a friendly unit is targeted" declaration (Classic #33 Joro): `on` is `Targeted`.
pub type TargetedReplacement = ReplacementDef;

// B5 E33, R404: quests, the data `Script.quests` holds.

/// What completes a quest:
///
/// - `draws`: your draws that took a card, burned or cast on draw included; a stopped draw never happened, a
///   fatigue draw takes none (R541).
/// - `enemyPermanentsDestroyed`: permanents your opponent controlled as they were destroyed.
/// - `unspentManaAtTurnEnd`: a turn of yours ended with at least `mana` unspent (goal 1).
/// - `damageToEnemies`: damage your cards dealt to your opponent's hero and units.
/// - `cardsExiled`: cards entering either exile pile (a unit token ceases to exist instead, R11).
/// - `deckEmptiedByDraw`: your draw took your deck's last card (goal 1); an already empty deck completes it.
/// - board: `permanentsControlled` (your pile tops and backrow cards, this one included), `unitTotals` (your
///   Units' total attack and health both at least `total`), `unitsInGraveyard`.
///
/// R1854002, the staged quests' goals (Stinkyscape #7, #112):
///
/// - `unitsMadeRadiant`: your Units with `tag` (any when absent) made Radiant, wherever they are.
/// - `unitsDied`: Units with `tag` (any when absent) that died under your control (R172), judged as on the
///   field (R4423000); `byPrint: true` reads the card where it lies afterwards (R767000).
/// - `cardsStolen`: enemy cards you stole, into your hand or onto your side.
/// - `playCosting`: your card played paying `cost` (R56, a cast's 0 included, R70), or the number it
///   remembers under `remembered` (goal 1).
/// - `differentCostsInTurn`: your cards played in one turn at `count` different costs paid.
/// - `damageInstance`: one damage instance of at least `amount` your hero took or your side dealt (goal 1).
/// - `byEffect`: only an effect completes it (R1854001), goal 1; `counted`: the count the card keeps towards
///   it, for the view alone (R9022000).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum QuestGoal {
    Draws {
        count: i32,
    },
    EnemyPermanentsDestroyed {
        count: i32,
    },
    UnspentManaAtTurnEnd {
        mana: i32,
    },
    DamageToEnemies {
        amount: i32,
    },
    CardsExiled {
        count: i32,
    },
    DeckEmptiedByDraw,
    PermanentsControlled {
        count: i32,
    },
    UnitTotals {
        total: i32,
    },
    UnitsInGraveyard {
        count: i32,
    },
    UnitsMadeRadiant {
        count: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        tag: Option<Tag>,
    },
    UnitsDied {
        count: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        tag: Option<Tag>,
        /// R767000: only ever `Some(true)`, set by the scripts kept for v0.6.9l and before.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        by_print: Option<bool>,
    },
    CardsStolen {
        count: i32,
    },
    /// R7783006.
    Disenchants {
        count: i32,
    },
    PlayCosting {
        cost: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        remembered: Option<String>,
    },
    DifferentCostsInTurn {
        count: i32,
    },
    DamageInstance {
        amount: i32,
    },
    ByEffect {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        counted: Option<QuestCount>,
    },
}

/// R9022000: where a `byEffect` goal's count is: the memory key holding it, and the declared number it counts
/// to.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct QuestCount {
    pub remembered: String,
    pub param: String,
}

/// One quest: its text as the view shows it, what completes it, and its rewards in order.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct QuestDef {
    pub id: String,
    pub text: String,
    pub goal: QuestGoal,
    pub rewards: Vec<String>,
}

/// One reward: its text and the quest it opens next (null at a line's end).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct QuestRewardDef {
    pub id: String,
    pub text: String,
    pub next: Option<String>,
}

/// A card's quest tree (`Script.quests`): the quest opening as it enters, every quest, every reward.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct QuestBook {
    pub first: String,
    pub quests: Vec<QuestDef>,
    pub rewards: Vec<QuestRewardDef>,
}

/// R1854000: a staged quest's stage: its one goal opens as is, or one of several is drawn from the match rng;
/// its reward is the card's own trigger on its `questCompleted`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct QuestStage {
    pub name: String,
    pub goals: Vec<QuestStageGoal>,
    pub reward: QuestStageReward,
}

/// R1854000: one goal a stage may set: its quest id (unique in the card's stages), text and completion.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct QuestStageGoal {
    pub id: String,
    pub text: String,
    pub goal: QuestGoal,
}

/// R1854000: a stage's reward as the view shows it: an id and its text.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct QuestStageReward {
    pub id: String,
    pub text: String,
}

/// R1854000: a staged line's quest book: each stage's goals as quests offering its reward and naming no next
/// quest, as the card's reward effects move the line on.
pub fn staged_book(stages: &[QuestStage]) -> QuestBook {
    QuestBook {
        first: stages
            .first()
            .and_then(|stage| stage.goals.first())
            .map(|goal| goal.id.clone())
            .unwrap_or_default(),
        quests: stages
            .iter()
            .flat_map(|stage| {
                stage.goals.iter().map(|goal| QuestDef {
                    id: goal.id.clone(),
                    text: goal.text.clone(),
                    goal: goal.goal.clone(),
                    rewards: vec![stage.reward.id.clone()],
                })
            })
            .collect(),
        rewards: stages
            .iter()
            .map(|stage| QuestRewardDef {
                id: stage.reward.id.clone(),
                text: stage.reward.text.clone(),
                next: None,
            })
            .collect(),
    }
}

/// A card's two scripts (SURFACE §7.1): the base face's and the radiant face's.
#[derive(Clone, Default)]
pub struct CardScripts {
    pub base: Script,
    pub radiant: Script,
}

/// A script with no hook, no declaration and no flag.
pub fn empty_script() -> Script {
    Script::default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::PlayerId;

    #[test]
    fn activation_ids_are_made_unique_in_face_order() {
        let decl = |id: &str| ActivationDecl {
            id: id.into(),
            label: "Activate".into(),
            uses: ActivationUses::Count(1),
            cost: None,
            targets: vec![],
            modes: vec![],
            can_activate: None,
            has: None,
            run: hook(|_ctx| vec![]),
        };
        let script = Script {
            activations: vec![decl("power"), decl("other"), decl("power")],
            ..Script::default()
        };
        let ids: Vec<String> = activation_decls(&script).into_iter().map(|d| d.id).collect();
        assert_eq!(ids, ["power", "other", "power#2"]);
        assert_eq!(activation_hook("power#2"), "activation:power#2");
        assert_eq!(
            serde_json::to_string(&ActivationUses::Unlimited).unwrap(),
            "\"unlimited\""
        );
        assert_eq!(
            serde_json::from_str::<ActivationUses>("3").unwrap(),
            ActivationUses::Count(3)
        );
    }

    #[test]
    fn a_context_is_a_sink_and_hooks_may_draw() {
        let mut state = crate::state::GameState {
            seed: "s".into(),
            ..serde_json::from_value(serde_json::json!({
                "seed": "s", "rngCursor": 0, "turn": 0, "active": "p1", "phase": "setup",
                "players": { "p1": serde_json::to_value(crate::state::create_player_state()).unwrap(),
                             "p2": serde_json::to_value(crate::state::create_player_state()).unwrap() },
                "pending": null, "triggerQueue": [], "declaredAttack": null, "work": [], "workCursor": 0,
                "echoQueue": [], "dispatch": [], "delayed": [],
                "counters": { "drawn": 0, "played": 0, "destroyed": 0, "exiled": 0 },
                "transientDefs": {}, "reserved": [], "mulliganed": [], "result": null,
                "nextId": 1, "nextSeq": 1, "applied": []
            }))
            .unwrap()
        };
        let mut events = Vec::new();
        let mut rng = Rng::new("golden", 0);
        let sink = EngineSink::new(&mut state, &mut events, &mut rng);
        let mut ctx = EffectContext::new(sink, PlayerId::P1);
        let drawing = hook(|ctx| {
            let _ = ctx.rng.coin();
            vec![Effect::new("noop", |ctx| ctx.state.turn += 1)]
        });
        let effects = drawing(&mut ctx);
        for effect in &effects {
            (effect.apply)(&mut ctx);
        }
        fn turn_of(sink: &EngineSink<'_>) -> i32 {
            sink.state.turn
        }
        assert_eq!(turn_of(&ctx), 1);
        assert_eq!(ctx.rng.cursor(), 1);
    }
}
