//! Running a card's script (SURFACE §4). `cast_card` enters §10.5's pipeline (`play_steps.rs`) directly
//! (SURFACE §6.6).

use std::sync::Arc;

use indexmap::IndexMap;
use serde_json::Value;

use crate::script::{Effect, EffectContext, EffectExpand, EffectPart, Hook, Memo, Script};
use crate::state::{CardInstance, GameState, find_instance, find_instance_mut};
use crate::wire::{CardType, PlayerId, Selection, ZoneName};

/// Declared in `script.rs` (SURFACE §6.5).
pub use crate::script::EngineSink;

/// Context inputs beyond the card.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HookOptions {
    pub controller: Option<PlayerId>,
    pub targets: Option<Vec<Selection>>,
    pub modes: Option<Vec<String>>,
    pub data: Option<IndexMap<String, Value>>,
    /// R8517000: the event, in the action's list, this run answers (a Cry's `cardPlayed`, a Death's
    /// `destroyed`, a trigger's queuing event); `None` leaves it to `causes::open_card`.
    pub parent: Option<usize>,
}

/// A Cry's mana as the play began, kept in the card's data across pauses.
pub const MANA_BEFORE_PLAY_KEY: &str = "__manaBeforePlay";

/// The context borrows the sink; `self_` is copied in.
pub fn make_context<'b>(
    sink: &'b mut EngineSink<'_>,
    self_: Option<&CardInstance>,
    options: HookOptions,
) -> EffectContext<'b> {
    let mana_before_play = options
        .data
        .as_ref()
        .and_then(|data| data.get(MANA_BEFORE_PLAY_KEY))
        .and_then(Value::as_i64)
        .map(|mana| mana as i32);
    // R136: this script's event window opens here, the one place every context (resumed too) is built.
    let events_from = sink.events.len();
    // R174: every field card's stay as this script begins.
    let exits_from = Some(crate::stays::exit_mark(sink.state));
    // R98: a run begun in the resolving zone is the resolving card's while it stays.
    let self_resolving = if self_.is_some_and(|card| card.zone.z() == ZoneName::Resolving) {
        Some(true)
    } else {
        None
    };
    let controller = options
        .controller
        .or(self_.map(|card| card.controller))
        .unwrap_or(sink.state.active);
    // R1850000: the face of the text it runs (a copier's copied one).
    let radiant = self_.is_some_and(|card| crate::subsystems::unit_text::text_def_of(card).1);
    // B2.7, B3.4: its X as Degrade and Upgrade tuned it (`tuning.xOf`), at most `X_CEILING` (R7372001).
    let x = self_.map_or(0, |card| crate::mana::counted_x(sink.state, card));
    let embiggened = self_.and_then(|card| card.embiggened).unwrap_or(false);
    let mut sink = sink.reborrow();
    // R8517000: this list's frame in the action's causes, its card the source.
    let frame_at = crate::causes::open_card(&mut sink, self_.map(|card| card.id.clone()), options.parent);
    // R5432000: the fuzz monitor's run record (`testkit::seams`).
    #[cfg(feature = "testkit")]
    let run_from = crate::testkit::seams::open_span(&sink);
    EffectContext {
        sink,
        events_from,
        exits_from,
        chosen_from: None,
        event_stay: None,
        summoned: None,
        draw_tally: crate::catalog::DrawTally::new(),
        self_resolving,
        controller,
        self_: self_.cloned(),
        def_id: None,
        radiant,
        targets: options.targets.unwrap_or_default(),
        modes: options.modes.unwrap_or_default(),
        x,
        embiggened,
        data: options.data.unwrap_or_default(),
        mana_before_play,
        #[cfg(feature = "testkit")]
        run_from,
        frame_at,
    }
}

/// R216: once a state check ends the game, the rest of the list does not resolve (§2.5).
pub fn apply_effects(effects: &[Effect], ctx: &mut EffectContext<'_>) {
    for effect in effects {
        // R3925000: nor once the loop cap stops card text.
        if ctx.state.result.is_some() || crate::loop_cap::capped(&ctx.sink) {
            return;
        }
        (effect.apply)(ctx);
    }
}

/// A composed list's part (`Effect.expand`), built when reached (R102); pausable inside
/// `prompts.applyResumable`.
pub fn lazy_part(
    kind: &'static str,
    expand: impl Fn(&mut EffectContext<'_>, &Memo) -> EffectPart + Send + Sync + 'static,
) -> Effect {
    let expand: EffectExpand = Arc::new(expand);
    let building = Arc::clone(&expand);
    Effect {
        kind,
        apply: Arc::new(move |ctx: &mut EffectContext<'_>| {
            let part = building(ctx, &None);
            apply_effects(&part.effects, ctx);
        }),
        expand: Some(expand),
    }
}

/// Effect-list hooks `run_hook` runs by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HookName {
    Cry,
    Death,
    StartOfGame,
    StartOfTurn,
    StartOfOpponentTurn,
    EndOfTurn,
    Activate,
    OnPlayHook,
}

impl HookName {
    /// Its `Script` key.
    pub fn as_str(self) -> &'static str {
        match self {
            HookName::Cry => "cry",
            HookName::Death => "death",
            HookName::StartOfGame => "startOfGame",
            HookName::StartOfTurn => "startOfTurn",
            HookName::StartOfOpponentTurn => "startOfOpponentTurn",
            HookName::EndOfTurn => "endOfTurn",
            HookName::Activate => "activate",
            HookName::OnPlayHook => "onPlayHook",
        }
    }
}

/// `Script.activate` is no hook here (SURFACE §7.2).
fn hook_of(script: &Script, name: HookName) -> Option<Hook> {
    script.hook_named(name.as_str()).cloned()
}

/// Run a card's hook (`cry` is a spell's on-resolve too, §10.9) all at once, so only where nothing can
/// prompt; else `prompts.runHookResumable`, or `prompts.runStartOfGame` for start-of-game clauses (R151,
/// R113, §10.9).
pub fn run_hook(sink: &mut EngineSink<'_>, instance: &CardInstance, name: HookName, options: HookOptions) {
    let Some(hook) = hook_of(&crate::scripts::script_of(sink.state, instance), name) else {
        return;
    };
    let mut ctx = make_context(sink, Some(instance), options);
    let effects = hook(&mut ctx);
    apply_effects(&effects, &mut ctx);
}

/// `afterward: "exile"` (R453).
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum CastAfterward {
    Exile,
}

/// How a cast is made beyond R70's defaults (B5 E12; R452, R453):
///
/// - `random`: its caster's choices made at random (R452).
/// - `targetEnemies`: picks aimed by their declaration (R656), as the enchantment's (E39).
/// - `afterward: "exile"`: a Spell lands in exile at §10.5 step 7 (Classic #56, R453).
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CastOptions {
    pub controller: Option<PlayerId>,
    pub targets: Option<Vec<Selection>>,
    pub modes: Option<Vec<String>>,
    pub data: Option<IndexMap<String, Value>>,
    pub random: Option<bool>,
    pub target_enemies: Option<bool>,
    /// R1850004: target picks on its caster's side only.
    pub friends_only: Option<bool>,
    pub afterward: Option<CastAfterward>,
    /// MD-B22, R946: a named legal pick for the first target declaration.
    pub aim_at: Option<String>,
    /// R3920001: a cast from the deck, no play (`deck_cast.rs`).
    pub from_deck: Option<bool>,
    /// R5865010: a Cast on Discard, no play (`discard_cast.rs`).
    pub from_discard: Option<bool>,
}

/// R70: a free cast that counts as a play (cost paid 0) and uses Echo: §10.5's pipeline past steps 1 and 2
/// (#64 at step 3, step 4's `cardPlayed` and Echo, R178, #38 and #78 at step 5, steps 6 and 7, R117). Inside
/// another effect (§2.4's draw, #95) it settles nothing, but step 4 is a window (R70, R17): traps answer, and
/// a state check follows each cast-on-draw cast (§4.5, R59).
pub fn cast_card(sink: &mut EngineSink<'_>, instance: &CardInstance, options: CastOptions) {
    crate::play_steps::cast_through_pipeline(sink, instance, options);
}

/// §5.1, R155: at §10.5 step 7, flag a Spell (not a Unit, #13, R153) whose resolving face has an `endOfTurn`
/// hook (#23, #24, #31; all Spell text if fused, R3806002) and that lands in the **graveyard** (#39 exiles
/// itself). `turn.cleanup` clears it (R153).
pub fn flag_return_to_hand_at_end_of_turn(state: &mut GameState, instance_id: &str) {
    let Some(card) = find_instance(state, instance_id) else {
        return;
    };
    if card.zone.z() != ZoneName::Graveyard {
        return;
    }
    if crate::faces::card_type_of(state, card) != CardType::Spell {
        return;
    }
    if crate::scripts::script_of(state, card).end_of_turn.is_none() {
        return;
    }
    // R3806002: end-of-turn text partly a permanent's works from the field alone (R153): no return.
    if !crate::subsystems::fuse::end_of_turn_is_spell_text(state, &card.def_id, card.radiant) {
        return;
    }
    if let Some(card) = find_instance_mut(state, instance_id) {
        card.return_to_hand_at_end_of_turn = Some(true);
    }
}

/// R429, R766: a `returnKeepsPrice` Spell's (#31) climb from its returns, mirrored in `costMod`; R766 clears
/// it in the graveyard, so step 7 rewrites it (`note_return_price`). Memory like R178's `@exileOnLanding`,
/// living as long as R155's flag (R78).
pub const RETURN_PRICE_KEY: &str = "@returnPrice";

/// R429, R766: note `price` on a card step 7 flagged (R155) whose script asks (others get only R766's
/// reset); 0 writes nothing, so a never-climbing #31 hashes as before.
pub fn note_return_price(state: &mut GameState, instance_id: &str, price: i32) {
    if price == 0 {
        return;
    }
    let Some(card) = find_instance(state, instance_id) else {
        return;
    };
    if card.return_to_hand_at_end_of_turn != Some(true) {
        return;
    }
    if crate::scripts::script_of(state, card).flags().return_keeps_price != Some(true) {
        return;
    }
    if let Some(card) = find_instance_mut(state, instance_id) {
        card.memory
            .insert(RETURN_PRICE_KEY.to_string(), Value::from(price));
    }
}

/// R429, R766: add `amount` to `card`'s noted climb (`setCostMod`'s `returnPrice`).
pub fn add_return_price(card: &mut CardInstance, amount: i32) {
    let price = crate::query::return_price_of(card) + amount;
    if price == 0 {
        forget_return_price(card);
    } else {
        card.memory
            .insert(RETURN_PRICE_KEY.to_string(), Value::from(price));
    }
}

pub fn forget_return_price(card: &mut CardInstance) {
    card.memory.shift_remove(RETURN_PRICE_KEY);
}
