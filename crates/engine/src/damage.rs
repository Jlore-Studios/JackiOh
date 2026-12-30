//! One damage instance: SPEC §4.4's ten steps, plus heal and lose health; M2-T3 tests each, Cleave is
//! combat.rs's (M2-T4).
//!
//! docs/classic-sets.md B5 adds, in order: E6 Spell Damage before step 1; E6's hero divisors after step 2,
//! then step 3's cap; E5 and E9's lethal-hit replacements before step 5; E6 stated Trample, as R346 Pierce;
//! E5 and E8 in heals; E7 set health. Stinkyscape's steps (#1849) read static flags. Duos (#936 S3) writes
//! hero health via `duos_life.rs`, plain in 1v1 (B3).
//!
//! A unit target is read under its id now; a source as handed (a Death hook's as it died, R89).

use serde::{Deserialize, Serialize};

use crate::config::{ANTI_ONESHOT_CAP, DAMAGE_REDIRECT_CAP, HALF_DAMAGE_TO_HEROES_DIVISOR, HERO_ARMOR};
use crate::replacements::LethalHitTo;
use crate::script::{EngineSink, HeroGuard, HookArgs};
use crate::state::{CardInstance, GameState, ModifierKind, find_instance, find_instance_mut};
use crate::wire::{
    GameEvent, Keyword, KeywordKind, PerPlayer, PlayerId, RedirectWhat, Row, ZoneName, armor_of, has_keyword,
    opponent_of,
};

#[expect(
    clippy::large_enum_variant,
    reason = "a target is built once per hit and matched where it lands: a Box buys nothing but noise"
)]
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum DamageTarget {
    Unit { instance: CardInstance },
    Hero { player: PlayerId },
}

/// A `DamageTarget` read where its Unit stands, for the checks that ask about every enemy: a check that
/// copied each Unit would also hide it from the state's own views (`views.rs`).
#[derive(Clone, Copy, Debug)]
pub enum StrikeAim<'a> {
    Unit(&'a CardInstance),
    Hero(PlayerId),
}

impl<'a> From<&'a DamageTarget> for StrikeAim<'a> {
    fn from(target: &'a DamageTarget) -> Self {
        match target {
            DamageTarget::Unit { instance } => StrikeAim::Unit(instance),
            DamageTarget::Hero { player } => StrikeAim::Hero(*player),
        }
    }
}

/// `trample` (E6): the effect's damage has Trample (as `ignore_armor` Pierce, R346, `lifesteal` Lifesteal,
/// R85), so Classic #83's survives a sourceless repeat.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "camelCase")]
pub struct DamageFlags {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ignore_armor: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub combat: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifesteal: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trample: Option<bool>,
    /// MD-D4, R1120: the effect's damage is Poisonous (step 7). Only `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poisonous: Option<bool>,
    /// #1750, R1750000: the attacker's own strike (and Cleave's), the only hit a Unit's Trample applies to.
    /// Only `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attacking: Option<bool>,
    /// #1841, R1841001: a hero hit is divided by `HALF_DAMAGE_TO_HEROES_DIVISOR`, rounded down, before Armor.
    /// Only `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub half_to_heroes: Option<bool>,
    /// R1848001 (Stinkyscape #3): the excess tramples onto adjacent Units, then the hero if it says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trample_onto: Option<TrampleOnto>,
    /// R2783001: the routing keyword (Cleave, Trample, First Strike), the event's `via`; engine-set, never
    /// serialized. R3540001: Burn and Toxic ticks set it too.
    #[serde(skip)]
    pub via: Option<KeywordKind>,
    /// R3554007: a chain's own hit, which never chains again; never serialized (D14).
    #[serde(skip)]
    pub chain_hit: bool,
    /// R5865002: a sure crit; after the roll, whether it crit. Only `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crit: Option<bool>,
    /// R5865000: the crit is settled; never serialized (D14).
    #[serde(skip)]
    pub crit_rolled: bool,
    /// R5865213: a set-aside hit landing now; never serialized (D14).
    #[serde(skip)]
    pub delayed: bool,
}

/// R3554007: a chain hit's flags: the hit's own minus `attacking` and Trample, chaining no further.
fn chain_flags(flags: Option<&DamageFlags>) -> DamageFlags {
    let mut chained = flags.cloned().unwrap_or_default();
    chained.attacking = None;
    chained.trample = None;
    chained.trample_onto = None;
    chained.chain_hit = true;
    chained
}

/// R1848001: a Trample excess's goal besides §4.4 step 9's hero: adjacent Units (Stinkyscape #3), or them
/// then the hero (Radiant).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum TrampleOnto {
    Adjacent,
    AdjacentAndHero,
    /// R7772003.
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DamageArgs {
    pub source: Option<CardInstance>,
    pub target: DamageTarget,
    pub amount: i32,
    pub flags: Option<DamageFlags>,
}

/// Every caller hands the engine's sink (SURFACE §6.5).
pub type DamageSink<'a> = EngineSink<'a>;

fn controller_of(target: &DamageTarget) -> PlayerId {
    match target {
        DamageTarget::Unit { instance } => instance.controller,
        DamageTarget::Hero { player } => *player,
    }
}

/// §4.4 step 2 for a hero: its own Armor, backrow grants (#84) at `HERO_ARMOR` and R757's modifiers, stacked
/// as §6.2 (R124). Every reader (§10.8…) comes here, so no projection disagrees (R44). R5183000: only its own
/// wears.
pub fn hero_armor_of(state: &GameState, player: PlayerId) -> i32 {
    let mut sum = state.players[player].hero.armor + modifier_armor_of(state, player);
    for slot in crate::zones::slots_of(player, Row::Backrow) {
        let Some(card) = crate::zones::card_at(state, slot) else {
            continue;
        };
        // R1487000: face-down text sleeps.
        if crate::preview::lasting_text_off(state, card) {
            continue;
        }
        let side = HERO_ARMOR.on(card.radiant);
        // R124, R102: each Going Long text grants its own Armor at its card's price.
        for text in crate::scripts::texts_of(state, card) {
            let grants = text.flags.hero_armor.map_or(0, |grant| grant.count());
            if grants <= 0 {
                continue;
            }
            // R386: the declared `armor`/`paidArmor` (#73's Radiant 1), else `HERO_ARMOR`.
            let key = if text.embiggened { "paidArmor" } else { "armor" };
            let armor = match crate::params::param_decl_of(state, &card.def_id, key) {
                Some(_) => crate::params::param_value(state, Some(card), key, Default::default()),
                None => side.on(text.embiggened),
            };
            sum += grants * armor;
        }
    }
    sum
}

/// R757: the Armor `heroArmor` modifiers add until each expires.
fn modifier_armor_of(state: &GameState, player: PlayerId) -> i32 {
    state.players[player]
        .mods
        .iter()
        .fold(0, |sum, modifier| match modifier.kind {
            ModifierKind::HeroArmor { amount } => sum + amount.max(0),
            _ => sum,
        })
}

/// R5183000: whether a hit wears this hero's Armor: it has its own and is not immune (Meditative #48, IA
/// #168).
fn armor_wears(state: &GameState, player: PlayerId) -> bool {
    state.players[player].hero.armor > 0 && hero_damage_cap(state, player) != Some(0)
}

/// R5183000, §4.4 step 2: a hero hit Armor reduced (`absorbed` > 0) wears 1 off `hero.armor` (R2922000),
/// never a grant's (#84, R124) or modifier's, nor on an immune hero. `wears` is read before step 5, for the
/// cap the hit met (R2201000). `armorWorn` is withheld from the trigger loop (R3857000).
fn wear_hero_armor(sink: &mut DamageSink<'_>, target: &DamageTarget, absorbed: i32, wears: bool) {
    let DamageTarget::Hero { player } = target else {
        return;
    };
    if absorbed <= 0 || !wears {
        return;
    }
    sink.state.players[*player].hero.armor -= 1;
    let armor = hero_armor_of(sink.state, *player);
    sink.events.push(GameEvent::ArmorWorn {
        player: *player,
        armor,
    });
    let at = sink.events.len() - 1;
    crate::triggers::withhold_report(sink, at);
}

/// Cards acting on a player's side (§3.2): pile tops, carried Units (R446), a backrow Unit (R1081000),
/// backrow cards but a face-down Trap (R33, R1487000).
pub(crate) fn acting_texts_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    crate::zones::acting_on(state, player, crate::zones::StandingAt::AmongUnits)
        .into_iter()
        // R1487000: face-down text sleeps.
        .filter(|card| !crate::preview::lasting_text_off(state, card))
        .collect()
}

/// `acting_texts_of`'s cards whose text may declare `feature` (`zones::acting_with`).
pub(crate) fn acting_texts_with(
    state: &GameState,
    player: PlayerId,
    feature: crate::texts::Feature,
) -> Vec<&CardInstance> {
    let mut out = crate::zones::acting_with(state, player, crate::zones::StandingAt::AmongUnits, feature);
    // R1487000: face-down text sleeps.
    out.retain(|card| !crate::preview::lasting_text_off(state, card));
    out
}

/// E6: every hero guard a player's cards set on their hero now (`Script.heroGuard`).
fn hero_guards_of(state: &GameState, player: PlayerId) -> Vec<HeroGuard> {
    acting_texts_with(state, player, crate::texts::Feature::hero_guard)
        .iter()
        .flat_map(
            |card| match crate::scripts::script_of(state, *card).hero_guard.clone() {
                Some(guard) => guard(HookArgs {
                    state,
                    self_: card,
                    radiant: card.radiant,
                }),
                None => Vec::new(),
            },
        )
        .filter(|guard| guard.self_only != Some(true))
        .collect()
}

/// §4.4 step 3: the lowest hero cap: Anti-oneshot Armor (animated too, R383), per-hit caps (E6, Classic+
/// #11), a floor (R2201000), 0 if immune (Meditative #48, MD-C21).
pub fn hero_damage_cap(state: &GameState, player: PlayerId) -> Option<i32> {
    let mut caps: Vec<i32> = acting_texts_with(state, player, crate::texts::Feature::anti_oneshot)
        .iter()
        .filter(|card| crate::scripts::flags_of(state, card).anti_oneshot == Some(true))
        // R386: the declared `cap`, if any.
        .map(|card| crate::params::declared_or(state, card, "cap", ANTI_ONESHOT_CAP.on(card.radiant)))
        .collect();
    caps.extend(
        hero_guards_of(state, player)
            .iter()
            .filter_map(|guard| guard.cap.map(|cap| cap.max(0))),
    );
    // R5865200: a percent of its max health.
    caps.extend(crate::items::hero_hit_cap(state, player));
    // R2201000: a floored hero's hit stops at its floor.
    if let Some(floor) = crate::state::hero_floor_of(state, player) {
        caps.push((state.players[player].hero.health - floor).max(0));
    }
    // MD-C21: immunity is a cap of 0, so it wins over every other cap.
    if state.players[player]
        .mods
        .iter()
        .any(|modifier| matches!(modifier.kind, ModifierKind::HeroImmune))
    {
        caps.push(0);
    }
    caps.into_iter().min()
}

/// R2179005: the smallest cap a Unit's own guards set (`HeroGuard.guards_self`, C+ #11), at §4.4 step 3; R7772000.
pub fn unit_damage_cap(state: &GameState, unit: &CardInstance) -> Option<i32> {
    own_damage_cap(state, unit)
        .into_iter()
        .chain(crate::damage_rules::half_hold_cap(state, unit))
        .min()
}

/// `unit_damage_cap` but the hold (R7772000).
fn own_damage_cap(state: &GameState, unit: &CardInstance) -> Option<i32> {
    let script = crate::scripts::script_of(state, unit);
    let own = script.hero_guard.as_ref().and_then(|guard| {
        guard(HookArgs {
            state,
            self_: unit,
            radiant: unit.radiant,
        })
        .iter()
        .filter(|guard| guard.guards_self == Some(true) || guard.self_only == Some(true))
        .filter_map(|guard| guard.cap.map(|cap| cap.max(0)))
        .min()
    });
    // R5865200: and its side's percent of its max health.
    own.into_iter()
        .chain(crate::items::unit_hit_cap(state, unit))
        // R7771003: "Worthy Foe rk4".
        .chain(crate::ranks::bonus_hit_cap(state, unit))
        .min()
}

/// E6: the product of this player's hero-hit divisors (Classic #75's 2, 4 Radiant); 1 when none.
pub fn hero_damage_divisor(state: &GameState, player: PlayerId) -> i32 {
    hero_guards_of(state, player)
        .iter()
        .fold(1, |product, guard| match guard.divisor {
            Some(divisor) => product * divisor.max(1),
            None => product,
        })
}

/// §4.4 steps 2 and 3 on a hero: Armor (unless pierced, R346), E6's divisors rounded up once (R463), the cap
/// (R44).
pub fn hero_hit_amount(state: &GameState, player: PlayerId, amount: i32, pierce: bool) -> i32 {
    hero_hit_amount_worn(state, player, amount, pierce, 0)
}

/// R5183000: `hero_hit_amount` with `worn` off the hero's own Armor.
fn hero_hit_amount_worn(state: &GameState, player: PlayerId, amount: i32, pierce: bool, worn: i32) -> i32 {
    if amount <= 0 {
        return 0;
    }
    HeroHitSteps::of(state, player).amount(amount, pierce, worn)
}

/// §4.4 steps 2 and 3 as `player`'s hero meets them now, read once: for a walk whose hits change only the
/// Armor worn (#8928). `hero_hit_amount` runs the same body (R44).
pub struct HeroHitSteps {
    /// `hero_armor_of`, unworn.
    armor: i32,
    /// The hero's own share of it, the one that wears (R5183000).
    own_armor: i32,
    divisor: i32,
    /// R5865201's percent.
    cut: i32,
    cap: Option<i32>,
}

impl HeroHitSteps {
    pub fn of(state: &GameState, player: PlayerId) -> Self {
        Self {
            armor: hero_armor_of(state, player),
            own_armor: state.players[player].hero.armor,
            divisor: hero_damage_divisor(state, player),
            cut: crate::items::hero_damage_cut_of(state, player),
            cap: hero_damage_cap(state, player),
        }
    }

    /// What a hit of `amount` deals with `worn` off the hero's own Armor; grants (#84) and modifiers stay
    /// whole.
    fn amount(&self, amount: i32, pierce: bool, worn: i32) -> i32 {
        if amount <= 0 {
            return 0;
        }
        let after_armor = if pierce {
            amount
        } else {
            (amount - (self.armor - worn.clamp(0, self.own_armor.max(0)))).max(0)
        };
        let divided = (after_armor + self.divisor - 1) / self.divisor;
        // R5865201: the percent cut, rounded down, then the caps.
        let divided = crate::items::cut_hero_hit(divided, self.cut);
        match self.cap {
            None => divided,
            Some(cap) => divided.min(cap),
        }
    }

    /// R5228000: `amount` for a projection's next hit, bumping `worn` (R5183000) when this hit wears as in
    /// `land`: above 0, unpierced (R346), meeting unworn own Armor on a hero that is not immune
    /// (`armor_wears`).
    pub fn wearing(&self, amount: i32, pierce: bool, worn: &mut i32) -> i32 {
        let dealt = self.amount(amount, pierce, *worn);
        if amount > 0 && !pierce && *worn < self.own_armor && self.cap != Some(0) {
            *worn += 1;
        }
        dealt
    }
}

/// R5228000: `hero_hit_amount` for a projection's next hit, wearing `worn` (`HeroHitSteps::wearing`).
pub(crate) fn hero_hit_wearing(
    state: &GameState,
    player: PlayerId,
    amount: i32,
    pierce: bool,
    worn: &mut i32,
) -> i32 {
    if amount <= 0 {
        return 0;
    }
    HeroHitSteps::of(state, player).wearing(amount, pierce, worn)
}

/// R5183000, R5228000: what `hits` deal `player`'s hero together, smallest first (the attacker's best order),
/// wearing Armor as `land` does.
pub(crate) fn hero_hits_wearing(state: &GameState, player: PlayerId, hits: &[(i32, bool)]) -> i32 {
    let mut ordered = hits.to_vec();
    ordered.sort_by_key(|&(amount, _)| amount);
    let mut worn = 0;
    ordered
        .iter()
        .map(|&(amount, pierce)| hero_hit_wearing(state, player, amount, pierce, &mut worn))
        .sum()
}

/// E6, §4.4 step 0: a player's Spell Damage, summed as Armor (§10.4): "Spell Damage +N" on acting units or
/// face-up backrow (R1563002, C #23), auras (R1180000, Meditative+ #9), "this turn" modifiers (R1180001,
/// Meditative+ #11).
pub fn spell_damage_of(state: &GameState, player: PlayerId) -> i32 {
    spell_damage_reading(state, player, |unit| {
        crate::layers::unit_view(state, unit).keywords
    })
}

/// R7773001 (VG #103): `spell_damage_of` with each Unit's keywords read before layer 5
/// (`layers::keywords_before_auras`), for an aura that counts its controller's Spell Damage and would
/// otherwise recurse. An aura lending a Unit Spell Damage is the one source it leaves out.
pub fn spell_damage_before_auras(state: &GameState, player: PlayerId) -> i32 {
    spell_damage_reading(state, player, |unit| {
        crate::layers::keywords_before_auras(state, unit)
    })
}

/// `spell_damage_of`'s sum, each Unit's keywords read by `unit_keywords`.
fn spell_damage_reading(
    state: &GameState,
    player: PlayerId,
    unit_keywords: impl Fn(&CardInstance) -> Vec<Keyword>,
) -> i32 {
    let mut total = 0;
    let units = crate::zones::active_units_of(state, player);
    for card in &units {
        for keyword in unit_keywords(card) {
            if let Keyword::SpellDamage { n } = keyword {
                total += n;
            }
        }
    }
    for card in acting_texts_of(state, player) {
        // R7985001: a card with no definition (the AI's redacted hidden card) has no keyword to lend.
        if units.iter().any(|unit| unit.id == card.id)
            || crate::catalog::find_def(Some(state), &card.def_id).is_none()
        {
            continue;
        }
        for keyword in crate::layers::card_keywords(state, card) {
            if let Keyword::SpellDamage { n } = keyword {
                total += n;
            }
        }
    }
    total += spell_damage_auras_for(state, player);
    for modifier in &state.players[player].mods {
        if let ModifierKind::SpellDamage { amount } = modifier.kind
            && crate::mana::modifier_is_live(state, modifier)
        {
            total += amount.max(0);
        }
    }
    total.max(0)
}

/// R1180000: Spell Damage from acting `spellDamageAura`s, to their controller (and the opponent if `both`),
/// by declared `spellDamage` (R386).
fn spell_damage_auras_for(state: &GameState, player: PlayerId) -> i32 {
    let mut total = 0;
    for side in crate::wire::PLAYER_IDS {
        for card in acting_texts_with(state, side, crate::texts::Feature::spell_damage_aura) {
            for text in crate::scripts::texts_of(state, card) {
                let Some(aura) = text.flags.spell_damage_aura else {
                    continue;
                };
                if side == player || aura.both == Some(true) {
                    total += crate::params::declared_or(state, card, "spellDamage", aura.amount).max(0);
                }
            }
        }
    }
    total
}

/// E6: a Spell's raise, its controller's Spell Damage.
fn spell_damage_for(state: &GameState, source: Option<&CardInstance>) -> i32 {
    let Some(source) = source else {
        return 0;
    };
    let controller = if source.zone.z() == ZoneName::Resolving {
        source.zone.player()
    } else {
        source.controller
    };
    spell_damage_if_cast(state, source, controller)
}

/// E6, R8393000: `card`'s raise were `caster` to cast it now.
pub fn spell_damage_if_cast(state: &GameState, card: &CardInstance, caster: PlayerId) -> i32 {
    // R5865219: or one "Affected by Spell Damage".
    if !crate::restrictions::is_spell_source(state, Some(card))
        && crate::scripts::flags_of(state, card).affected_by_spell_damage != Some(true)
    {
        return 0;
    }
    spell_damage_of(state, caster)
}

/// R5865945: a strike's raise, for the forecast; a combat source is no Spell, so only the flag raises it.
pub fn strike_raise(state: &GameState, source: &CardInstance, amount: i32) -> i32 {
    if amount <= 0 {
        return 0;
    }
    spell_damage_for(state, Some(source))
}

/// R42: killed but not yet collected (health 0 or less, or marked destroyed); a later hit never changes the
/// killer.
pub fn already_killed(state: &GameState, unit: &CardInstance) -> bool {
    // R4205000: a roomless steal destroyed it past anything, Indestructible included.
    if unit.unpreventable_destroy == Some(true) {
        return true;
    }
    let view = crate::layers::unit_view(state, unit);
    // §4.5 step 1: an Indestructible dies only when its max health is gone (R69).
    if has_keyword(&view.keywords, KeywordKind::Indestructible) {
        return view.max_health <= 0;
    }
    unit.marked_destroyed == Some(true) || view.health <= 0
}

/// R42, R89: credit the source when a hit takes an unkilled unit to 0 or less, not at death (#46); a survived
/// hit clears an older credit.
fn credit_killer(unit: &mut CardInstance, source: Option<&CardInstance>, killed_before: bool, after: i32) {
    if killed_before {
        return;
    }
    let Some(source) = source.filter(|_| after <= 0) else {
        unit.last_damaged_by = None;
        return;
    };
    // R412: a kill credit in force on the source names another unit (`kill_credit.rs`).
    let killer = crate::kill_credit::credited_killer_id(source, unit);
    unit.last_damaged_by = Some(killer);
}

/// R346: whether a hit skips §4.4 step 2: the source's Pierce (§10.4, #44, R1748001) or `ignore_armor`, as
/// R85's `lifesteal`.
pub fn pierces(state: &GameState, source: Option<&CardInstance>, flags: Option<&DamageFlags>) -> bool {
    if flags.is_some_and(|flags| flags.ignore_armor == Some(true)) {
        return true;
    }
    source.is_some_and(|source| pierces_in(&crate::layers::unit_view(state, source).keywords))
}

/// `pierces` with no `ignore_armor`, over the source's layered keywords.
pub fn pierces_in(keywords: &[Keyword]) -> bool {
    has_keyword(keywords, KeywordKind::Pierce)
}

/// Whether the source reads `kind` through the layers (§10.4).
fn source_has(state: &GameState, source: Option<&CardInstance>, kind: KeywordKind) -> bool {
    source.is_some_and(|source| has_keyword(&crate::layers::unit_view(state, source).keywords, kind))
}

/// Deal one damage instance; returns what was dealt (on the other hero if redirected, E9). A hit of 0 is no
/// instance: nothing triggers (R63).
pub fn deal_damage(sink: &mut DamageSink<'_>, args: DamageArgs) -> i32 {
    let amount_in = args.amount;
    if amount_in <= 0 {
        return 0;
    }
    // R5865213: an attack's hit from a delaying source is set aside.
    if crate::items::sets_aside(sink, &args) {
        return 0;
    }
    let Some(args) = onto_front(sink.state, args) else {
        return 0;
    };
    // E6: before step 1, a Spell's hit is raised by its controller's Spell Damage.
    let raised = amount_in + spell_damage_for(sink.state, args.source.as_ref());
    land_hit(sink, &args, raised, 0, &[])
}

/// R10343021: a hit on a Two-Man rear is its front's, and no hit on a front that is no Unit; a rear's own Burn
/// and Toxic stay its own.
fn onto_front(state: &GameState, args: DamageArgs) -> Option<DamageArgs> {
    let DamageTarget::Unit { instance } = &args.target else {
        return Some(args);
    };
    let via = args.flags.and_then(|flags| flags.via);
    if matches!(via, Some(KeywordKind::Burn | KeywordKind::Toxic)) {
        return Some(args);
    }
    let front = crate::zones::front_of(state, instance).is_some();
    let taker = crate::zones::taker_of(state, instance)?;
    if !front {
        return Some(args);
    }
    let target = DamageTarget::Unit {
        instance: taker.clone(),
    };
    Some(DamageArgs { target, ..args })
}

/// §4.4 from step 1, raised already: Trample excess (step 9) and redirects (E9) re-enter here so they are not
/// raised twice. `caught`: each guard catches once (R1204, R460).
fn land_hit(
    sink: &mut DamageSink<'_>,
    args: &DamageArgs,
    amount_in: i32,
    redirects: u32,
    caught: &[String],
) -> i32 {
    land(sink, args, amount_in, redirects, caught, false).dealt
}

/// What one instance dealt, and the Trample excess held back (R1848001).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Landed {
    dealt: i32,
    held: i32,
}

/// `land_hit`, `hold` returning the excess to the caller (`Landed::held`, R1848001).
fn land(
    sink: &mut DamageSink<'_>,
    args: &DamageArgs,
    amount_in: i32,
    redirects: u32,
    caught: &[String],
    hold: bool,
) -> Landed {
    let source = args.source.as_ref();
    let target = &args.target;
    let flags = args.flags.as_ref();
    if amount_in <= 0 {
        return Landed::default();
    }
    // §4: damage stays only on a field unit (R78); one gone or dormant (R13) is no target and the effect
    // fizzles (§8 Conventions).
    let unit: Option<CardInstance> = match target {
        DamageTarget::Unit { instance } => {
            let Some(live) = find_instance(sink.state, &instance.id).cloned() else {
                return Landed::default();
            };
            if !crate::zones::acts_on_field(sink.state, &live) {
                return Landed::default();
            }
            Some(live)
        }
        DamageTarget::Hero { .. } => None,
    };

    // R1849000: a Spell's hit on a Unit immune to Spell Damage is no instance (Divine Shield stays).
    if let Some(live) = &unit
        && crate::restrictions::spell_damage_cannot_reach(sink.state, source, live)
    {
        return Landed::default();
    }

    // R4591004: likewise for a Unit immune to damage (as R1849000).
    if let Some(live) = &unit
        && crate::effects::firewall::units_immune_now(sink.state, live)
    {
        return Landed::default();
    }

    // R5865204: a Spell's hit on a hero Immune to Spells is no instance.
    if let DamageTarget::Hero { player } = target
        && crate::items::spell_cannot_reach_hero(sink.state, source, *player)
    {
        return Landed::default();
    }

    // R5865000, §4.4 step 0: settle the crit once, then land again carrying it.
    if crate::crit::settles_crit(sink.state, source, flags) {
        let crit = crate::crit::rolls_crit(sink, source, flags);
        let mut rolled = args.flags.unwrap_or_default();
        rolled.crit_rolled = true;
        rolled.crit = crit.then_some(true);
        let mut amount = amount_in;
        if crit {
            // R5865000: a critical strike has Pierce.
            rolled.ignore_armor = Some(true);
            amount = crate::crit::crit_amount(amount_in);
        }
        let settled = DamageArgs {
            flags: Some(rolled),
            ..args.clone()
        };
        return land(sink, &settled, amount, redirects, caught, hold);
    }

    // R1849004, step 0a: on its controller's turn, own-turn redirects move a hero's hit to the opponent up to
    // their caps; the rest lands here.
    if let DamageTarget::Hero { player } = target
        && redirects < DAMAGE_REDIRECT_CAP
        && let Some(moved) = own_turn_redirect(sink, args, *player, amount_in, redirects, caught)
    {
        let rest = amount_in - moved.taken;
        let here = if rest > 0 {
            land_hit(sink, args, rest, redirects + 1, caught)
        } else {
            0
        };
        return Landed {
            dealt: moved.dealt + here,
            held: 0,
        };
    }

    // R3554007, §4.4 step 0b: a hit on a split-chained Unit is divided (rounded down) into chain hits; the
    // target's share is this hit's. R4599006: Spells skip members Immune to Spells.
    if flags.is_none_or(|flags| !flags.chain_hit)
        && let Some(live) = unit.as_ref()
        && let Some(chain) = live.split_chain
    {
        let members: Vec<CardInstance> =
            crate::geometry::chain_members(sink.state, chain, crate::geometry::ChainKind::Split)
                .into_iter()
                .filter(|member| {
                    member.id == live.id
                        || !crate::restrictions::spell_cannot_reach(sink.state, source, member)
                })
                .collect();
        if members.len() > 1 {
            let share = amount_in / members.len() as i32;
            let chained = chain_flags(flags);
            let mut dealt = 0;
            for member in &members {
                let hit = DamageArgs {
                    source: source.cloned(),
                    target: DamageTarget::Unit {
                        instance: member.clone(),
                    },
                    amount: share,
                    flags: Some(chained),
                };
                let got = land_hit(sink, &hit, share, redirects, caught);
                if member.id == live.id {
                    dealt = got;
                }
            }
            return Landed { dealt, held: 0 };
        }
    }

    // R5865212: an aura's ally chain splits it among its side's Units.
    if flags.is_none_or(|flags| !flags.chain_hit)
        && let Some(live) = unit.as_ref()
        && let Some(shares) = crate::items::ally_shares(sink.state, source, live, amount_in)
    {
        let chained = chain_flags(flags);
        let mut dealt = 0;
        for (member, share) in shares {
            let hit = DamageArgs {
                source: source.cloned(),
                target: DamageTarget::Unit {
                    instance: member.clone(),
                },
                amount: share,
                flags: Some(chained),
            };
            let got = land_hit(sink, &hit, share, redirects, caught);
            if member.id == live.id {
                dealt = got;
            }
        }
        return Landed { dealt, held: 0 };
    }

    // Step 1: Divine Shield negates the whole hit and is gone.
    if let Some(live) = &unit {
        let view = crate::layers::unit_view(sink.state, live);
        if has_keyword(&view.keywords, KeywordKind::DivineShield) && live.divine_shield_spent != Some(true) {
            if let Some(card) = find_instance_mut(sink.state, &live.id) {
                card.divine_shield_spent = Some(true);
            }
            sink.events.push(GameEvent::DivineShieldLost {
                instance_id: live.id.clone(),
            });
            return Landed::default();
        }
    }

    // Step 2: Armor unless pierced (R346), a hero's `hero_armor_of` (#84, R124); Fatigue pays it (R125), lose
    // health skips it (R18). Step 3 on a hero: `hero_hit_amount` (E6). R1360: `absorbed` is step 2's part.
    // R1841001: `struck`, halved on a hero. R2783001: `pierced`.
    let mut struck = amount_in;
    let mut amount = amount_in;
    let mut absorbed = 0;
    let mut pierced = false;
    let mut held_at_half: Option<String> = None;
    match (target, &unit) {
        (DamageTarget::Hero { player }, _) => {
            if flags.is_some_and(|flags| flags.half_to_heroes == Some(true)) {
                struck = amount_in / HALF_DAMAGE_TO_HEROES_DIVISOR;
            }
            let pierce = pierces(sink.state, source, flags);
            if !pierce {
                absorbed = hero_armor_of(sink.state, *player).clamp(0, struck);
            } else {
                pierced = hero_armor_of(sink.state, *player) > 0;
            }
            amount = hero_hit_amount(sink.state, *player, struck, pierce);
        }
        (DamageTarget::Unit { .. }, Some(live)) => {
            // R7772002.
            let armor = armor_of(&crate::layers::unit_view(sink.state, live).keywords)
                + crate::damage_rules::near_attack_armor(
                    sink.state,
                    live,
                    source,
                    crate::damage_rules::is_attacking(flags),
                );
            if !pierces(sink.state, source, flags) {
                amount = (amount - armor).max(0);
                absorbed = (amount_in - amount).max(0);
            } else {
                pierced = armor > 0;
            }
            // Step 3 on a Unit: the caps its own guards set on it (R2179005).
            if let Some(cap) = own_damage_cap(sink.state, live) {
                amount = amount.min(cap);
            }
            // R7772000, unless it converts.
            if !source.is_some_and(|source| crate::afflictions::converts_to(sink.state, source).is_some())
                && let Some(hold) = crate::damage_rules::half_hold_cap(sink.state, live)
                && amount > hold
            {
                amount = hold;
                held_at_half = Some(live.id.clone());
            }
        }
        (DamageTarget::Unit { .. }, None) => {}
    }
    // R5183000: read before step 5, so a hit to a floored hero's floor (R2201000) wears, as in `project_hit`.
    let wears = match target {
        DamageTarget::Hero { player } => armor_wears(sink.state, *player),
        DamageTarget::Unit { .. } => false,
    };

    // An Indestructible Unit past step 3 gets no Burn or Toxic (3a), no pool (3b), and stops the hit (4).
    let indestructible = amount > 0
        && unit.as_ref().is_some_and(|live| {
            has_keyword(
                &crate::layers::unit_view(sink.state, live).keywords,
                KeywordKind::Indestructible,
            )
        });

    // R3540003, §4.4 step 3a: a "Damage dealt Burns" (or "is Toxic") hit becomes Burn (or Toxic), skipping
    // steps 4 to 9; not on an Indestructible, nor from 0.
    if amount > 0
        && let Some(kind) = source.and_then(|source| crate::afflictions::converts_to(sink.state, source))
    {
        if !indestructible {
            crate::afflictions::afflict(sink, target, kind, amount);
        }
        // R5183000: Armor met it, so it wears.
        wear_hero_armor(sink, target, absorbed, wears);
        return Landed::default();
    }

    // R3550004, §4.4 step 3b: allies' first damage a turn is nullified past Armor, never on an
    // Indestructible. R4022000: `spend_pool` writes it (R5045000) only once the hit lands, so a canceled or
    // moved hit spends none. `project_hit` mirrors steps 1 to 4 (R4032000).
    let side = match target {
        DamageTarget::Hero { player } => Some(*player),
        DamageTarget::Unit { .. } => unit.as_ref().map(|live| live.controller),
    };
    let soaked: Vec<PoolSoak> = match side {
        Some(side) if amount > 0 && !indestructible => pool_soak(sink.state, side, amount),
        _ => Vec::new(),
    };
    amount -= soaked.iter().map(|soak| soak.take).sum::<i32>();

    // The zero rule (R63): a hit reduced to 0 stops before step 4 (§4.4). R1361: one Armor took whole is
    // `damageAbsorbed`, answered by nothing.
    if amount <= 0 {
        // R4022000: a pool that took the hit whole has been hit; R7772000.
        spend_pool(sink, args, &soaked);
        if let Some(id) = &held_at_half {
            crate::damage_rules::spend_half_hold(sink, id);
        }
        if absorbed > 0 && absorbed >= struck {
            sink.events.push(GameEvent::DamageAbsorbed {
                source_id: source.map(|card| card.id.clone()),
                target_id: crate::reduce::attack_target_id(target),
                absorbed,
                combat: flags.is_some_and(|flags| flags.combat == Some(true)),
                via: flags.and_then(|flags| flags.via),
            });
            let at = sink.events.len() - 1;
            crate::triggers::withhold_report(sink, at);
        }
        // R5183000: Armor took some or all, so it wears.
        wear_hero_armor(sink, target, absorbed, wears);
        return Landed::default();
    }

    // Step 4: Indestructible units take nothing, and emit no damage event.
    if indestructible {
        return Landed::default();
    }

    // R9663010, step 4: a friendly taker prevents what the Unit would take; a Trample's excess goes on.
    if let Some(live) = &unit
        && let Some(taker) = crate::damage_rules::friendly_damage_taker(sink.state, live)
    {
        let taker = taker.id.clone();
        let (taken, excess) = trample_split(sink.state, source, flags, live, amount);
        spend_pool(sink, args, &soaked);
        if let Some(id) = &held_at_half {
            crate::damage_rules::spend_half_hold(sink, id);
        }
        crate::damage_rules::gain_prevented(sink, &taker, taken);
        let held = send_excess(sink, args, &unit, excess, caught, hold);
        return Landed { dealt: 0, held };
    }

    // E5, E9, §4.4 step 4a: a hit lethal alone meets the replacements, which may move or cancel it.
    match lethal_replaced(sink, args, unit.as_ref(), amount, redirects, caught) {
        // R1704001: a canceled hit deals nothing, and emits no damage event.
        Some(LethalHitTo::Canceled) => return Landed::default(),
        Some(LethalHitTo::Target(to)) => {
            let to = *to;
            // R1204: a guard catches a hit once; only a Unit destination names its catcher.
            let mut next_caught: Vec<String> = caught.to_vec();
            if let DamageTarget::Unit { instance } = &to {
                next_caught.push(instance.id.clone());
            }
            let redirected = DamageArgs {
                target: to,
                ..args.clone()
            };
            return land(sink, &redirected, amount_in, redirects + 1, &next_caught, hold);
        }
        None => {}
    }

    // R4022000: past step 4a, its pool is spent; a moved hit soaks at its new target. R7772000.
    spend_pool(sink, args, &soaked);
    if let Some(id) = &held_at_half {
        crate::damage_rules::spend_half_hold(sink, id);
    }

    // Step 5: apply, capping what a Trample source deals to a unit at its health (R63).
    let (dealt, trample_excess) = match &unit {
        Some(live) => trample_split(sink.state, source, flags, live, amount),
        None => (amount, 0),
    };

    // R63's zero rule for the Trample cap: a unit at 0 or less takes nothing, no instance; step 9 sends it
    // all.
    if dealt <= 0 {
        let held = send_excess(sink, args, &unit, trample_excess, caught, hold);
        return Landed { dealt: 0, held };
    }

    // R42: killed before this hit, which then kills nothing.
    let killed_before = unit.as_ref().is_some_and(|live| already_killed(sink.state, live));
    match (target, &unit) {
        (DamageTarget::Unit { .. }, Some(live)) => {
            let before = crate::layers::unit_view(sink.state, live).health;
            if let Some(card) = find_instance_mut(sink.state, &live.id) {
                card.damage += dealt;
                credit_killer(card, source, killed_before, before - dealt);
            }
        }
        (DamageTarget::Hero { player }, _) => {
            // #936 B13, B14: a Duos hero's own HP first, then its team's pool.
            crate::duos_life::hero_loses(sink.state, *player, dealt);
        }
        (DamageTarget::Unit { .. }, None) => {}
    }
    crate::items::note_damaged(sink.state, target);

    sink.events.push(GameEvent::Damage {
        source_id: source.map(|card| card.id.clone()),
        target_id: crate::reduce::attack_target_id(target),
        amount: dealt,
        combat: flags.is_some_and(|flags| flags.combat == Some(true)),
        absorbed,
        // R2783001: the hit's route first, else Pierce where it took the hit past Armor.
        via: flags
            .and_then(|flags| flags.via)
            .or(pierced.then_some(KeywordKind::Pierce)),
        // R5865000: the client's "!".
        crit: flags.and_then(|flags| flags.crit),
    });
    let damage_at = sink.events.len() - 1;
    // R9663050.
    if let Some(source_card) = source {
        crate::heroic::note_hit(sink.state, source_card);
    }
    // R5183000: past step 4a, its Armor wears (a canceled or moved hit spent no pool either, R4022000).
    wear_hero_armor(sink, target, absorbed, wears);

    // Step 6: the trigger loop answers the `damage` event (§10.3).

    // Step 7: Poisonous destroys a damaged unit.
    if let (Some(live), Some(source_card)) = (&unit, source)
        && dealt >= 1
        && (source_has(sink.state, Some(source_card), KeywordKind::Poisonous)
            || flags.is_some_and(|flags| flags.poisonous == Some(true)))
        && let Some(card) = find_instance_mut(sink.state, &live.id)
    {
        card.marked_destroyed = Some(true);
        // R42: Poisonous destroys it unless something killed it first.
        if !killed_before {
            let killer = crate::kill_credit::credited_killer_id(source_card, card);
            card.last_damaged_by = Some(killer);
            // R2783001: its `destroyed` says Poisonous, first route kept.
            note_death_via(sink, &live.id, KeywordKind::Poisonous);
        }
    }

    // R5236010: Fragile: a hit that lowered its Health (ticks too) destroys it at the state check, unless
    // Indestructible.
    if let Some(live) = &unit
        && dealt >= 1
        && crate::layers::unit_has(sink.state, live, KeywordKind::Fragile)
        && let Some(card) = find_instance_mut(sink.state, &live.id)
    {
        card.marked_destroyed = Some(true);
        if !killed_before {
            if let Some(source_card) = source {
                let killer = crate::kill_credit::credited_killer_id(source_card, card);
                card.last_damaged_by = Some(killer);
            }
            note_death_via(sink, &live.id, KeywordKind::Fragile);
        }
    }

    // R8517000: a hit that dooms the unit (lethal, Poisonous, Fragile) is what its `destroyed` answers.
    if let Some(live) = &unit {
        let doomed = find_instance(sink.state, &live.id).is_some_and(|card| {
            card.marked_destroyed == Some(true) || crate::layers::unit_view(sink.state, card).health <= 0
        });
        if doomed {
            crate::causes::note_doomed(sink, &live.id, damage_at);
            #[cfg(feature = "testkit")]
            crate::testkit::seams::record_dooming_hit(sink, &live.id, damage_at);
        }
    }

    // MD-D31, R1124: exile on damage: the next state check exiles the marked Unit ahead of deaths (§4.5 step
    // 1).
    if let (Some(live), Some(source_card)) = (&unit, source)
        && dealt >= 1
        && crate::scripts::flags_of(sink.state, source_card).exiles_on_damage == Some(true)
        && let Some(card) = find_instance_mut(sink.state, &live.id)
    {
        card.marked_exiled = Some(true);
    }

    // R3550002, §4.4 step 7: a Unit dealt 1+ by this card is Frozen (not one gone, R174).
    if let (Some(live), Some(source_card)) = (&unit, source)
        && dealt >= 1
        && crate::scripts::flags_of(sink.state, source_card).freezes_damaged == Some(true)
        && find_instance(sink.state, &live.id)
            .is_some_and(|card| crate::zones::acts_on_field(sink.state, card))
    {
        let landed = crate::freeze::freeze_unit(sink, &live.id);
        if landed {
            crate::freeze::note_subdued(sink.state, source_card.controller, live);
        }
    }

    // R5865218: a freezing crit.
    if let (Some(live), Some(source_card)) = (&unit, source)
        && flags.is_some_and(|flags| flags.crit == Some(true))
        && crate::scripts::flags_of(sink.state, source_card).crits_freeze == Some(true)
        && find_instance(sink.state, &live.id)
            .is_some_and(|card| crate::zones::acts_on_field(sink.state, card))
    {
        let landed = crate::freeze::freeze_unit(sink, &live.id);
        if landed {
            crate::freeze::note_subdued(sink.state, source_card.controller, live);
        }
    }

    // R7771003: "The Hotness rk7": a Unit dealing an enemy Unit 1 or more Allures it.
    if let (Some(live), Some(source_card)) = (&unit, source) {
        crate::ranks::allure_on_damage(sink, source_card, live, dealt);
    }

    // R3540002: "Damage also Burns N" (or Toxic) adds N to a survivor after Poisonous and exile; R4783001:
    // "Damage dealt also Burns" adds what was dealt.
    if let Some(source_card) = source {
        crate::afflictions::ride_damage(sink, source_card, target, dealt);
    }

    // Step 8: Lifesteal heals the source's controller by what was dealt; an effect may state it (R85).
    let source_has_lifesteal = source_has(sink.state, source, KeywordKind::Lifesteal);
    if let Some(source_card) = source
        && (source_has_lifesteal || flags.is_some_and(|flags| flags.lifesteal == Some(true)))
    {
        lifesteal_heal(sink, source_card.controller, dealt);
    }

    // R1849003, step 8a: what a reflecting Unit took is dealt again, from it.
    if let Some(live) = &unit {
        reflect_damage(sink, live, source, flags, dealt);
    }

    // R3554007, §4.4 step 8b: a shared-chained Unit's damage echoes to each other member as a chain hit,
    // once. R4599006: Spells skip one Immune to Spells.
    if dealt > 0
        && flags.is_none_or(|flags| !flags.chain_hit)
        && let Some(live) = &unit
        && let Some(chain) = live.shared_chain
    {
        let chained = chain_flags(flags);
        if crate::geometry::is_spread_chain(sink.state, chain) {
            let members: Vec<CardInstance> =
                crate::geometry::chain_members(sink.state, chain, crate::geometry::ChainKind::Spread)
                    .into_iter()
                    .filter(|member| {
                        member.id == live.id
                            || !crate::restrictions::spell_cannot_reach(sink.state, source, member)
                    })
                    .collect();
            for (member, share) in crate::items::spread_shares(members, dealt) {
                let hit = DamageArgs {
                    source: source.cloned(),
                    target: DamageTarget::Unit { instance: member },
                    amount: share,
                    flags: Some(chained),
                };
                land_hit(sink, &hit, share, redirects, caught);
            }
        }
        let echoed = if crate::geometry::is_spread_chain(sink.state, chain) {
            Vec::new()
        } else {
            crate::geometry::chain_members(sink.state, chain, crate::geometry::ChainKind::Shared)
        };
        for member in echoed {
            if member.id == live.id || crate::restrictions::spell_cannot_reach(sink.state, source, &member) {
                continue;
            }
            let hit = DamageArgs {
                source: source.cloned(),
                target: DamageTarget::Unit {
                    instance: member.clone(),
                },
                amount: dealt,
                flags: Some(chained),
            };
            land_hit(sink, &hit, dealt, redirects, caught);
        }
    }

    // R5865211: an enemy chain's echoes.
    if dealt > 0
        && flags.is_none_or(|flags| !flags.chain_hit)
        && let Some(live) = &unit
    {
        let chained = chain_flags(flags);
        let mut owed = crate::items::enemy_echoes(sink.state, source, live, dealt);
        owed.extend(crate::items::enemy_spreads(sink.state, source, live, dealt));
        for (member, echo) in owed {
            let hit = DamageArgs {
                source: source.cloned(),
                target: DamageTarget::Unit { instance: member },
                amount: echo,
                flags: Some(chained),
            };
            land_hit(sink, &hit, echo, redirects, caught);
        }
    }

    // Step 9: Trample sends the excess on (`send_excess`).
    let held = send_excess(sink, args, &unit, trample_excess, caught, hold);
    Landed { dealt, held }
}

/// §4.4 step 5: what `amount` deals `unit`, a Trample source's capped at its health (R63), and that excess.
fn trample_split(
    state: &GameState,
    source: Option<&CardInstance>,
    flags: Option<&DamageFlags>,
    unit: &CardInstance,
    amount: i32,
) -> (i32, i32) {
    let health = crate::layers::unit_view(state, unit).health;
    // E6: a Spell's printed or stated Trample; R1750000: a Unit's on its attack only; R1848001: neighbour
    // Trample.
    let trample = flags.is_some_and(|flags| flags.trample == Some(true) || flags.trample_onto.is_some())
        || (source_has(state, source, KeywordKind::Trample)
            && (flags.is_some_and(|flags| flags.attacking == Some(true))
                || crate::restrictions::is_spell_source(state, source)));
    if trample && amount > health {
        let dealt = health.max(0);
        (dealt, amount - dealt)
    } else {
        (amount, 0)
    }
}

/// §4.4 step 4a (E5, E9): if `amount` alone is lethal (R44; a Duos hero's with its pool, #936 B17), what the
/// replacements did (`lethal_hit_window`). ME-LETHALGUARD (R1204): opens for an unkilled Unit too (R42).
/// `None` lets it go on.
fn lethal_replaced(
    sink: &mut DamageSink<'_>,
    args: &DamageArgs,
    unit: Option<&CardInstance>,
    amount: i32,
    redirects: u32,
    caught: &[String],
) -> Option<LethalHitTo> {
    if amount <= 0 || redirects >= DAMAGE_REDIRECT_CAP {
        return None;
    }
    let lethal = match (&args.target, unit) {
        (DamageTarget::Hero { player }, _) => {
            crate::duos_life::effective_life(sink.state, *player) - amount <= 0
        }
        (DamageTarget::Unit { .. }, Some(live)) => {
            !already_killed(sink.state, live)
                && crate::layers::unit_view(sink.state, live).health - amount <= 0
        }
        (DamageTarget::Unit { .. }, None) => false,
    };
    if !lethal {
        return None;
    }
    crate::replacements::lethal_hit_window(sink, &args.target, amount, args.source.as_ref(), caught)
}

/// §4.4 step 9: send a Trample excess on unraised, keeping its catchers (R1204), to the hero, the neighbours
/// (R1848001) or a holding caller; returns what is held.
fn send_excess(
    sink: &mut DamageSink<'_>,
    args: &DamageArgs,
    unit: &Option<CardInstance>,
    excess: i32,
    caught: &[String],
    hold: bool,
) -> i32 {
    if excess <= 0 {
        return 0;
    }
    if hold {
        return excess;
    }
    if let (Some(onto), Some(struck)) = (args.flags.and_then(|flags| flags.trample_onto), unit) {
        if onto == TrampleOnto::Right {
            trample_right(sink, args, struck, excess, caught);
        } else {
            trample_onto_adjacent(sink, args, struck, excess, onto, caught);
        }
        return 0;
    }
    let to_hero = DamageArgs {
        source: args.source.clone(),
        target: DamageTarget::Hero {
            player: controller_of_now(unit, &args.target),
        },
        amount: excess,
        flags: trample_route(args.flags),
    };
    land_hit(sink, &to_hero, excess, 0, caught);
    0
}

/// R2783001: a Trample excess's flags, the hit's own with Trample for its route.
fn trample_route(flags: Option<DamageFlags>) -> Option<DamageFlags> {
    Some(DamageFlags {
        via: Some(KeywordKind::Trample),
        ..flags.unwrap_or_default()
    })
}

/// R2783001: note the keyword behind a Unit's death (`Frontier::death_via`, first kept).
pub(crate) fn note_death_via(sink: &mut DamageSink<'_>, id: &str, via: KeywordKind) {
    sink.frontier
        .get_mut()
        .death_via
        .entry(id.to_string())
        .or_insert(via);
}

/// R1848001 (Stinkyscape #3): an excess onto the target's §3.1 neighbours, as Cleave's (R1081000), skipping a
/// Unit a Spell may not affect (R81), then the hero with `AdjacentAndHero`. One neighbour first (match rng),
/// each a new instance; one taking it whole stops it.
fn trample_onto_adjacent(
    sink: &mut DamageSink<'_>,
    args: &DamageArgs,
    struck: &CardInstance,
    excess: i32,
    onto: TrampleOnto,
    caught: &[String],
) {
    let mut neighbours = adjacent_units_of(sink.state, struck, args.source.as_ref());
    if neighbours.len() == 2 && sink.rng.int(2) == 1 {
        neighbours.reverse();
    }
    let mut left = excess;
    for neighbour in neighbours {
        if left <= 0 {
            return;
        }
        let hit = DamageArgs {
            source: args.source.clone(),
            target: DamageTarget::Unit { instance: neighbour },
            amount: left,
            flags: Some(DamageFlags {
                trample: Some(true),
                trample_onto: None,
                via: Some(KeywordKind::Trample),
                ..args.flags.unwrap_or_default()
            }),
        };
        left = land(sink, &hit, left, 0, caught, true).held;
    }
    if onto == TrampleOnto::AdjacentAndHero && left > 0 {
        let to_hero = DamageArgs {
            source: args.source.clone(),
            target: DamageTarget::Hero {
                player: struck.controller,
            },
            amount: left,
            flags: trample_route(args.flags),
        };
        land_hit(sink, &to_hero, left, 0, caught);
    }
}

/// R7772003: an excess onto the Unit to the right, unraised, rolling on.
fn trample_right(
    sink: &mut DamageSink<'_>,
    args: &DamageArgs,
    struck: &CardInstance,
    excess: i32,
    caught: &[String],
) {
    let Some(next) = crate::damage_rules::unit_on_right(sink.state, struck, args.source.as_ref()) else {
        return;
    };
    let hit = DamageArgs {
        source: args.source.clone(),
        target: DamageTarget::Unit { instance: next },
        amount: excess,
        flags: Some(DamageFlags {
            via: Some(KeywordKind::Trample),
            ..args.flags.unwrap_or_default()
        }),
    };
    land_hit(sink, &hit, excess, 0, caught);
}

/// R1848001: the reachable acting Units beside `struck` (not Dormant, R1839000, R4453000), lower lane first.
fn adjacent_units_of(
    state: &GameState,
    struck: &CardInstance,
    source: Option<&CardInstance>,
) -> Vec<CardInstance> {
    // R3546001: beside a GIGA in either of its lanes, in both; a GIGA beside the struck is met once.
    let mut met: Vec<String> = vec![struck.id.clone()];
    let mut out: Vec<CardInstance> = Vec::new();
    for slot in crate::giga::adjacent_slots(state, struck) {
        let Some(neighbour) = crate::giga::occupant_at(state, slot).cloned() else {
            continue;
        };
        if met.contains(&neighbour.id) {
            continue;
        }
        met.push(neighbour.id.clone());
        if crate::zones::is_adjacent_card(state, struck, &neighbour)
            && !crate::slumber::is_slumbering(&neighbour)
            && !crate::restrictions::spell_cannot_reach(state, source, &neighbour)
        {
            out.push(neighbour);
        }
    }
    out
}

/// R3550004: a pool card's note `{ turns, used }`, refilled when its controller's `turns_started` moves.
const DAMAGE_POOL_KEY: &str = "@damagePool";

/// R3550004: what `card`'s pool soaked this turn (else 0), as `query::damage_pool_left` reads.
pub(crate) fn damage_pool_used(state: &GameState, card: &CardInstance) -> i32 {
    card.memory
        .get(DAMAGE_POOL_KEY)
        .filter(|record| {
            record.get("turns").and_then(serde_json::Value::as_i64)
                == Some(i64::from(state.players[card.controller].turns_started))
        })
        .and_then(|record| record.get("used").and_then(serde_json::Value::as_i64))
        .map_or(0, |used| used as i32)
}

/// R3550004: one pool's share of a hit (§4.4 step 3b), written once it lands (R4022000).
struct PoolSoak {
    card_id: String,
    take: i32,
    /// The card's note once it has soaked `take` (`DAMAGE_POOL_KEY`).
    note: serde_json::Value,
}

/// R3550004 (Stinkyscape+ #42), §4.4 step 3b: each pool acting for `player`, in R68's order, soaks what its
/// declared `pool` (R386) has left. Reads only (R4022000).
fn pool_soak(state: &GameState, player: PlayerId, amount: i32) -> Vec<PoolSoak> {
    let mut rest = amount;
    let mut soaked = Vec::new();
    for card in acting_texts_with(state, player, crate::texts::Feature::damage_pool) {
        if rest <= 0 {
            break;
        }
        let Some(pool) = crate::scripts::flags_of(state, card).damage_pool else {
            continue;
        };
        // R386: the card's declared `pool` where it has one.
        let cap = crate::params::declared_or(state, card, "pool", pool).max(0);
        let used = damage_pool_used(state, card);
        let take = rest.min(cap - used);
        if take <= 0 {
            continue;
        }
        let turns = state.players[card.controller].turns_started;
        soaked.push(PoolSoak {
            card_id: card.id.clone(),
            take,
            note: serde_json::json!({ "turns": turns, "used": used + take }),
        });
        rest -= take;
    }
    soaked
}

/// R4022000: the hit landed; each pool notes its soak. R5045000: `damageNullified`, off the frontier as
/// `damageAbsorbed` (R1361), so no R68 number or hash moves.
fn spend_pool(sink: &mut DamageSink<'_>, args: &DamageArgs, soaked: &[PoolSoak]) {
    for soak in soaked {
        if let Some(live) = find_instance_mut(sink.state, &soak.card_id) {
            live.memory.insert(DAMAGE_POOL_KEY.to_string(), soak.note.clone());
        }
        sink.events.push(GameEvent::DamageNullified {
            instance_id: soak.card_id.clone(),
            source_id: args.source.as_ref().map(|card| card.id.clone()),
            target_id: crate::reduce::attack_target_id(&args.target),
            amount: soak.take,
            combat: args
                .flags
                .as_ref()
                .is_some_and(|flags| flags.combat == Some(true)),
        });
        let at = sink.events.len() - 1;
        crate::triggers::withhold_report(sink, at);
    }
}

/// R4032000: a projection's pool soaks so far (§4.4 step 3b), so each pool is spent once per forecast.
/// R5183000: and each hero's Armor wear.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectedPools {
    soaked: PerPlayer<i32>,
    worn: PerPlayer<i32>,
}

/// R4032000: §4.4 steps 1 to 4 as `land` reads them: Divine Shield, Armor (R346), divisors, caps, 3a's
/// conversion (R3540003), 3b's pools past `pools` (R3550004). Writes no state but `pools` (soaks, wear:
/// R5183000); 0a, 0b and 4a are not projected.
pub fn project_hit(
    state: &GameState,
    source: Option<&CardInstance>,
    target: &DamageTarget,
    amount: i32,
    pools: &mut ProjectedPools,
) -> i32 {
    covered(
        state,
        target,
        project_hit_as(state, source, target, amount, pools, false),
    )
}

/// `project_hit` for an attacker's strike (R7772002).
pub fn project_strike(
    state: &GameState,
    attacker: &CardInstance,
    target: &DamageTarget,
    amount: i32,
    pools: &mut ProjectedPools,
) -> i32 {
    covered(
        state,
        target,
        project_strike_uncovered(state, attacker, target, amount, pools),
    )
}

/// `project_strike` before a friendly taker prevents it (R9663010), for a Trample's excess, which goes on.
pub fn project_strike_uncovered(
    state: &GameState,
    attacker: &CardInstance,
    target: &DamageTarget,
    amount: i32,
    pools: &mut ProjectedPools,
) -> i32 {
    project_hit_as(state, Some(attacker), target, amount, pools, true)
}

/// R9663010: what of `dealt` lands on `target`: nothing on a Unit whose damage another friendly card takes.
pub fn covered(state: &GameState, target: &DamageTarget, dealt: i32) -> i32 {
    match target {
        DamageTarget::Unit { instance }
            if dealt > 0 && crate::damage_rules::friendly_damage_taker(state, instance).is_some() =>
        {
            0
        }
        _ => dealt,
    }
}

fn project_hit_as(
    state: &GameState,
    source: Option<&CardInstance>,
    target: &DamageTarget,
    amount: i32,
    pools: &mut ProjectedPools,
    attacking: bool,
) -> i32 {
    if amount <= 0 {
        return 0;
    }
    let pierce = pierces(state, source, None);
    if let DamageTarget::Hero { player } = target
        && crate::items::spell_cannot_reach_hero(state, source, *player)
    {
        return 0;
    }
    let (side, after) = match target {
        // R5183000: met Armor wears for the next hit.
        DamageTarget::Hero { player } => (
            *player,
            hero_hit_wearing(state, *player, amount, pierce, &mut pools.worn[*player]),
        ),
        DamageTarget::Unit { instance } => {
            // R10343021: a Two-Man rear's hit is its front's.
            let Some(instance) = crate::zones::taker_of(state, instance) else {
                return 0;
            };
            // R4591004: a Unit immune to damage takes nothing; R5237010: nor from a tag it is immune to
            // (`spell_damage_cannot_reach`).
            if crate::effects::firewall::units_immune_now(state, instance)
                || crate::restrictions::tag_cannot_reach(state, source, instance)
            {
                return 0;
            }
            let view = crate::layers::unit_view(state, instance);
            // Step 1, and step 4 read first: a shield's hit and an Indestructible's spend no pool.
            if (has_keyword(&view.keywords, KeywordKind::DivineShield)
                && instance.divine_shield_spent != Some(true))
                || has_keyword(&view.keywords, KeywordKind::Indestructible)
            {
                return 0;
            }
            let armor = armor_of(&view.keywords)
                + crate::damage_rules::near_attack_armor(state, instance, source, attacking);
            let after_armor = if pierce { amount } else { (amount - armor).max(0) };
            let capped = unit_damage_cap(state, instance).map_or(after_armor, |cap| after_armor.min(cap));
            (instance.controller, capped)
        }
    };
    if after <= 0 || source.is_some_and(|source| crate::afflictions::converts_to(state, source).is_some()) {
        return 0;
    }
    // Step 3b: the side's pools take their sum's part (R68's order).
    let left: i32 = acting_texts_with(state, side, crate::texts::Feature::damage_pool)
        .iter()
        .filter_map(|card| crate::query::damage_pool_left(state, card))
        .sum();
    let take = after.min(left - pools.soaked[side]).max(0);
    pools.soaked[side] += take;
    after - take
}

/// R1849004: an own-turn redirect's note, `{ turn, moved }`, as an Activate notes its uses.
const OWN_TURN_REDIRECT_KEY: &str = "ownTurnRedirect";

/// R1849004: what `card`'s redirect moved this turn (else 0), as `query::own_turn_redirect_left` reads
/// (R2476000).
pub(crate) fn own_turn_redirect_moved(state: &GameState, card: &CardInstance) -> i32 {
    card.memory
        .get(OWN_TURN_REDIRECT_KEY)
        .filter(|record| {
            record.get("turn").and_then(serde_json::Value::as_i64) == Some(i64::from(state.turn))
        })
        .and_then(|record| record.get("moved").and_then(serde_json::Value::as_i64))
        .map_or(0, |moved| moved as i32)
}

/// What an own-turn redirect took off the hero and dealt the opponent's.
struct Moved {
    taken: i32,
    dealt: i32,
}

/// R1849004 (Stinkyscape #5), §4.4 step 0a: on `player`'s turn, each redirect in R68's order moves its cap's
/// rest of the hero's hit to the opponent's (Radiant: double). `None` if nothing moved.
fn own_turn_redirect(
    sink: &mut DamageSink<'_>,
    args: &DamageArgs,
    player: PlayerId,
    amount: i32,
    redirects: u32,
    caught: &[String],
) -> Option<Moved> {
    if sink.state.active != player {
        return None;
    }
    let mut rest = amount;
    let mut dealt = 0;
    // Copied: each hit moved changes the board.
    let redirecting: Vec<CardInstance> =
        acting_texts_with(sink.state, player, crate::texts::Feature::own_turn_redirect)
            .into_iter()
            .filter(|card| {
                crate::scripts::flags_of(sink.state, card)
                    .own_turn_redirect
                    .is_some()
            })
            .cloned()
            .collect();
    for card in redirecting {
        if rest <= 0 {
            break;
        }
        let Some(redirect) = crate::scripts::flags_of(sink.state, &card).own_turn_redirect else {
            continue;
        };
        // R386: the declared `cap` and `multiplier` where present.
        let cap = crate::params::declared_or(sink.state, &card, "cap", redirect.cap).max(0);
        let multiplier =
            crate::params::declared_or(sink.state, &card, "multiplier", redirect.multiplier.unwrap_or(1))
                .max(1);
        let turn = sink.state.turn;
        let used = own_turn_redirect_moved(sink.state, &card);
        let take = rest.min(cap - used);
        if take <= 0 {
            continue;
        }
        if let Some(live) = find_instance_mut(sink.state, &card.id) {
            live.memory.insert(
                OWN_TURN_REDIRECT_KEY.to_string(),
                serde_json::json!({ "turn": turn, "moved": used + take }),
            );
        }
        let opponent = opponent_of(player);
        sink.events.push(GameEvent::Redirected {
            what: RedirectWhat::Damage,
            from_id: format!("hero-{player}"),
            to_id: format!("hero-{opponent}"),
            by_instance_id: Some(card.id.clone()),
        });
        let moved = DamageArgs {
            target: DamageTarget::Hero { player: opponent },
            ..args.clone()
        };
        dealt += land_hit(
            sink,
            &moved,
            take.saturating_mul(multiplier),
            redirects + 1,
            caught,
        );
        rest -= take;
    }
    if rest == amount {
        return None;
    }
    Some(Moved {
        taken: amount - rest,
        dealt,
    })
}

/// R1849003 (Stinkyscape #104), §4.4 step 8a: deal a reflecting `unit`'s damage again from it to the enemy
/// hero (Radiant: and the striking attacker). A reflection is no strike, so two Radiant Platings stop.
fn reflect_damage(
    sink: &mut DamageSink<'_>,
    unit: &CardInstance,
    source: Option<&CardInstance>,
    flags: Option<&DamageFlags>,
    dealt: i32,
) {
    let text = crate::scripts::flags_of(sink.state, unit);
    let to_hero = text.reflects_damage == Some(true);
    let to_attacker =
        text.reflects_to_attacker == Some(true) && flags.is_some_and(|flags| flags.attacking == Some(true));
    if !(to_hero || to_attacker) || dealt <= 0 {
        return;
    }
    let Some(now) = find_instance(sink.state, &unit.id).cloned() else {
        return;
    };
    if to_hero {
        let hit = DamageArgs {
            source: Some(now.clone()),
            target: DamageTarget::Hero {
                player: opponent_of(now.controller),
            },
            amount: dealt,
            flags: None,
        };
        land_hit(sink, &hit, dealt, 0, &[]);
    }
    if !to_attacker {
        return;
    }
    let Some(attacker) = source.and_then(|source| find_instance(sink.state, &source.id).cloned()) else {
        return;
    };
    if !crate::zones::acts_on_field(sink.state, &attacker) {
        return;
    }
    let hit = DamageArgs {
        source: Some(now),
        target: DamageTarget::Unit { instance: attacker },
        amount: dealt,
        flags: None,
    };
    land_hit(sink, &hit, dealt, 0, &[]);
}

/// The target's controller as it stands now.
fn controller_of_now(unit: &Option<CardInstance>, target: &DamageTarget) -> PlayerId {
    match unit {
        Some(live) => live.controller,
        None => controller_of(target),
    }
}

/// §6.3 Heal: units cap at max health, heroes do not. E5, E8: "would be healed" replacements come first
/// (R462). R1180003: only an unreplaced heal is multiplied (Meditative+ #7), capped.
pub fn heal_unit(sink: &mut DamageSink<'_>, instance: &CardInstance, amount: i32) -> i32 {
    heal_unit_by(sink, instance, amount, true)
}

/// R1180003: "heal up to N" on a unit, a floor no multiplier passes (§6.3).
pub fn heal_unit_up_to_amount(sink: &mut DamageSink<'_>, instance: &CardInstance, amount: i32) -> i32 {
    heal_unit_by(sink, instance, amount, false)
}

/// A unit's heal. R1180003: `multiplied` is whether its controller's healing multiplier reaches it.
fn heal_unit_by(sink: &mut DamageSink<'_>, instance: &CardInstance, amount: i32, multiplied: bool) -> i32 {
    let stated = amount;
    if stated <= 0 {
        return 0;
    }
    let live = crate::zones::live_or(sink.state, instance);
    if crate::replacements::healing_replaced(
        sink,
        &DamageTarget::Unit {
            instance: live.clone(),
        },
        stated,
    ) {
        return 0;
    }
    let stated = if multiplied {
        crate::items::healed_amount(sink.state, live.controller, stated)
    } else {
        stated
    };
    let damage_now = find_instance(sink.state, &live.id).map_or(live.damage, |card| card.damage);
    let healed = damage_now.min(stated);
    if let Some(card) = find_instance_mut(sink.state, &live.id) {
        card.damage -= healed;
    }
    if healed > 0 {
        sink.events.push(GameEvent::Healed {
            target_id: live.id.clone(),
            amount: healed,
            via: None,
        });
    }
    healed
}

pub fn heal_hero(sink: &mut DamageSink<'_>, player: PlayerId, amount: i32) -> i32 {
    heal_hero_by(sink, player, amount, true, None)
}

/// §4.4 step 8: Lifesteal's heal, `heal_hero` whose `healed` says Lifesteal (R2783001).
pub fn lifesteal_heal(sink: &mut DamageSink<'_>, player: PlayerId, amount: i32) -> i32 {
    heal_hero_by(sink, player, amount, true, Some(KeywordKind::Lifesteal))
}

/// A hero's heal. R1180003: `multiplied` for amounts, not "heal up to N" (§6.3); `via` names its keyword
/// (R2783001).
fn heal_hero_by(
    sink: &mut DamageSink<'_>,
    player: PlayerId,
    amount: i32,
    multiplied: bool,
    via: Option<KeywordKind>,
) -> i32 {
    if amount <= 0 {
        return 0;
    }
    let healed = amount;
    if healed <= 0 {
        return 0;
    }
    if crate::replacements::healing_replaced(sink, &DamageTarget::Hero { player }, healed) {
        return 0;
    }
    // R1180003: the unreplaced heal, multiplied.
    let healed = if multiplied {
        crate::items::healed_amount(sink.state, player, healed)
    } else {
        healed
    };
    // #936 B14: a spent Duos hero heals its team's pool up to its cap.
    let healed = crate::duos_life::hero_heals(sink.state, player, healed);
    if healed <= 0 {
        return 0;
    }
    sink.events.push(GameEvent::Healed {
        target_id: format!("hero-{player}"),
        amount: healed,
        via,
    });
    healed
}

/// "Heal to full" removes all damage; "heal up to N" raises a hero to at least N (§6.3).
pub fn heal_to_full(sink: &mut DamageSink<'_>, instance: &CardInstance) -> i32 {
    let damage = find_instance(sink.state, &instance.id).map_or(instance.damage, |card| card.damage);
    heal_unit(sink, instance, damage)
}

pub fn heal_hero_up_to(sink: &mut DamageSink<'_>, player: PlayerId, floor: i32) -> i32 {
    let health = sink.state.players[player].hero.health;
    if health >= floor {
        return 0;
    }
    // R1180003: a floor, not an amount, so no healing multiplier pushes it past N.
    heal_hero_by(sink, player, floor - health, false, None)
}

/// R18: lose health is not damage. No pipeline, no armor, no cap, no on-damage effects.
pub fn lose_health(sink: &mut DamageSink<'_>, player: PlayerId, amount: i32) -> i32 {
    if amount <= 0 {
        return 0;
    }
    // R2201000: a floored hero loses no more than it has above its floor.
    let lost = match crate::state::hero_floor_of(sink.state, player) {
        Some(floor) => amount.min((sink.state.players[player].hero.health - floor).max(0)),
        None => amount,
    };
    if lost <= 0 {
        return 0;
    }
    // #936 B13, B14: a Duos hero's own HP first, then its team's pool.
    crate::duos_life::hero_loses(sink.state, player, lost);
    sink.events.push(GameEvent::HealthLost { player, amount: lost });
    lost
}

/// E7: "Set a hero's health to N" (Classic #29): neither damage nor heal, like R18. `healthSet`.
pub fn set_hero_health(sink: &mut DamageSink<'_>, player: PlayerId, value: i32, source_id: Option<String>) {
    // #936: a Duos hero's HP or spent pool (`duos_life::hero_set`); the event reports the result.
    crate::duos_life::hero_set(sink.state, player, value);
    let health = sink.state.players[player].hero.health;
    sink.events.push(GameEvent::HealthSet {
        player,
        health,
        source_id,
    });
}
