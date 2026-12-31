//! Stat and keyword layers (SPEC §10.4). Always computed on read, never stored.

use std::borrow::Cow;
use std::cell::OnceCell;

use serde::{Deserialize, Serialize};

use crate::brittle_count::active_brittle_count;
use crate::catalog::def_of;
use crate::config::{BACKROW_ZONES, FIENDER_STATS_MODE, RADIANT_FALLBACK_FACTOR, UNIT_ZONES};
use crate::script::{AuraEntry, AuraHook, HookArgs, Log2Utility, StatMod};
use crate::state::{CardInstance, GameState, ModifierKind, Position};
use crate::texts::Feature;
use crate::tuning::tuned_keywords;
use crate::views::Views;
use crate::wire::{
    AttackHealth, CardDef, CardFace, CardType, Keyword, KeywordKind, PLAYER_IDS, PlayerId, Row, Tag, Zone,
    armor_of, has_keyword,
};

/// §10.4: a unit's layered stats and keywords, which `view_for` turns into `wire::UnitView`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UnitView {
    pub attack: i32,
    pub max_health: i32,
    pub health: i32,
    pub keywords: Vec<Keyword>,
    pub armor: i32,
    pub position: Position,
}

/// `face_of`'s answer: the printed face as lasting changes leave it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FaceStats {
    pub attack: i32,
    pub health: i32,
    pub keywords: Vec<Keyword>,
}

/// `stats_with_buffs`' answer: §10.4 layers 1 to 4, unfloored.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BuffedStats {
    pub attack: i32,
    pub max_health: i32,
}

/// R349: a summon's X/X on the face worn: a `radiantFallback` card made Radiant doubles it, else X on both
/// (§7).
pub fn worn_stats_override(def: &CardDef, instance: &CardInstance) -> Option<AttackHealth> {
    instance
        .stats_override
        .map(|stats| worn_summon_stats(def, instance.radiant, stats))
}

/// R349: a summon's `stats` as a card of `def` on that face wears them.
pub(crate) fn worn_summon_stats(def: &CardDef, radiant: bool, stats: AttackHealth) -> AttackHealth {
    if !radiant || def.radiant_fallback != Some(true) {
        return stats;
    }
    AttackHealth {
        attack: RADIANT_FALLBACK_FACTOR * stats.attack,
        health: RADIANT_FALLBACK_FACTOR * stats.health,
    }
}

/// B2.7: "+3X/+3X" stats (Classic+ #69) are multiples of the tuned X on top of the printed ones (R10343009), an
/// X-cost X at most `X_CEILING` (R7372001). A `statsOverride` wins.
fn x_stats_of(state: &GameState, face: &CardFace, instance: &CardInstance) -> Option<AttackHealth> {
    let multiples = face.x_stats?;
    let x = crate::mana::counted_x(state, instance);
    Some(AttackHealth {
        attack: face.attack.unwrap_or(0) + multiples.attack * x,
        health: face.health.unwrap_or(0) + multiples.health * x,
    })
}

/// The printed face (a skirmish's numbers for it, R9251000), radiant when the instance is (§5.2), plus B2.7's X stats and B3.4's `tuning`, which
/// stays in every zone (R78): a hand card enters so (B3.4 rule 6).
pub fn face_of(state: &GameState, instance: &CardInstance) -> FaceStats {
    let def = def_of(Some(state), &instance.def_id);
    let face = if instance.radiant { &def.radiant } else { &def.base };
    let stats = worn_stats_override(def, instance)
        .or_else(|| crate::skirmish::numbers_of(state, &instance.def_id, instance.radiant))
        .or_else(|| x_stats_of(state, face, instance));
    // R6554000: less what cancelled.
    let keywords = crate::luck::shown_face(tuned_face_keywords(state, instance), instance);
    let tuning_attack = instance
        .tuning
        .as_ref()
        .and_then(|tuning| tuning.attack)
        .unwrap_or(0);
    let tuning_health = instance
        .tuning
        .as_ref()
        .and_then(|tuning| tuning.health)
        .unwrap_or(0);
    let attack = stats.map(|stats| stats.attack).or(face.attack).unwrap_or(0);
    let health = stats.map(|stats| stats.health).or(face.health).unwrap_or(0);
    FaceStats {
        attack: attack + tuning_attack,
        health: health + tuning_health,
        keywords,
    }
}

/// R2280000: whether a definition gives the card a stat line: printed or fused (R77, R102), override or X
/// stats, or (R3542000) `stat_line_when`'s. Buffs and tuning never do.
pub fn has_stat_line(state: &GameState, instance: &CardInstance) -> bool {
    let def = def_of(Some(state), &instance.def_id);
    let face = if instance.radiant { &def.radiant } else { &def.base };
    instance.stats_override.is_some()
        || face.x_stats.is_some()
        || face.attack.is_some()
        || face.health.is_some()
        || crate::scripts::script_of(state, instance)
            .stat_line_when
            .as_ref()
            .is_some_and(|when| {
                when(crate::script::HookArgs {
                    state,
                    self_: instance,
                    radiant: instance.radiant,
                })
            })
}

/// The running face's printed keywords before tuning (§5.2, B3.4). §7: the Bread Token's printed `n` is a
/// placeholder for its X. R1850000: a copier's are its copied text's. R6554000: a face printing both Lucky
/// and Unlucky (a fusion's sum, R5359002) reads as their difference, before tuning removes either.
pub fn printed_keywords_of(state: &GameState, instance: &CardInstance) -> Vec<Keyword> {
    let (def_id, radiant) = crate::subsystems::unit_text::text_def_of(instance);
    let face = crate::faces::running_face_of(state, def_id, radiant);
    let printed = match instance.armor_override {
        None => face.keywords.clone(),
        Some(n) => face
            .keywords
            .iter()
            .map(|keyword| match keyword {
                Keyword::Armor { .. } => Keyword::Armor { n },
                other => other.clone(),
            })
            .collect(),
    };
    crate::skirmish::had_here(state, crate::luck::net_print(printed))
}

/// B3.4: the running face's keywords as tuning leaves them, before Lucky and Unlucky cancel (R6554000).
pub fn tuned_face_keywords(state: &GameState, instance: &CardInstance) -> Vec<Keyword> {
    crate::skirmish::had_here(
        state,
        tuned_keywords(printed_keywords_of(state, instance), instance),
    )
}

/// B3.3 rule 5, R385: a Brittle count in force replaces the Brittle entries with one `Brittle n`.
fn with_brittle_count(keywords: Vec<Keyword>, instance: &CardInstance) -> Vec<Keyword> {
    let Some(count) = active_brittle_count(instance) else {
        return keywords;
    };
    let mut out = keywords;
    out.retain(|keyword| keyword.kind() != KeywordKind::Brittle);
    out.push(Keyword::Brittle { n: count });
    out
}

/// §10.4 layers 1 to 4 of the keywords (none printed when Vanilla, §6.3), as a set (§6.1): a hand card's (B5
/// E38, R243).
pub fn card_keywords(state: &GameState, instance: &CardInstance) -> Vec<Keyword> {
    let mut all: Vec<Keyword> = if instance.vanilla || crate::alt_play::is_dormant(instance) {
        Vec::new()
    } else {
        face_of(state, instance).keywords
    };
    all.extend(instance.granted_keywords.iter().cloned());
    all.extend(lasting_giga(state, instance));
    // R2179001: one Temporary, written as the count it has left.
    let all = crate::temporary::with_temporary_count(&all, instance);
    crate::skirmish::had_here(state, as_set(with_brittle_count(all, instance)))
}

/// R5700060.
pub(crate) fn holds_lasting_giga(state: &GameState, player: PlayerId) -> bool {
    state.players[player]
        .mods
        .iter()
        .any(|modifier| modifier.kind == ModifierKind::GigaUnitsAndFieldSpells)
}

/// R5700060: GIGA, where its controller's `GigaUnitsAndFieldSpells` reaches a Unit or Field Spell card: on
/// the field, in hand, deck or graveyard, or resolving.
fn lasting_giga(state: &GameState, instance: &CardInstance) -> Option<Keyword> {
    let held = holds_lasting_giga(state, instance.controller);
    let reached = matches!(
        instance.zone,
        Zone::Field { .. }
            | Zone::Hand { .. }
            | Zone::Library { .. }
            | Zone::Graveyard { .. }
            | Zone::Resolving { .. }
    );
    (held
        && reached
        && matches!(
            crate::faces::card_type_of_face(state, &instance.def_id, instance.radiant),
            CardType::Unit | CardType::FieldSpell
        ))
    .then_some(Keyword::Giga)
}

/// `zones::card_at` for a unit zone: the top of its pile.
fn unit_top(state: &GameState, player: PlayerId, lane: i32) -> Option<&CardInstance> {
    let lane = usize::try_from(lane - 1).ok()?;
    state.players[player].units.get(lane)?.as_ref()?.first()
}

/// §3.2, R13: a card in a unit zone that is not the top of its pile, nor a Two-Man rear (R10343020).
fn is_dormant(state: &GameState, instance: &CardInstance) -> bool {
    let Zone::Field {
        player,
        row: Row::Units,
        lane,
    } = instance.zone
    else {
        return false;
    };
    unit_top(state, player, lane).map(|top| top.id.as_str()) != Some(instance.id.as_str())
        && !crate::zones::is_rear(state, instance)
}

/// R1859007: whether "your Units have X" reaches a card: its controller's Unit, unit row or backrow
/// (R1081000), not Vanilla (§8.10), Dormant or buried (R13, R1839000).
fn takes_player_lends(state: &GameState, instance: &CardInstance) -> bool {
    !(instance.vanilla
        || is_dormant(state, instance)
        || crate::slumber::is_slumbering(instance)
        || !crate::zones::in_units_row_or_standing(state, instance))
}

/// R1859007: the keywords `UnitsHaveKeyword` lends, while live (R1870004). R4508000: a Spell's lend skips a
/// card `immune` to Spells, read live.
fn lent_by_player(state: &GameState, instance: &CardInstance, immune: bool) -> Vec<Keyword> {
    if !takes_player_lends(state, instance) {
        return Vec::new();
    }
    state.players[instance.controller]
        .mods
        .iter()
        .filter_map(|modifier| match &modifier.kind {
            ModifierKind::UnitsHaveKeyword { keyword, from_spell }
                if crate::mana::modifier_is_live(state, modifier)
                    && !(immune && *from_spell == Some(true)) =>
            {
                Some(keyword.clone())
            }
            _ => None,
        })
        .collect()
}

/// R4586006 (IA #33): the live `UnitsAttack` sum on its controller's side, gated as `lent_by_player`.
/// R4594002: a Spell's skips an `immune` card.
fn attack_lent_by_player(state: &GameState, instance: &CardInstance, immune: bool) -> i32 {
    if !takes_player_lends(state, instance) {
        return 0;
    }
    state.players[instance.controller]
        .mods
        .iter()
        .filter(|modifier| {
            matches!(&modifier.kind, ModifierKind::UnitsAttack { .. })
                && crate::mana::modifier_is_live(state, modifier)
        })
        .map(|modifier| match modifier.kind {
            ModifierKind::UnitsAttack { amount, from_spell } => {
                if immune && from_spell == Some(true) {
                    0
                } else {
                    amount
                }
            }
            _ => 0,
        })
        .sum()
}

/// R5237007 (FvH #73): the live `UnitsStats` sum on its controller's side for the card's `tags` (absent:
/// all), gated as `lent_by_player`.
fn stats_lent_by_player(state: &GameState, instance: &CardInstance, immune: bool) -> (i32, i32) {
    if !takes_player_lends(state, instance) {
        return (0, 0);
    }
    let mods = &state.players[instance.controller].mods;
    if !mods
        .iter()
        .any(|modifier| matches!(modifier.kind, ModifierKind::UnitsStats { .. }))
    {
        return (0, 0);
    }
    let tags = crate::query::tags_of(state, instance);
    let mut lent = (0, 0);
    for modifier in mods {
        let ModifierKind::UnitsStats {
            attack,
            health,
            tags: wanted,
            from_spell,
        } = &modifier.kind
        else {
            continue;
        };
        if !crate::mana::modifier_is_live(state, modifier) || (immune && *from_spell == Some(true)) {
            continue;
        }
        if wanted
            .as_ref()
            .is_some_and(|wanted| !wanted.iter().any(|tag| tags.contains(tag)))
        {
            continue;
        }
        lent.0 += attack;
        lent.1 += health;
    }
    lent
}

/// R5237008 (FvH #95): the keywords `CardsHaveKeyword` lends, not to a Vanilla, Dormant or buried card (R13,
/// R1839000). R4508000: nor from a Spell to an `immune` one.
fn lent_to_cards(state: &GameState, instance: &CardInstance, immune: bool) -> Vec<Keyword> {
    // R7783003.
    if let Zone::Hand { player } = instance.zone {
        return state.players[player]
            .mods
            .iter()
            .filter_map(|modifier| match &modifier.kind {
                ModifierKind::HandHasKeyword { keyword }
                    if crate::mana::modifier_is_live(state, modifier) =>
                {
                    Some(keyword.clone())
                }
                _ => None,
            })
            .collect();
    }
    let reached = match instance.zone {
        Zone::Field { .. } => {
            !(is_dormant(state, instance)
                || crate::slumber::is_slumbering(instance)
                || crate::zones::is_buried(state, instance))
        }
        Zone::Resolving { player } => player == instance.controller,
        _ => false,
    };
    if !reached || instance.vanilla {
        return Vec::new();
    }
    state.players[instance.controller]
        .mods
        .iter()
        .filter_map(|modifier| match &modifier.kind {
            ModifierKind::CardsHaveKeyword { keyword, from_spell }
                if crate::mana::modifier_is_live(state, modifier)
                    && !(immune && *from_spell == Some(true)) =>
            {
                Some(keyword.clone())
            }
            _ => None,
        })
        .collect()
}

/// Permanents whose aura is in play, lane order per side (§10.4 layer 5); face-down ones sleep (R1487000).
pub(crate) fn aura_sources(state: &GameState) -> Vec<&CardInstance> {
    aura_sources_where(state, |_| true)
}

/// `aura_sources` whose text declares `feature`; none, without a walk, in a game holding no such card.
pub(crate) fn aura_sources_with(state: &GameState, feature: Feature) -> Vec<&CardInstance> {
    if !state.may_have(feature) {
        return Vec::new();
    }
    aura_sources_where(state, |card| crate::scripts::declares(state, card, feature))
}

/// `aura_sources` that `keep` keeps, asked first: whether a backrow card's text sleeps is the dearer read.
fn aura_sources_where(state: &GameState, keep: impl Fn(&CardInstance) -> bool) -> Vec<&CardInstance> {
    let mut sources: Vec<&CardInstance> = Vec::new();
    each_aura_source(state, keep, |_, card| sources.push(card));
    sources
}

/// Where a side holds an aura source, by its place in the row.
#[derive(Clone, Copy)]
pub(crate) enum SourceAt {
    Unit(PlayerId, usize),
    Carried(PlayerId, usize),
    Backrow(PlayerId, usize),
    /// R10343020: a Two-Man rear: its row, zone and place beneath the top.
    Rear(PlayerId, Row, usize, usize),
}

impl SourceAt {
    fn card(self, state: &GameState) -> Option<&CardInstance> {
        match self {
            SourceAt::Unit(player, at) => state.players[player].units.get(at)?.as_ref()?.first(),
            SourceAt::Carried(player, at) => state.players[player].carried.as_ref()?.get(at)?.as_ref(),
            SourceAt::Backrow(player, at) => state.players[player].backrow.get(at)?.as_ref(),
            SourceAt::Rear(player, Row::Units, at, depth) => {
                state.players[player].units.get(at)?.as_ref()?.get(depth + 1)
            }
            SourceAt::Rear(player, Row::Backrow, at, depth) => {
                state.players[player].backrow_piles.as_ref()?.get(at)?.get(depth)
            }
        }
    }
}

fn each_aura_source<'a>(
    state: &'a GameState,
    keep: impl Fn(&CardInstance) -> bool,
    mut found: impl FnMut(SourceAt, &'a CardInstance),
) {
    // Every unit read walks this, hence plain loops (#188), in `zones::active_units_of`'s order, carriers too
    // (R446).
    for player in PLAYER_IDS {
        let side = &state.players[player];
        // R1839000: a Dormant card's aura is off until it awakens.
        for (at, pile) in side.units.iter().take(UNIT_ZONES as usize).enumerate() {
            if let Some(top) = pile.as_ref().and_then(|pile| pile.first())
                && top.slumber.is_none()
                && keep(top)
            {
                found(SourceAt::Unit(player, at), top);
            }
            let acting = pile.as_deref().map_or(&[][..], crate::zones::acting_in);
            for (depth, rear) in acting.iter().skip(1).enumerate() {
                if rear.slumber.is_none() && keep(rear) {
                    found(SourceAt::Rear(player, Row::Units, at, depth), rear);
                }
            }
        }
        for (at, carried) in side.carried.iter().flatten().enumerate() {
            if let Some(carried) = carried
                && carried.slumber.is_none()
                && keep(carried)
            {
                found(SourceAt::Carried(player, at), carried);
            }
        }
        for (at, card) in side.backrow.iter().take(BACKROW_ZONES as usize).enumerate() {
            if let Some(card) = card
                && card.slumber.is_none()
                && keep(card)
                && !crate::preview::lasting_text_dormant(state, card)
            {
                found(SourceAt::Backrow(player, at), card);
            }
            let slot = crate::zones::ZoneSlot {
                player,
                row: Row::Backrow,
                lane: crate::capped_i32(at + 1),
            };
            for (depth, rear) in crate::zones::rears_at(state, slot).iter().enumerate() {
                if rear.slumber.is_none() && keep(rear) {
                    found(SourceAt::Rear(player, Row::Backrow, at, depth), rear);
                }
            }
        }
    }
}

/// The sources `board_auras` asks, whose places a state held still keeps (`views.rs`).
fn board_sources(state: &GameState) -> Vec<&CardInstance> {
    let walk = |found: &mut dyn FnMut(SourceAt)| {
        // §6.1/§6.3: Vanilla clears scripts, auras included (§10.9), so declares none; it still receives.
        let keep = |card: &CardInstance| {
            crate::scripts::read_text(state, card, |text| {
                text.has(Feature::aura) || text.has(Feature::log2_utility)
            })
        };
        each_aura_source(state, keep, |at, _| found(at));
    };
    let walked = || {
        let mut places: Vec<SourceAt> = Vec::new();
        walk(&mut |at| places.push(at));
        places
    };
    let owned;
    let places: &[SourceAt] = match state.views.kept() {
        Some(views) => views.aura_sources(walked),
        None => {
            owned = walked();
            &owned
        }
    };
    places.iter().filter_map(|at| at.card(state)).collect()
}

/// An aura entry and its source's id: R5113000 lets an Immutable card take only its own aura.
pub(crate) struct SourcedAura<'a> {
    pub(crate) source: &'a str,
    pub(crate) entry: AuraEntry<'a>,
}

/// What the board's texts lend a unit read, off one walk of `aura_sources`: the auras' entries in its order,
/// each hook asked once, and the acting "log 2 utility" texts (R5237011, R5237012).
struct BoardAuras<'a> {
    entries: Vec<SourcedAura<'a>>,
    log2: Vec<(PlayerId, Log2Utility)>,
}

/// Every aura source's entries, in `aura_sources` order, each hook asked once.
pub(crate) fn aura_entries(state: &GameState) -> Vec<SourcedAura<'_>> {
    board_auras(state).entries
}

fn board_auras(state: &GameState) -> BoardAuras<'_> {
    let mut entries: Vec<SourcedAura<'_>> = Vec::new();
    let mut log2: Vec<(PlayerId, Log2Utility)> = Vec::new();
    if !state.may_have(Feature::aura) && !state.may_have(Feature::log2_utility) {
        return BoardAuras { entries, log2 };
    }
    for source in board_sources(state) {
        let script = crate::scripts::script_of(state, source);
        log2.extend(crate::numbers::log2_utility_in(&script).map(|mode| (source.controller, mode)));
        let Some(aura) = script.aura.as_ref() else {
            continue;
        };
        // R3554003: on a slashed board an aura reaches only its own half.
        let slashed = state.slashed_lane.is_some().then(|| source.clone());
        let source_id: &str = source.id.as_str();
        entries.extend(
            aura(HookArgs {
                state,
                self_: source,
                // R1850000: the running text's face, a copier's copied one.
                radiant: crate::subsystems::unit_text::text_def_of(source).1,
            })
            .into_iter()
            .map(|entry| {
                let Some(from) = slashed.clone() else {
                    return SourcedAura {
                        source: source_id,
                        entry,
                    };
                };
                let applies = entry.applies;
                let entry = AuraEntry {
                    applies: Box::new(move |unit: &CardInstance| {
                        applies(unit) && crate::geometry::reaches(state, Some(&from), unit)
                    }),
                    mod_: entry.mod_,
                };
                SourcedAura {
                    source: source_id,
                    entry,
                }
            }),
        );
    }
    BoardAuras { entries, log2 }
}

/// The contributions of `entries` reaching `unit` (own aura only with `own_only`, R5113000). `applies` must
/// not call `unit_view`: it would recurse.
fn mods_of(entries: &[SourcedAura<'_>], unit: &CardInstance, own_only: bool) -> Vec<StatMod> {
    entries
        .iter()
        .filter(|sourced| (!own_only || sourced.source == unit.id) && (sourced.entry.applies)(unit))
        .map(|sourced| sourced.entry.mod_.clone())
        .collect()
}

/// R1180002 (Meditative+ #7): "Aura: Your Spells have <keyword>.": each Spell in its controller's resolving
/// zone (not a face-down one, R783005), read as step 8's Lifesteal (R85). It reads no layer.
pub fn spells_have_aura(keyword: Keyword) -> AuraHook {
    crate::script::aura_hook(move |args| {
        let controller = args.self_.controller;
        let state = args.state;
        vec![AuraEntry {
            applies: Box::new(move |card: &CardInstance| {
                matches!(card.zone, Zone::Resolving { player } if player == controller)
                    && crate::faces::card_type_of(state, card) == CardType::Spell
            }),
            mod_: StatMod {
                keywords: Some(vec![keyword.clone()]),
                ..StatMod::default()
            },
        }]
    })
}

/// R5237008 (FvH #95, base face): "Aura: Your cards have <keyword>.", read from instance data only.
pub fn cards_have_aura(keyword: Keyword) -> AuraHook {
    crate::script::aura_hook(move |args| {
        let controller = args.self_.controller;
        vec![AuraEntry {
            applies: Box::new(move |card: &CardInstance| match card.zone {
                Zone::Field { .. } => card.controller == controller,
                Zone::Resolving { player } => player == controller,
                _ => false,
            }),
            mod_: StatMod {
                keywords: Some(vec![keyword.clone()]),
                ..StatMod::default()
            },
        }]
    })
}

/// R8972000: an aura entry's `applies` for "your Units": its controller's Units in either row (R1081000), and
/// none of their other cards.
pub fn your_units<'a>(args: &HookArgs<'a>) -> Box<dyn Fn(&CardInstance) -> bool + 'a> {
    let HookArgs { state, self_, .. } = *args;
    Box::new(move |card: &CardInstance| {
        card.controller == self_.controller && crate::zones::in_units_row_or_standing(state, card)
    })
}

/// #892: layer 5's entries and the field's unit views for a sweep, each worked out once, when first asked
/// (`per_read`: at every read). It borrows the state, so is not a cache (CLAUDE.md rule 4).
pub struct AuraTable<'a> {
    state: &'a GameState,
    kept: Option<Kept<'a>>,
}

struct Kept<'a> {
    entries: OnceCell<BoardAuras<'a>>,
    views: Views,
}

impl<'a> AuraTable<'a> {
    /// Asks each hook now.
    pub fn new(state: &'a GameState) -> AuraTable<'a> {
        let table = AuraTable::lazy(state);
        let _ = table.entries();
        table
    }

    /// Asks each hook, once, when a read first needs one.
    pub fn lazy(state: &'a GameState) -> AuraTable<'a> {
        AuraTable {
            state,
            kept: Some(Kept {
                entries: OnceCell::new(),
                views: Views::new(),
            }),
        }
    }

    /// #8787: for a sweep that reads most Units.
    pub fn with_units(state: &'a GameState) -> AuraTable<'a> {
        AuraTable::lazy(state)
    }

    pub fn per_read(state: &'a GameState) -> AuraTable<'a> {
        AuraTable { state, kept: None }
    }

    pub fn state(&self) -> &'a GameState {
        self.state
    }

    fn entries(&self) -> Option<&BoardAuras<'a>> {
        let kept = self.kept.as_ref()?;
        if kept.entries.get().is_none() {
            let _ = kept.entries.set(board_auras(self.state));
        }
        kept.entries.get()
    }

    pub fn unit_view(&self, instance: &CardInstance) -> UnitView {
        self.read(instance).into_owned()
    }

    /// `unit_view`, lending the view of a card the state holds (`views::held_at`).
    pub fn read(&self, instance: &CardInstance) -> Cow<'_, UnitView> {
        let worked_out = || layered_view(instance, compute_layers(self.state, instance, self.entries()));
        let views = match &self.kept {
            Some(kept) => Some(self.state.views.kept().unwrap_or(&kept.views)),
            None => None,
        };
        match views.and_then(|views| views.of(self.state, instance, worked_out)) {
            Some(view) => Cow::Borrowed(view),
            None => Cow::Owned(worked_out()),
        }
    }

    pub fn unit_has(&self, instance: &CardInstance, kind: KeywordKind) -> bool {
        has_keyword(&self.read(instance).keywords, kind)
    }
}

/// R1859007, R5237008, R1194000: whether `player`'s live lends or own auras could give a Unit not yet landed
/// `kind`. No entry's `applies` nor R4508000 is read: both only overstate the grant.
pub(crate) fn player_may_grant(auras: &AuraTable<'_>, player: PlayerId, kind: KeywordKind) -> bool {
    let state = auras.state;
    let lent = state.players[player]
        .mods
        .iter()
        .any(|modifier| match &modifier.kind {
            ModifierKind::UnitsHaveKeyword { keyword, .. }
            | ModifierKind::CardsHaveKeyword { keyword, .. } => {
                keyword.kind() == kind && crate::mana::modifier_is_live(state, modifier)
            }
            _ => false,
        });
    if lent {
        return true;
    }
    let own: Vec<&str> = aura_sources(state)
        .into_iter()
        .filter(|source| source.controller == player)
        .map(|source| source.id.as_str())
        .collect();
    if own.is_empty() {
        return false;
    }
    let grants = |entries: &[SourcedAura<'_>]| {
        entries.iter().any(|sourced| {
            own.contains(&sourced.source)
                && sourced
                    .entry
                    .mod_
                    .keywords
                    .as_deref()
                    .is_some_and(|keywords| has_keyword(keywords, kind))
        })
    };
    match auras.entries() {
        Some(board) => grants(&board.entries),
        None => grants(&aura_entries(state)),
    }
}

/// §6.1: keywords are "computed as a set per unit", viewed once (§10.8); Armor (§10.4), Lucky X and
/// Durability (R5359004) sum, so keep every entry.
fn as_set(mut keywords: Vec<Keyword>) -> Vec<Keyword> {
    let mut seen: Vec<KeywordKind> = Vec::with_capacity(keywords.len());
    keywords.retain(|keyword| {
        let kind = keyword.kind();
        // B5 E6: Spell Damage sums like Armor; R5236020: Unlucky; R5359004: Durability.
        if crate::tuning::sums_across_sources(kind) || kind == KeywordKind::SpellDamage {
            return true;
        }
        if seen.contains(&kind) {
            return false;
        }
        seen.push(kind);
        true
    });
    keywords
}

/// B5 E35: a keyword held while a condition is, read as printed (a Vanilla takes it), from instance data
/// only.
pub(crate) fn conditional_keywords_of(state: &GameState, instance: &CardInstance) -> Vec<Keyword> {
    if !crate::scripts::declares(state, instance, Feature::conditional_keywords) {
        return Vec::new();
    }
    let script = crate::scripts::script_of(state, instance);
    match script.conditional_keywords.as_ref() {
        None => Vec::new(),
        Some(hook) => hook(HookArgs {
            state,
            self_: instance,
            radiant: instance.radiant,
        }),
    }
}

pub fn unit_view(state: &GameState, instance: &CardInstance) -> UnitView {
    read_view(state, instance).into_owned()
}

/// `unit_view`, lending the view a still state keeps (`views::hold_still`).
fn read_view<'a>(state: &'a GameState, instance: &CardInstance) -> Cow<'a, UnitView> {
    let worked_out = || layered_view(instance, compute_layers(state, instance, None));
    match state
        .views
        .kept()
        .and_then(|views| views.of(state, instance, worked_out))
    {
        Some(view) => Cow::Borrowed(view),
        None => Cow::Owned(worked_out()),
    }
}

/// R89, R1884004: a dead card's snapshot under its last stay's auras, so a Death reads whether health killed
/// it.
pub fn unit_view_as_it_died(state: &GameState, instance: &CardInstance) -> UnitView {
    layered_view(instance, compute_layers_on(state, instance, None, true))
}

fn layered_view(instance: &CardInstance, layered: Layered) -> UnitView {
    // Attack floors at 0; max health may reach 0, a death at the state check (§10.4).
    let clamped_attack = layered.attack.max(0);
    let armor = armor_of(&layered.keywords);
    UnitView {
        attack: clamped_attack,
        max_health: layered.max_health,
        health: layered.max_health - instance.damage,
        keywords: layered.keywords,
        armor,
        position: layered.position,
    }
}

/// R5865966 (VG #80.5): a Unit whose Taunt works though it is Indestructible (R347, R2179000 waived).
pub const TAUNT_WORKS_KEY: &str = "tauntWorks";

/// R5865966: whether `TAUNT_WORKS_KEY` marks this Unit (R78 clears it off the field).
pub fn taunt_works(instance: &CardInstance) -> bool {
    instance.memory.get(TAUNT_WORKS_KEY) == Some(&serde_json::Value::Bool(true))
}

/// §10.4's attack before layer 5's floor, for KY's Constant: a delta off a −2 shown as 0 would land short.
pub fn unclamped_attack(state: &GameState, instance: &CardInstance) -> i32 {
    compute_layers(state, instance, None).attack
}

struct Layered {
    attack: i32,
    max_health: i32,
    keywords: Vec<Keyword>,
    position: Position,
}

// R39 (`FIENDER_STATS_MODE`): each Fiender sum floored at 0, the mode `compute_layers` plays.
const _: () = assert!(
    matches!(FIENDER_STATS_MODE.as_bytes(), b"printed-plus-sum"),
    "R39: layers.rs's layer 2 plays Felinor Fiender as its printed stats plus the sum of your Felinors"
);

/// §10.4's five layers, attack unfloored. Layer 5 reads `AuraTable` entries when given.
fn compute_layers(state: &GameState, instance: &CardInstance, table: Option<&BoardAuras<'_>>) -> Layered {
    compute_layers_on(state, instance, table, false)
}

/// `as_it_died` (R89): the snapshot no longer tops its pile, so dormancy must not hold layer 5 off.
fn compute_layers_on(
    state: &GameState,
    instance: &CardInstance,
    table: Option<&BoardAuras<'_>>,
    as_it_died: bool,
) -> Layered {
    let printed = face_of(state, instance);
    let position = instance.position.unwrap_or(Position::Atk);

    // Layers 1 and 3: the running face's printed stats, Fuse baked in (R77).
    let mut attack = printed.attack;
    let mut max_health = printed.health;

    // Layer 2: #92 (R39) adds your Felinors' layer-4 stats, each sum floored at 0 by R39's "never below
    // printed": the ONE floor (R132, R150), per stat (R116), as the contributors reach the hook unfloored.
    // Vanilla keeps printed stats (§6.1).
    if crate::scripts::declares(state, instance, Feature::set_stat) {
        let script = crate::scripts::script_of(state, instance);
        if let Some(set_stat) = script.set_stat.as_ref() {
            let set = set_stat(HookArgs {
                state,
                self_: instance,
                radiant: instance.radiant,
            });
            attack += set.attack.unwrap_or(0).max(0);
            max_health += set.max_health.unwrap_or(0).max(0);
        }
    }

    // Layer 4: permanent buffs.
    attack += instance.buffs.attack;
    max_health += instance.buffs.health;
    // R4587000: "+N Attack this turn" holds while its turn is now.
    attack += crate::effects::turn_buff::turn_buff_of(state, instance).map_or(0, |buff| buff.attack);
    // R5237001: "+N Attack for N turns" while its caster's turns remain.
    attack += crate::effects::turn_buff::timed_attack_of(state, instance);

    // Layers 1 to 4 of the keywords.
    let mut listed = keywords_listed(state, instance, &printed.keywords);
    // R5113000: a card Immutable by those takes no other aura or lend, so an Immutable-making aura (R4353000)
    // still holds.
    let immutable = immutable_by(state, instance, &listed);

    // Layer 5: auras. None reaches a card dormant under a pile, "not on the field for effects" (§3.2, R13;
    // #46 would kill it), nor a Dormant one (R1839000).
    let asleep = (!as_it_died && is_dormant(state, instance)) || crate::slumber::is_slumbering(instance);
    // With no table every source is asked anew.
    let asked: BoardAuras<'_>;
    let board: Option<&BoardAuras<'_>> = match table {
        None if !asleep => {
            asked = board_auras(state);
            Some(&asked)
        }
        table => table,
    };
    let auras: Vec<StatMod> = match board {
        Some(board) if !asleep => mods_of(&board.entries, instance, immutable),
        _ => Vec::new(),
    };
    for modifier in &auras {
        attack += modifier.attack.unwrap_or(0);
        max_health += modifier.max_health.unwrap_or(0);
    }
    for modifier in &auras {
        listed.extend(modifier.keywords.iter().flatten().cloned());
    }
    // R7771003: a rank's bonus keywords, an aura's (VG #210), so not on an Immutable or Dormant card.
    if !immutable && !asleep {
        listed.extend(crate::ranks::bonus_keywords(state, instance));
    }
    // R4508000: every Immune to Spells is above (no lend gives it).
    let immune = has_keyword(&listed, KeywordKind::ImmuneToSpells);
    // R4586006: the player's Attack lend, a layer-5 aura; R4594002: a Spell's skips the immune.
    if !immutable {
        attack += attack_lent_by_player(state, instance, immune);
        // R5237007: and the stats "your <tag> Units have +N/+N" lends it.
        let (lent_attack, lent_health) = stats_lent_by_player(state, instance, immune);
        attack += lent_attack;
        max_health += lent_health;
    }
    // §10.4: an aura setting attack (Classic #88) applies after every other layer; the last such holds.
    for modifier in &auras {
        if let Some(set_attack) = modifier.set_attack {
            attack = set_attack;
        }
    }
    // R4591000: a set Attack this turn (IA #148) applies after every layer, aura sets included.
    if let Some(set) = crate::effects::firewall::attack_set_this_turn(state, instance) {
        attack = set;
    }
    if !immutable {
        listed.extend(lent_by_player(state, instance, immune));
        // R5237008: and "your cards have <keyword>".
        listed.extend(lent_to_cards(state, instance, immune));
    }
    let mut keywords: Vec<Keyword> = with_brittle_count(listed, instance);

    // Position grants: Defense adds Taunt and Armor +1 (§4.1).
    if position == Position::Def {
        keywords.push(Keyword::Taunt);
        keywords.push(Keyword::Armor { n: 1 });
    }

    // R3038000: a Starship has Flying and Ranged, read through the layers, so `view_for` lists them.
    if crate::query::has_tag(state, instance, Tag::Starship) {
        keywords.push(Keyword::Flying);
        keywords.push(Keyword::Ranged);
    }

    // R46: an Indestructible unit that would have died loses Taunt this turn; R347: it never has Taunt. A
    // spent Divine Shield or Reborn is gone (§6.1, §4.5 step 4).
    let taunt_suppressed = instance.taunt_suppressed_turn == Some(state.turn)
        || (!taunt_works(instance)
            && keywords
                .iter()
                .any(|keyword| keyword.kind() == KeywordKind::Indestructible));
    let shield_spent = instance.divine_shield_spent == Some(true);
    let reborn_spent = instance.reborn_spent == Some(true);
    // R783013: a used Flashback is gone for good.
    let flashback_spent = instance.flashback_spent == Some(true);
    keywords.retain(|keyword| {
        let kind = keyword.kind();
        !(taunt_suppressed && kind == KeywordKind::Taunt)
            && !(shield_spent && kind == KeywordKind::DivineShield)
            && !(reborn_spent && kind == KeywordKind::Reborn)
            && !(flashback_spent && kind == KeywordKind::Flashback)
    });
    let final_keywords = crate::skirmish::had_here(state, as_set(keywords));

    // R7203001: a Unit's Burn lowers its Attack by the count until the Burn ticks.
    attack -= crate::afflictions::burn_on(instance);

    // R5237011, R5237012: "log 2 utility" (FvH #92) counts finished stats as bit lengths, so 0 Health dies
    // (§4.5).
    let counted_as_bits = match board {
        Some(board) => crate::numbers::log2_utility_counts_stats(&board.log2, instance),
        None => crate::numbers::log2_utility_reaches_stats(state, instance),
    };
    if counted_as_bits {
        attack = crate::numbers::log2_utility(attack);
        max_health = crate::numbers::log2_utility(max_health);
    }

    Layered {
        attack,
        max_health,
        keywords: final_keywords,
        position,
    }
}

/// §10.4 layers 1 to 4 of a Unit's keywords, before any aura: printed, conditional, granted, lasting GIGA and
/// held this turn or for N turns.
fn keywords_listed(state: &GameState, instance: &CardInstance, printed: &[Keyword]) -> Vec<Keyword> {
    let mut listed: Vec<Keyword> = Vec::new();
    if !instance.vanilla && !crate::alt_play::is_dormant(instance) {
        listed.extend(printed.iter().cloned());
    }
    listed.extend(conditional_keywords_of(state, instance));
    listed.extend(instance.granted_keywords.iter().cloned());
    listed.extend(lasting_giga(state, instance));
    // R4587000: "and <keywords> this turn", while its turn is now.
    if let Some(held) = crate::effects::turn_buff::turn_buff_of(state, instance) {
        listed.extend(held.keywords.iter().cloned());
    }
    // R5237001: "and <keywords> for N turns", while its caster's turns remain.
    for held in crate::effects::turn_buff::timed_buffs_of(state, instance) {
        listed.extend(held.keywords.iter().cloned());
    }
    crate::skirmish::had_here(state, listed)
}

/// R7773001 (VG #103): a Unit's keywords through §10.4's layers 1 to 4, before layer 5's auras, for an aura
/// that counts keywords (an aura reading `unit_view` would read itself and recurse).
pub fn keywords_before_auras(state: &GameState, instance: &CardInstance) -> Vec<Keyword> {
    keywords_listed(state, instance, &face_of(state, instance).keywords)
}

/// §10.4 layers 1 to 4, before auras, for a stat-summing layer (#92, R116). R150: no per-unit floor, or a
/// −5-buffed Felinor adds 0, not −2 (R132); readers floor (R243).
pub fn stats_with_buffs(state: &GameState, instance: &CardInstance) -> BuffedStats {
    let printed = face_of(state, instance);
    BuffedStats {
        attack: printed.attack
            + instance.buffs.attack
            + crate::effects::turn_buff::turn_buff_of(state, instance).map_or(0, |buff| buff.attack)
            + crate::effects::turn_buff::timed_attack_of(state, instance),
        max_health: printed.health + instance.buffs.health,
    }
}

pub fn keywords_of(state: &GameState, instance: &CardInstance) -> Vec<Keyword> {
    unit_view(state, instance).keywords
}

pub fn unit_has(state: &GameState, instance: &CardInstance, kind: KeywordKind) -> bool {
    has_keyword(&read_view(state, instance).keywords, kind)
}

/// R4353000: whether `keywords` make `instance` Immutable: the keyword, or Indestructible on a Unit card
/// (innate, as Flying is Flexible, R3543000); not on a Field Spell, whose fusing and tuning go on, but one
/// whose text says so (`StaticFlags.indestructible_is_immutable`, R9131000).
pub fn immutable_by(state: &GameState, instance: &CardInstance, keywords: &[Keyword]) -> bool {
    immutable_with(keywords, || {
        crate::faces::card_type_of_face(state, &instance.def_id, instance.radiant) == CardType::Unit
            || crate::scripts::flags_of(state, instance).indestructible_is_immutable == Some(true)
    })
}

fn immutable_with(keywords: &[Keyword], innate: impl FnOnce() -> bool) -> bool {
    has_keyword(keywords, KeywordKind::Immutable)
        || (has_keyword(keywords, KeywordKind::Indestructible) && innate())
}

/// R4353000 with no game: whether a card of `def` is Immutable as that face prints it.
pub fn immutable_face(def: &CardDef, radiant: bool) -> bool {
    let face = if radiant { &def.radiant } else { &def.base };
    immutable_with(&face.keywords, || {
        face.type_.unwrap_or(def.type_) == CardType::Unit
            || crate::scripts::registered_entry(&def.id).is_some_and(|entry| {
                let script = if radiant { &entry.radiant } else { &entry.base };
                script.flags().indestructible_is_immutable == Some(true)
            })
    })
}

/// R4353000: whether `instance`, layered where it is (§10.4), is Immutable.
pub fn is_immutable(state: &GameState, instance: &CardInstance) -> bool {
    immutable_by(state, instance, &read_view(state, instance).keywords)
}

/// R3543000: whether a keyword lets its Unit enter the backrow: Flexible, and Flying innately.
pub fn grants_flexible(kind: KeywordKind) -> bool {
    matches!(kind, KeywordKind::Flexible | KeywordKind::Flying)
}

/// R3543000: prints Flexible (Flying has it innately), so the Unit may stand in the backrow.
pub fn prints_flexible(def: &CardDef) -> bool {
    [&def.base, &def.radiant].iter().any(|face| {
        face.keywords
            .iter()
            .any(|keyword| grants_flexible(keyword.kind()))
    })
}

/// R3543000: whether `instance`, layered where it is (§10.4), is Flexible.
pub fn is_flexible(state: &GameState, instance: &CardInstance) -> bool {
    read_view(state, instance)
        .keywords
        .iter()
        .any(|keyword| grants_flexible(keyword.kind()))
}

/// R10014000: whether `def` prints the Flexible keyword itself. Flying, which makes a Unit Flexible (R3543000),
/// gives a Field Spell nothing: S++ #43 flies only once Animated.
pub fn prints_flexible_itself(def: &CardDef) -> bool {
    [&def.base, &def.radiant]
        .iter()
        .any(|face| has_keyword(&face.keywords, KeywordKind::Flexible))
}

/// R10014000: whether `instance` is a Field Spell that prints Flexible and still has it: any zone of its side
/// takes it, and on a unit zone it lies, no Unit (R4665000).
pub fn is_flexible_field_spell(state: &GameState, instance: &CardInstance) -> bool {
    crate::faces::card_type_of_face(state, &instance.def_id, instance.radiant) == CardType::FieldSpell
        && instance.set_as.is_none()
        && crate::catalog::find_def(Some(state), &instance.def_id).is_some_and(prints_flexible_itself)
        && has_keyword(&read_view(state, instance).keywords, KeywordKind::Flexible)
}
