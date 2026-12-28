//! Heroic (R5865020): a mode declaration (R81) of options and `MIGHTY`, Mighty at the Embiggen price.
//! R5865400: a non-mana premium; R5865401: unlocked in hand; R5865403: the options it resolved with.

use serde::{Deserialize, Serialize};

use crate::params::declared_or;
use crate::script::{ConditionalKeywordsHook, Effect, EffectContext, EngineSink, HasHook, HookArgs};
use crate::state::{CardInstance, GameState, find_instance_mut};
use crate::wire::{GameEvent, HeroicView, Keyword, ModeDecl, PlayerId, PromptKind, opponent_of};

pub const MIGHTY: &str = "mighty";

/// R5865400, R5865401: a face's Mighty terms beyond a mana premium (`StaticFlags.mighty`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct MightyTerms {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tribute: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discard_hand: Option<bool>,
    /// R9131002 (VG #54 Viola): the play discards its player's deck.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discard_deck: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unlucky: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub letters: Option<String>,
    /// With `letters`: "you or your opponent".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub either_player: Option<bool>,
    /// R7760030: Books its controller played this game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub books: Option<i32>,
    /// R9663050: hits of 1 or more damage its controller's cards have dealt this game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hits: Option<i32>,
    /// R7760030: played by Flashback, from its graveyard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flashback: Option<bool>,
    /// R7760030: while its controller's deck is empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub empty_deck: Option<bool>,
    /// R7760030: always.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub always: Option<bool>,
    /// R8513000, R767000: met terms only open the Mighty play, as before #8513; only ever `Some(true)`, set by
    /// the scripts kept for the versions before it (`optional_mighty`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub optional: Option<bool>,
    /// R8907000, R767000: `unlucky` counts no failed chance roll; only ever `Some(true)`, in kept scripts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rolled_only: Option<bool>,
}

impl MightyTerms {
    /// R7760010, R7760030: terms that open the Mighty play in a hand.
    pub fn open_in_hand(&self) -> bool {
        self.unlucky.is_some()
            || self.letters.is_some()
            || self.books.is_some()
            || self.hits.is_some()
            || self.empty_deck.is_some()
            || self.always.is_some()
    }
}

/// R5865401, R5865403: a Heroic card's progress in hand, then the options it resolved with.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct HeroicMemory {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub unlucky: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub spelled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub options: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub mighty: Option<bool>,
    /// R8513000: the Mighty mark (`mighty`, in hand) forces the Mighty play when it asks no premium; a mark
    /// without it, which the scripts kept for before #8513 give (R767000), only opens it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub forced: Option<bool>,
}

/// The options, then `MIGHTY`.
pub fn heroic_modes(options: &[&str]) -> ModeDecl {
    ModeDecl {
        kind: PromptKind::Mode,
        options: options
            .iter()
            .map(|option| option.to_string())
            .chain(std::iter::once(MIGHTY.to_string()))
            .collect(),
    }
}

/// `MIGHTY` alone when embiggened, the rest otherwise; a declaration without it is unchanged.
pub fn as_declared(decl: ModeDecl, card: &CardInstance) -> ModeDecl {
    if !decl.options.iter().any(|option| option == MIGHTY) {
        return decl;
    }
    let mighty = card.embiggened == Some(true);
    ModeDecl {
        options: decl
            .options
            .into_iter()
            .filter(|option| (option == MIGHTY) == mighty)
            .collect(),
        ..decl
    }
}

/// Embiggened, Mountaintop Garden's stamp included (R5109000).
pub fn mighty(ctx: &EffectContext<'_>) -> bool {
    ctx.embiggened
}

/// Every option when Mighty, else the one declared, in printed order.
pub fn heroic_options(ctx: &EffectContext<'_>, options: &[&str]) -> Vec<String> {
    let mighty = mighty(ctx);
    options
        .iter()
        .filter(|option| mighty || ctx.modes.iter().any(|mode| mode == *option))
        .map(|option| option.to_string())
        .collect()
}

/// R5865403: `heroic_options`' effects, each option's after its `heroicOption` cue.
pub fn heroic_option_effects(
    ctx: &EffectContext<'_>,
    options: &[&str],
    mut each: impl FnMut(&str) -> Vec<Effect>,
) -> Vec<Effect> {
    let mighty = mighty(ctx);
    let mut out: Vec<Effect> = Vec::new();
    for option in heroic_options(ctx, options) {
        out.push(option_cue(&option, mighty));
        out.extend(each(&option));
    }
    out
}

/// R5865403: the `heroicOption` cue for one option of the running card.
pub fn option_cue(option: &str, mighty: bool) -> Effect {
    let option = option.to_string();
    Effect::new("heroicOption", move |ctx| {
        let (instance_id, def_id) = ctx.named_card();
        let player = ctx.controller;
        push_cue(
            &mut ctx.sink,
            GameEvent::HeroicOption {
                player,
                instance_id,
                def_id,
                option: option.clone(),
                mighty: mighty.then_some(true),
            },
        );
    })
}

pub fn option_taken_cue(option: &str, random: bool) -> Effect {
    let option = option.to_string();
    Effect::new("optionTaken", move |ctx| {
        let (instance_id, def_id) = ctx.named_card();
        let player = ctx.controller;
        push_cue(
            &mut ctx.sink,
            GameEvent::OptionTaken {
                player,
                instance_id,
                def_id,
                option: option.clone(),
                random: random.then_some(true),
            },
        );
    })
}

/// A client cue: withheld from the trigger loop and the loop cap's count (R2652001, R5189000).
pub(crate) fn push_cue(sink: &mut EngineSink<'_>, event: GameEvent) {
    sink.events.push(event);
    let at = sink.events.len() - 1;
    crate::triggers::withhold_report(sink, at);
    crate::loop_cap::leave_uncounted(sink);
}

/// Whether the card resolved with `option` (Mighty: every one).
pub fn has_option(card: &CardInstance, option: &str) -> bool {
    card.heroic
        .as_ref()
        .and_then(|memory| memory.options.as_ref())
        .is_some_and(|options| options.iter().any(|kept| kept == option))
}

/// An Activate's `has` for an ability `option` grants.
pub fn granted_by(option: &'static str) -> HasHook {
    std::sync::Arc::new(move |args: HookArgs<'_>| has_option(args.self_, option))
}

/// `conditional_keywords` for keywords options grant, each `(option, keywords)`.
pub fn keywords_by_option(table: Vec<(&'static str, Vec<Keyword>)>) -> ConditionalKeywordsHook {
    std::sync::Arc::new(move |args: HookArgs<'_>| {
        table
            .iter()
            .filter(|(option, _)| has_option(args.self_, option))
            .flat_map(|(_, keywords)| keywords.iter().cloned())
            .collect()
    })
}

/// §10.5 step 5: a Heroic face's options run now, kept on the card as it resolves (R5865403).
pub(crate) fn record_options(state: &mut GameState, instance_id: &str, modes: &[String]) {
    let Some(card) = crate::state::find_instance(state, instance_id) else {
        return;
    };
    let Some(decl) = crate::scripts::script_of(state, card)
        .modes
        .iter()
        .find(|decl| decl.options.iter().any(|option| option == MIGHTY))
        .cloned()
    else {
        return;
    };
    let mighty = card.embiggened == Some(true);
    let options: Vec<String> = decl
        .options
        .into_iter()
        .filter(|option| option != MIGHTY && (mighty || modes.contains(option)))
        .collect();
    if let Some(card) = find_instance_mut(state, instance_id) {
        let memory = card.heroic.get_or_insert_with(HeroicMemory::default);
        memory.options = Some(options);
        memory.mighty = mighty.then_some(true);
    }
}

/// The running face's terms, if it prints any.
pub fn mighty_terms(state: &GameState, card: &CardInstance) -> Option<MightyTerms> {
    crate::scripts::flags_of(state, card).mighty.clone()
}

pub fn has_mighty_terms(state: &GameState, card: &CardInstance) -> bool {
    mighty_terms(state, card).is_some()
}

const MIGHTY_UNLUCKY_KEY: &str = "unlucky";
const MIGHTY_BOOKS_KEY: &str = "books";
const MIGHTY_HITS_KEY: &str = "instances";
const MIGHTY_TRIBUTE_KEY: &str = "tribute";

/// R5865754: the Unlucky count its terms ask, moved as tunes moved its `unlucky`.
pub fn mighty_unlucky_needed(state: &GameState, card: &CardInstance) -> Option<i32> {
    mighty_terms(state, card)?
        .unlucky
        .map(|flag| declared_or(state, card, MIGHTY_UNLUCKY_KEY, flag))
}

/// R5865401: whether its terms leave the Mighty play open now (none: open); R7782008 for a marked one.
pub fn mighty_open(state: &GameState, card: &CardInstance) -> bool {
    let Some(terms) = mighty_terms(state, card) else {
        return true;
    };
    let memory = card.heroic.as_ref();
    if card.zone.z() == crate::wire::ZoneName::Hand && memory.and_then(|memory| memory.mighty) == Some(true) {
        return true;
    }
    let seen = memory.and_then(|memory| memory.unlucky).unwrap_or(0);
    let spelled = memory.and_then(|memory| memory.spelled) == Some(true);
    if terms.always == Some(true) {
        return true;
    }
    mighty_unlucky_needed(state, card).is_none_or(|need| seen >= need)
        && (terms.letters.is_none() || spelled)
        && mighty_books_needed(state, card).is_none_or(|need| books_played(state, card.controller) >= need)
        && mighty_hits_needed(state, card).is_none_or(|need| hits_dealt(state, card.controller) >= need)
        && (terms.empty_deck != Some(true) || state.players[card.controller].library.is_empty())
        && (terms.flashback != Some(true) || matches!(card.zone, crate::wire::Zone::Graveyard { .. }))
}

/// R8513000: whether the Mighty play is its only one: its terms a condition now met (R5865401,
/// R7760030) or a forced Mighty mark in hand (R7782008), and the Mighty play asking nothing the
/// normal one does not (no Tribute, no discarded hand or deck, no more mana). A Garden's Radiant price is no Mighty.
pub fn mighty_forced(state: &GameState, card: &CardInstance) -> bool {
    let terms = mighty_terms(state, card);
    if terms.is_none() && !crate::play_choices::has_embiggen_price(state, card) {
        return false;
    }
    let met = terms.as_ref().is_some_and(|terms| {
        (terms.open_in_hand() || terms.flashback == Some(true))
            && terms.optional != Some(true)
            && mighty_open(state, card)
    });
    let memory = card.heroic.as_ref();
    let marked = card.zone.z() == crate::wire::ZoneName::Hand
        && memory.and_then(|memory| memory.mighty) == Some(true)
        && memory.and_then(|memory| memory.forced) == Some(true);
    if !met && !marked {
        return false;
    }
    let stamped = |mighty: bool| CardInstance {
        embiggened: Some(mighty),
        ..card.clone()
    };
    let (normal, mighty) = (stamped(false), stamped(true));
    mighty_tribute(state, &mighty) == 0
        && !mighty_discards_hand(state, &mighty)
        && !mighty_discards_deck(state, &mighty)
        && crate::mana::play_cost(state, &mighty) <= crate::mana::play_cost(state, &normal)
}

/// R8513000, R767000: `scripts` with every face's Mighty terms marked `optional`, for the scripts kept for
/// the versions before #8513.
pub fn optional_mighty(mut scripts: crate::script::CardScripts) -> crate::script::CardScripts {
    for face in [&mut scripts.base, &mut scripts.radiant] {
        if let Some(terms) = face.static_flags.as_mut().and_then(|flags| flags.mighty.as_mut()) {
            terms.optional = Some(true);
        }
    }
    scripts
}

/// R8907000, R767000: `scripts` marked `rolled_only`, for versions before #8907.
pub fn rolled_only_mighty(mut scripts: crate::script::CardScripts) -> crate::script::CardScripts {
    for face in [&mut scripts.base, &mut scripts.radiant] {
        if let Some(terms) = face.static_flags.as_mut().and_then(|flags| flags.mighty.as_mut()) {
            terms.rolled_only = Some(true);
        }
    }
    scripts
}

/// R7760030: the Books its terms ask, tuned as `books`.
pub fn mighty_books_needed(state: &GameState, card: &CardInstance) -> Option<i32> {
    mighty_terms(state, card)?
        .books
        .map(|flag| declared_or(state, card, MIGHTY_BOOKS_KEY, flag))
}

/// R7760030: the Books `player` played this game.
pub fn books_played(state: &GameState, player: PlayerId) -> i32 {
    state.players[player]
        .game_log
        .as_ref()
        .and_then(|log| log.played_by_tag.get(&crate::wire::Tag::Book).copied())
        .unwrap_or(0)
}

pub fn mighty_hits_needed(state: &GameState, card: &CardInstance) -> Option<i32> {
    mighty_terms(state, card)?
        .hits
        .map(|flag| declared_or(state, card, MIGHTY_HITS_KEY, flag))
}

pub fn hits_dealt(state: &GameState, player: PlayerId) -> i32 {
    state.players[player].hits_dealt.unwrap_or(0)
}

/// R9663050: once a hit is counted, or while a card in the game has `StaticFlags.counts_hits` on either face.
fn counts_hits(state: &GameState) -> bool {
    state.players.p1.hits_dealt.is_some()
        || state.players.p2.hits_dealt.is_some()
        || (state.may_have(crate::texts::Feature::counts_hits)
            && crate::state::every_instance(state).any(|card| {
                let scripts = crate::scripts::scripts_ref(state, &card.def_id);
                [&scripts.base, &scripts.radiant]
                    .into_iter()
                    .any(|script| script.flags().counts_hits == Some(true))
            }))
}

pub(crate) fn note_hit(state: &mut GameState, source: &CardInstance) {
    if counts_hits(state) {
        let player = source.controller;
        state.players[player].hits_dealt = Some(hits_dealt(state, player) + 1);
    }
}

/// R5865400: the Tribute a Mighty-stamped card adds, else 0; R5865754: tuned `tribute`.
pub fn mighty_tribute(state: &GameState, card: &CardInstance) -> i32 {
    if card.embiggened != Some(true) {
        return 0;
    }
    mighty_terms(state, card)
        .and_then(|terms| terms.tribute)
        .map_or(0, |flag| declared_or(state, card, MIGHTY_TRIBUTE_KEY, flag))
        .max(0)
}

/// R5865400: whether a Mighty-stamped card's play discards its player's hand.
pub fn mighty_discards_hand(state: &GameState, card: &CardInstance) -> bool {
    card.embiggened == Some(true)
        && mighty_terms(state, card).and_then(|terms| terms.discard_hand) == Some(true)
}

/// R9131002
pub fn mighty_discards_deck(state: &GameState, card: &CardInstance) -> bool {
    card.embiggened == Some(true)
        && mighty_terms(state, card).and_then(|terms| terms.discard_deck) == Some(true)
}

/// R5865400: §10.5 step 2's discard, every hand card but those the play keeps, in hand order (R31).
pub(crate) fn pay_mighty_discard(sink: &mut EngineSink<'_>, player: PlayerId, keep: &[String]) {
    let hand: Vec<CardInstance> = sink.state.players[player]
        .hand
        .iter()
        .filter(|card| !keep.contains(&card.id))
        .cloned()
        .collect();
    for card in &hand {
        crate::effects::move_::discard_from_hand(sink, card);
    }
}

/// R5865401: leaving a hand ends what it counted there, and R7782008's Mighty mark, a hand card's; R9686001:
/// and its Bind.
pub(crate) fn end_hand_stay(card: &mut CardInstance) {
    crate::bind::unbind(card);
    if let Some(memory) = card.heroic.as_mut() {
        memory.unlucky = None;
        memory.spelled = None;
        memory.mighty = None;
        memory.forced = None;
        if *memory == HeroicMemory::default() {
            card.heroic = None;
        }
    }
}

/// R5865401: whether words hold every letter, any case.
pub fn spells(text: &str, letters: &str) -> bool {
    let text = text.to_lowercase();
    letters
        .chars()
        .filter(|letter| letter.is_alphabetic())
        .all(|letter| text.contains(letter.to_ascii_lowercase()))
}

/// R7759000: the words a play spells letters with, as R4154100 reads Profe Yates's: its name and its played
/// face's printed text (numbers filled at their printed values), read together.
pub fn played_words(state: &GameState, card: &CardInstance) -> String {
    let face = if card.radiant {
        crate::wire::FaceKind::Radiant
    } else {
        crate::wire::FaceKind::Base
    };
    let def = crate::catalog::def_of(Some(state), &card.def_id);
    format!("{} {}", def.name, crate::wire::fill_params(def, face, None))
}

/// R5865401: a play counted at §10.5 step 4 opens a letters Mighty in either hand it may reach.
pub(crate) fn note_play(state: &mut GameState, player: PlayerId, card: &CardInstance, face_down: bool) {
    let words = played_words(state, card);
    for side in [player, opponent_of(player)] {
        let opened: Vec<String> = state.players[side]
            .hand
            .iter()
            .filter(|held| held.id != card.id)
            .filter(|held| {
                mighty_terms(state, held).is_some_and(|terms| {
                    let reaches = side == player || (terms.either_player == Some(true) && !face_down);
                    reaches
                        && terms
                            .letters
                            .as_deref()
                            .is_some_and(|letters| spells(&words, letters))
                })
            })
            .map(|held| held.id.clone())
            .collect();
        for id in opened {
            if let Some(held) = find_instance_mut(state, &id) {
                held.heroic.get_or_insert_with(HeroicMemory::default).spelled = Some(true);
            }
        }
    }
}

/// R5865401: an Unlucky outcome of `player`'s counts on each of their hand cards counting them.
pub(crate) fn count_unlucky_in_hand(state: &mut GameState, player: PlayerId) {
    let counting: Vec<String> = state.players[player]
        .hand
        .iter()
        .filter(|held| mighty_terms(state, held).is_some_and(|terms| terms.unlucky.is_some()))
        .map(|held| held.id.clone())
        .collect();
    for id in counting {
        if let Some(held) = find_instance_mut(state, &id) {
            let memory = held.heroic.get_or_insert_with(HeroicMemory::default);
            memory.unlucky = Some(memory.unlucky.unwrap_or(0) + 1);
        }
    }
}

/// Whether any card of the game counts Unlucky outcomes in hand, on either face (R5865402's gate).
pub fn game_counts_unlucky(state: &GameState) -> bool {
    any_unlucky_terms(state, |_| true)
}

/// R8907000: `game_counts_unlucky`, failed chance rolls included.
pub fn game_counts_failed_rolls(state: &GameState) -> bool {
    any_unlucky_terms(state, |terms| terms.rolled_only != Some(true))
}

/// Whether a card of the game has `unlucky` terms `keep` passes, on either face.
fn any_unlucky_terms(state: &GameState, keep: fn(&MightyTerms) -> bool) -> bool {
    crate::state::every_instance(state).any(|card| {
        let scripts = crate::scripts::scripts_ref(state, &card.def_id);
        [&scripts.base, &scripts.radiant].into_iter().any(|script| {
            script
                .flags()
                .mighty
                .as_ref()
                .is_some_and(|terms| terms.unlucky.is_some() && keep(terms))
        })
    })
}

/// R5865401, R5865403: its Heroic state as `viewer` sees it; progress in hand to its holder alone.
pub fn heroic_view(state: &GameState, card: &CardInstance, viewer: PlayerId) -> Option<HeroicView> {
    let memory = card.heroic.clone().unwrap_or_default();
    let mut view = HeroicView {
        options: memory.options,
        mighty: memory.mighty,
        ..HeroicView::default()
    };
    if let crate::wire::Zone::Hand { player } = card.zone
        && player == viewer
        && let Some(terms) = mighty_terms(state, card)
    {
        let probe = CardInstance {
            embiggened: Some(true),
            ..card.clone()
        };
        let tribute = crate::play_choices::tribute_cost_of(state, &probe);
        view.tribute = (tribute > 0).then_some(tribute);
        view.discards_hand = terms.discard_hand.filter(|discards| *discards);
        view.discards_deck = terms.discard_deck.filter(|discards| *discards);
        view.unlucky = terms.unlucky.map(|_| memory.unlucky.unwrap_or(0));
        view.unlucky_needed = mighty_unlucky_needed(state, card);
        view.letters = terms.letters.clone();
        view.unlocked = terms
            .open_in_hand()
            .then(|| mighty_open(state, card))
            .filter(|open| *open);
    }
    (view != HeroicView::default()).then_some(view)
}
