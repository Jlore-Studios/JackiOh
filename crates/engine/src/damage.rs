//! One damage instance: the ten ordered steps of SPEC §4.4, plus heal and lose health.
//! M2-T3 adds a test per step; combat's Cleave step lives in combat.rs (M2-T4).
//!
//! docs/classic-sets.md B5 adds, in a hit's order: E6 Spell Damage before step 1, once; E6's hero
//! divisors after step 2's Armor, then step 3's lowest cap; E5 and E9's lethal-hit replacements before
//! step 5; E6 Trample stated by an effect, as R346 states Pierce; E5 and E8 in every heal; E7 set health.
//! Stinkyscape's steps (#1849) are each read off a static flag. Duos (#936 S3) writes a hero's health
//! only through `duos_life.rs`, which without a Duos life is the plain arithmetic, so 1v1 is unchanged (B3).
//!
//! A unit target carries its instance as the caller had it, but every read and write goes to the card
//! under that id in the state now; a source is read as handed (a Death hook's: the card as it died, R89).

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

/// `trample` (E6): the effect states that its own damage has Trample, as `ignore_armor` states Pierce
/// (R346) and `lifesteal` Lifesteal (R85), so a Spell's printed Trample (Classic #83 Flame Lance)
/// still tramples on a repeat that has no source left.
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
    /// MD-D4, R1120: the effect states that its own damage has Poisonous, as `lifesteal` does, so a
    /// strike an attack modifier gilded destroys its Unit target (step 7). Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poisonous: Option<bool>,
    /// #1750, R1750000: the hit is the attacker's own strike (on the defender, and its Cleave's), the
    /// only damage a Unit's Trample applies to; a Spell's printed Trample and a stated `trample` do not
    /// need it. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attacking: Option<bool>,
    /// #1841, R1841001: "deals half damage to heroes": a hit on a hero is divided by
    /// `HALF_DAMAGE_TO_HEROES_DIVISOR`, rounded down, before Armor (step 2); a Unit takes it whole.
    /// Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub half_to_heroes: Option<bool>,
    /// R1848001 (Stinkyscape #3 Meteor): the hit tramples, its excess onto its target's adjacent Units
    /// instead of its controller's hero (`trample_onto_adjacent`), and on to that hero where it says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trample_onto: Option<TrampleOnto>,
    /// R2783001: the hit's route, the keyword the engine sent it by — Cleave's neighbour hit, a Trample
    /// excess, the strike First Strike moved ahead — which its `damage` (or `damageAbsorbed`) carries as
    /// `via`. Set only by the engine's combat and Trample verbs and never serialized, so no card can
    /// state it and nothing a state holds carries it. R3540001: the start-of-turn ticks of Burn and Toxic
    /// (`afflictions::tick_at_turn_start`) set it too, each to its own keyword.
    #[serde(skip)]
    pub via: Option<KeywordKind>,
    /// R3554007: the hit is a damage chain's own hit — a split share or a shared echo — so it never
    /// chains again. Never serialized, so no card can state it (D14).
    #[serde(skip)]
    pub chain_hit: bool,
}

/// R3554007: the flags a split share or a shared echo carries: the hit's own, but never a strike's
/// (`attacking`), never Trample's, and marked so it chains no further.
fn chain_flags(flags: Option<&DamageFlags>) -> DamageFlags {
    let mut chained = flags.cloned().unwrap_or_default();
    chained.attacking = None;
    chained.trample = None;
    chained.trample_onto = None;
    chained.chain_hit = true;
    chained
}

/// R1848001: where a hit's Trample excess goes when it is not §4.4 step 9's hero: onto the Units
/// adjacent to its target (Stinkyscape #3 Meteor's base face), or onto them and then the target's
/// controller's hero (its Radiant face, "Tramples onto adjacent Units and the enemy hero").
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum TrampleOnto {
    Adjacent,
    AdjacentAndHero,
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

/// §4.4 step 2 for a hero: the Armor on it, every backrow grant (#84 Going Long) at the `HERO_ARMOR`
/// its face and price select, and R757's modifiers, summed as §6.2's Armor stacks (R124; a cap takes
/// the smallest). Every reader of hero Armor (the lethal projection, the scorer, §10.8's hero block)
/// goes through here, so no projection can disagree with the hit (R44). R5183000: only the Armor on
/// the hero itself wears (`wear_hero_armor`); a grant's and a modifier's stay whole.
pub fn hero_armor_of(state: &GameState, player: PlayerId) -> i32 {
    let mut sum = state.players[player].hero.armor + modifier_armor_of(state, player);
    for slot in crate::zones::slots_of(player, Row::Backrow) {
        let Some(card) = crate::zones::card_at(state, slot) else {
            continue;
        };
        // R1487000: a face-down card's text sleeps until it is revealed or face-up.
        if crate::preview::lasting_text_off(state, card) {
            continue;
        }
        let side = HERO_ARMOR.on(card.radiant);
        // R124, R102: each Going Long text a card carries grants its own Armor, at its card's price.
        for text in crate::scripts::texts_of(state, card) {
            let grants = text.flags.hero_armor.map_or(0, |grant| grant.count());
            if grants <= 0 {
                continue;
            }
            // R386: the card's declared numbers `armor` and `paidArmor` where it declares them, read as
            // they stand (#73 Anti-oneshot Armor's Radiant `armor` 1 since #2657, which `HERO_ARMOR`,
            // Going Long's table, does not hold), `HERO_ARMOR` where it does not.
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

/// R757: the Armor a player's `heroArmor` modifiers add, each until its expiry takes it off.
fn modifier_armor_of(state: &GameState, player: PlayerId) -> i32 {
    state.players[player]
        .mods
        .iter()
        .fold(0, |sum, modifier| match modifier.kind {
            ModifierKind::HeroArmor { amount } => sum + amount.max(0),
            _ => sum,
        })
}

/// R5183000: the hero's Armor (`hero_armor_of`) once `worn` points have worn off the Armor on the hero
/// itself, never more than it holds: a grant's (#84) and a modifier's stay whole.
fn hero_armor_worn(state: &GameState, player: PlayerId, worn: i32) -> i32 {
    hero_armor_of(state, player) - worn.clamp(0, state.players[player].hero.armor.max(0))
}

/// R5183000: whether a hit the Armor on `player`'s hero meets wears it: it holds Armor of its own, and
/// it is not immune to damage (step 3's cap of 0, Meditative #48, IA #168), whose hit touches nothing.
fn armor_wears(state: &GameState, player: PlayerId) -> bool {
    state.players[player].hero.armor > 0 && hero_damage_cap(state, player) != Some(0)
}

/// R5183000, §4.4 step 2: a hit on a hero that its Armor took something off (`absorbed` above 0, a
/// hit it took whole included) wears 1 off the Armor the hero holds itself (`hero.armor`: what it
/// gained and what its seat started with, R2922000), when it holds any; a backrow grant's (#84, R124)
/// and a modifier's never wear, and a hero immune to damage (a cap of 0, step 3) wears nothing; `wears` is
/// `armor_wears` read before step 5 lowers the hero's health, so a floor's cap (R2201000) is the one the
/// hit met, not the 0 it left. Reported by `armorWorn`, the badge's number after, withheld from the
/// trigger loop as `armorGained` is (R3857000).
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

/// The cards acting on a player's side (§3.2), each once (`zones::acting_on`): unit pile tops, the
/// Units its carriers hold (R446), a Unit in the backrow among them (R1081000), and each backrow card
/// but a face-down Trap, whose text is in nobody's use until it fires (R33) or is revealed (R1487000).
pub(crate) fn acting_texts_of(state: &GameState, player: PlayerId) -> Vec<CardInstance> {
    crate::zones::acting_on(state, player, crate::zones::StandingAt::AmongUnits)
        .into_iter()
        // R1487000: a face-down card's text sleeps until it is revealed or face-up.
        .filter(|card| !crate::preview::lasting_text_off(state, card))
        .cloned()
        .collect()
}

/// E6: every hero guard a player's cards set on their hero now (`Script.heroGuard`).
fn hero_guards_of(state: &GameState, player: PlayerId) -> Vec<HeroGuard> {
    acting_texts_of(state, player)
        .iter()
        .flat_map(
            |card| match crate::scripts::script_of(state, card).hero_guard.clone() {
                Some(guard) => guard(HookArgs {
                    state,
                    self_: card,
                    radiant: card.radiant,
                }),
                None => Vec::new(),
            },
        )
        .collect()
}

/// §4.4 step 3: the lowest hero cap on offer: any Anti-oneshot Armor acting on this player's side,
/// animated into a unit zone too (R383), every per-hit cap its cards set (E6, Classic+ #11 Anime
/// Armor's 1), a floor (R2201000), and 0 for a hero immune to damage (Meditative #48, MD-C21).
pub fn hero_damage_cap(state: &GameState, player: PlayerId) -> Option<i32> {
    let mut caps: Vec<i32> = acting_texts_of(state, player)
        .iter()
        .filter(|card| crate::scripts::flags_of(state, card).anti_oneshot == Some(true))
        // R386: the cap is the card's declared number `cap` where it declares one.
        .map(|card| crate::params::declared_or(state, card, "cap", ANTI_ONESHOT_CAP.on(card.radiant)))
        .collect();
    caps.extend(
        hero_guards_of(state, player)
            .iter()
            .filter_map(|guard| guard.cap.map(|cap| cap.max(0))),
    );
    // R2201000: a floored hero takes no more than it has above its floor, so no hit is ever lethal.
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

/// R2179005: the smallest per-hit cap a Unit's own guards set on it (`HeroGuard.guards_self`, C+ #11
/// Anime Armor's "Your hero and this"), read at §4.4 step 3, before step 5 splits off a Trample excess.
pub fn unit_damage_cap(state: &GameState, unit: &CardInstance) -> Option<i32> {
    let script = crate::scripts::script_of(state, unit);
    let guard = script.hero_guard.as_ref()?;
    guard(HookArgs {
        state,
        self_: unit,
        radiant: unit.radiant,
    })
    .iter()
    .filter(|guard| guard.guards_self == Some(true))
    .filter_map(|guard| guard.cap.map(|cap| cap.max(0)))
    .min()
}

/// E6: what a hit on this player's hero is divided by after Armor — the product of every divisor its
/// cards set (Classic #75 Argusland's 2, 4 on its Radiant face), so several multiply. 1 when none does.
pub fn hero_damage_divisor(state: &GameState, player: PlayerId) -> i32 {
    hero_guards_of(state, player)
        .iter()
        .fold(1, |product, guard| match guard.divisor {
            Some(divisor) => product * divisor.max(1),
            None => product,
        })
}

/// §4.4 steps 2 and 3 on a hero, with E6 between them: Armor (unless the hit pierces, R346), then the
/// divisors, rounded up once (R463), then the lowest cap. The pipeline, R44's lethal projection and
/// the Zephyrs scorer all read a hero's hit here, so no projection disagrees with the hit.
pub fn hero_hit_amount(state: &GameState, player: PlayerId, amount: i32, pierce: bool) -> i32 {
    hero_hit_amount_worn(state, player, amount, pierce, 0)
}

/// R5183000: `hero_hit_amount` once a projection's earlier hits have worn `worn` points off the Armor
/// on the hero itself (`hero_armor_worn`), as `land` wears it hit by hit.
fn hero_hit_amount_worn(state: &GameState, player: PlayerId, amount: i32, pierce: bool, worn: i32) -> i32 {
    if amount <= 0 {
        return 0;
    }
    let after_armor = if pierce {
        amount
    } else {
        (amount - hero_armor_worn(state, player, worn)).max(0)
    };
    let divisor = hero_damage_divisor(state, player);
    // Rounded up, on a non-negative amount and a divisor of at least 1.
    let divided = (after_armor + divisor - 1) / divisor;
    match hero_damage_cap(state, player) {
        None => divided,
        Some(cap) => divided.min(cap),
    }
}

/// R5228000: `hero_hit_amount` for the next of several hits one projection lands on `player`'s hero, `worn`
/// counting the points its earlier hits wore off the Armor on the hero itself (R5183000). Adds 1 to `worn`
/// when this hit wears it, as `land` does: it is above 0, does not pierce (R346), and meets Armor of the
/// hero's own not yet worn on a hero not immune to damage (`armor_wears`). A grant's and a modifier's never wear.
pub(crate) fn hero_hit_wearing(
    state: &GameState,
    player: PlayerId,
    amount: i32,
    pierce: bool,
    worn: &mut i32,
) -> i32 {
    let dealt = hero_hit_amount_worn(state, player, amount, pierce, *worn);
    if amount > 0 && !pierce && *worn < state.players[player].hero.armor && armor_wears(state, player) {
        *worn += 1;
    }
    dealt
}

/// R5183000, R5228000: what the hits `hits`, each `(amount, pierces)`, deal `player`'s hero together,
/// taken smallest first (the attacker's best order under the wear) through `hero_hit_wearing`, so the
/// hero's own Armor wears hit by hit as `land` wears it and a grant's and a modifier's stay whole.
pub(crate) fn hero_hits_wearing(state: &GameState, player: PlayerId, hits: &[(i32, bool)]) -> i32 {
    let mut ordered = hits.to_vec();
    ordered.sort_by_key(|&(amount, _)| amount);
    let mut worn = 0;
    ordered
        .iter()
        .map(|&(amount, pierce)| hero_hit_wearing(state, player, amount, pierce, &mut worn))
        .sum()
}

/// E6, §4.4 step 0: a player's Spell Damage, summed as Armor sums (a numbered keyword, §10.4): every
/// "Spell Damage +N" on the units acting on their field, an animated card in a unit zone included, or
/// on a face-up backrow card they control (R1563002, C #23 Devil's Pact); every aura reaching them from
/// either side (R1180000, Meditative+ #9); their live "this turn" modifiers (R1180001, Meditative+ #11).
pub fn spell_damage_of(state: &GameState, player: PlayerId) -> i32 {
    let mut total = 0;
    let units = crate::zones::active_units_of(state, player);
    for card in &units {
        for keyword in crate::layers::unit_view(state, card).keywords {
            if let Keyword::SpellDamage { n } = keyword {
                total += n;
            }
        }
    }
    for card in acting_texts_of(state, player) {
        if units.iter().any(|unit| unit.id == card.id) {
            continue;
        }
        for keyword in crate::layers::card_keywords(state, &card) {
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

/// R1180000: the Spell Damage the auras acting on either side (`acting_texts_of`) give this player:
/// each `spellDamageAura` text gives its controller its amount, and the opponent too when it says
/// `both`. The amount is the card's declared number `spellDamage` (R386), so a Nerf or a Buff moves it.
fn spell_damage_auras_for(state: &GameState, player: PlayerId) -> i32 {
    let mut total = 0;
    for side in crate::wire::PLAYER_IDS {
        for card in acting_texts_of(state, side) {
            for text in crate::scripts::texts_of(state, &card) {
                let Some(aura) = text.flags.spell_damage_aura else {
                    continue;
                };
                if side == player || aura.both == Some(true) {
                    total += crate::params::declared_or(state, &card, "spellDamage", aura.amount).max(0);
                }
            }
        }
    }
    total
}

/// E6: how much a hit from this source is raised — its controller's Spell Damage, when it is a Spell.
fn spell_damage_for(state: &GameState, source: Option<&CardInstance>) -> i32 {
    let Some(source) = source else {
        return 0;
    };
    if !crate::restrictions::is_spell_source(state, Some(source)) {
        return 0;
    }
    let controller = if source.zone.z() == ZoneName::Resolving {
        source.zone.player()
    } else {
        source.controller
    };
    spell_damage_of(state, controller)
}

/// R42: a unit something has already killed that the state check has not collected yet: at 0 or less
/// health, or marked destroyed. A unit is killed once, so nothing landing on it afterwards (a later
/// hit, a Poisonous one, a destroy) changes who killed it.
pub fn already_killed(state: &GameState, unit: &CardInstance) -> bool {
    // R4205000: a steal that had no room for it has destroyed it past anything, Indestructible included.
    if unit.unpreventable_destroy == Some(true) {
        return true;
    }
    let view = crate::layers::unit_view(state, unit);
    // §4.5 step 1's own test: an Indestructible unit dies only once its max health is gone (R69).
    if has_keyword(&view.keywords, KeywordKind::Indestructible) {
        return view.max_health <= 0;
    }
    unit.marked_destroyed == Some(true) || view.health <= 0
}

/// R42, R89: "a death whose lethal damage instance came from this unit", credited when a hit takes a
/// unit nothing has killed yet to 0 or less, never at death, which a layer can cause later (#46); a hit
/// that leaves it standing clears an older credit. Poisonous credits its own hit in step 7 alike.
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

/// R346: whether a hit skips §4.4 step 2, and nothing else: the source's Pierce through the layers
/// (§10.4), a spell's printed (#44 True Strike) or Buff-given (R1748001) included, or the effect's own
/// `ignore_armor`, as R85's `lifesteal` states Lifesteal.
pub fn pierces(state: &GameState, source: Option<&CardInstance>, flags: Option<&DamageFlags>) -> bool {
    if flags.is_some_and(|flags| flags.ignore_armor == Some(true)) {
        return true;
    }
    source.is_some_and(|source| {
        has_keyword(
            &crate::layers::unit_view(state, source).keywords,
            KeywordKind::Pierce,
        )
    })
}

/// Whether the source reads `kind` through the layers (§10.4).
fn source_has(state: &GameState, source: Option<&CardInstance>, kind: KeywordKind) -> bool {
    source.is_some_and(|source| has_keyword(&crate::layers::unit_view(state, source).keywords, kind))
}

/// Deal one damage instance. Returns the amount actually dealt — by a redirected hit, where the
/// instance went on to the other hero (E9). A hit of 0 before step 1 is not a damage instance at
/// all: Divine Shield stays, nothing triggers (R63), and there is nothing for Spell Damage to raise.
pub fn deal_damage(sink: &mut DamageSink<'_>, args: DamageArgs) -> i32 {
    let amount_in = args.amount;
    if amount_in <= 0 {
        return 0;
    }
    // E6: before step 1, a Spell's hit is raised by its controller's Spell Damage.
    let raised = amount_in + spell_damage_for(sink.state, args.source.as_ref());
    land_hit(sink, &args, raised, 0, &[])
}

/// §4.4 from step 1, for a hit already raised by Spell Damage: a Trample excess (step 9) and a
/// redirect (E9) come back in here, not through `deal_damage`, which would raise them twice. `caught`
/// names the guards that have caught it, so each catches a hit once (R1204, R460).
fn land_hit(
    sink: &mut DamageSink<'_>,
    args: &DamageArgs,
    amount_in: i32,
    redirects: u32,
    caught: &[String],
) -> i32 {
    land(sink, args, amount_in, redirects, caught, false).dealt
}

/// What one instance did: what it dealt, and, for a hit that holds its Trample excess (R1848001's
/// hits on a target's neighbours), the excess it did not send on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Landed {
    dealt: i32,
    held: i32,
}

/// `land_hit`, with `hold` set for a hit whose Trample excess goes back to its caller instead of on to
/// a hero (`Landed::held`), as R1848001 carries a Meteor's excess from one neighbour to the next.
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
    // §4: damage stays on a unit on the field and leaving the field takes it off (R78). A card that has
    // left, or lies dormant under a Stack (R13), is no unit to hit: an effect aimed at it fizzles (§8
    // Conventions) rather than leave damage that would follow the card back onto the field.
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

    // R1849000: a Spell's hit on a Unit immune to Spell Damage is no damage instance at all — before
    // Divine Shield, which stays, and with no Trample excess to send on.
    if let Some(live) = &unit
        && crate::restrictions::spell_damage_cannot_reach(sink.state, source, live)
    {
        return Landed::default();
    }

    // R4591004: a hit on a Unit immune to damage is no damage instance at all — before Divine
    // Shield, which stays, and with no Trample excess to send on (as in R1849000).
    if let Some(live) = &unit
        && crate::effects::firewall::units_immune_now(sink.state, live)
    {
        return Landed::default();
    }

    // R1849004, step 0a: on its controller's own turn, a hero's hit goes to the opponent's hero, up to
    // each own-turn redirect's cap this turn; what no cap takes lands here as the rest of the same hit.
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

    // R3554007, §4.4 step 0b: a hit on a split-chained Unit is divided among every member of its
    // chain, rounded down, each share landing as its own chain hit through `land_hit`. The target's
    // share is what this hit dealt. R4599006: a Spell's hit passes a member Immune to Spells by, so it
    // is divided among the others.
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

    // Step 2: Armor, unless the hit pierces it (R346); a hero's is `hero_armor_of` (#84, R124). Fatigue
    // pays it like any hit (R125); only "lose health" bypasses the pipeline (R18). Step 3 on a hero, E6's
    // divisors between: `hero_hit_amount`. R1360: `absorbed` is Armor's part at step 2 alone, none for a
    // piercing hit. R1841001: `struck` is the hit as it meets Armor, halved on a hero, rounded down.
    // R2783001: `pierced` is whether the hit skipped Armor its target had, which its event says.
    let mut struck = amount_in;
    let mut amount = amount_in;
    let mut absorbed = 0;
    let mut pierced = false;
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
            let armor = armor_of(&crate::layers::unit_view(sink.state, live).keywords);
            if !pierces(sink.state, source, flags) {
                amount = (amount - armor).max(0);
                absorbed = (amount_in - amount).max(0);
            } else {
                pierced = armor > 0;
            }
            // Step 3 on a Unit: the caps its own guards set on it (R2179005).
            if let Some(cap) = unit_damage_cap(sink.state, live) {
                amount = amount.min(cap);
            }
        }
        (DamageTarget::Unit { .. }, None) => {}
    }
    // R5183000: whether the Armor this hit meets wears, read before step 5 lowers the hero's health, so a
    // hit that takes a floored hero (R2201000) to its floor wears it, as `project_hit` reads it.
    let wears = match target {
        DamageTarget::Hero { player } => armor_wears(sink.state, *player),
        DamageTarget::Unit { .. } => false,
    };

    // Whether the target is an Indestructible Unit, read once past step 3's caps: 3a gives it no Burn or
    // Toxic, 3b spends no pool on it, and step 4 stops the hit at it. Only a hit with something left asks.
    let indestructible = amount > 0
        && unit.as_ref().is_some_and(|live| {
            has_keyword(
                &crate::layers::unit_view(sink.state, live).keywords,
                KeywordKind::Indestructible,
            )
        });

    // R3540003, §4.4 step 3a: a hit from a source that states "Damage dealt Burns" (or "is Toxic"), past
    // Armor and the caps, is its target's Burn (or Toxic) instead of damage: nothing of steps 4 to 9
    // happens. A Unit that takes no damage (Indestructible, step 4) gains none, and a hit of 0 converts
    // nothing.
    if amount > 0
        && let Some(kind) = source.and_then(|source| crate::afflictions::converts_to(sink.state, source))
    {
        if !indestructible {
            crate::afflictions::afflict(sink, target, kind, amount);
        }
        // R5183000: Armor met the hit at step 2, so it wears.
        wear_hero_armor(sink, target, absorbed, wears);
        return Landed::default();
    }

    // R3550004, §4.4 step 3b: the first damage allies would take per turn is nullified — after Armor
    // ("accounts for armor"), on the controller's Units and hero alike, never spent on an
    // Indestructible Unit. R4022000: worked out here, written only once the hit lands (`spend_pool`,
    // which reports each pool's share, R5045000), so a hit step 4a cancels or moves spends nothing
    // here. `project_hit` reads steps 1 to 4 in this order for My Pawn and the forecast (R4032000): a
    // change here changes it too.
    let side = match target {
        DamageTarget::Hero { player } => Some(*player),
        DamageTarget::Unit { .. } => unit.as_ref().map(|live| live.controller),
    };
    let soaked: Vec<PoolSoak> = match side {
        Some(side) if amount > 0 && !indestructible => pool_soak(sink.state, side, amount),
        _ => Vec::new(),
    };
    amount -= soaked.iter().map(|soak| soak.take).sum::<i32>();

    // The zero rule (R63): a hit reduced to 0 by steps 2 and 3 stops here, before step 4 as §4.4 orders
    // it. R1361: one the target's Armor took whole (an Indestructible's too) is reported by
    // `damageAbsorbed`, which nothing answers (`triggers::dispatch_event`); a cap's stop is not Armor's.
    if amount <= 0 {
        // R4022000: a pool that took the hit whole has been hit.
        spend_pool(sink, args, &soaked);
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
        // R5183000: a hit Armor took part of, or the whole of, wears it.
        wear_hero_armor(sink, target, absorbed, wears);
        return Landed::default();
    }

    // Step 4: Indestructible units take nothing, and emit no damage event.
    if indestructible {
        return Landed::default();
    }

    // E5, E9, §4.4 step 4a: a hit that alone would bring its target to 0 or less meets the lethal-hit
    // replacements (`lethal_replaced`), which may send it on or cancel it.
    match lethal_replaced(sink, args, unit.as_ref(), amount, redirects, caught) {
        // R1704001: a canceled hit deals nothing, and emits no damage event.
        Some(LethalHitTo::Canceled) => return Landed::default(),
        Some(LethalHitTo::Target(to)) => {
            let to = *to;
            // R1204: a guard never catches the same hit twice; a hero-to-hero redirect changes
            // controllers, so only a Unit destination names its catcher.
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

    // R4022000: the hit goes on past step 4a, so its pool is spent. A cancel or a move returned above
    // and spent nothing here: a moved hit soaks at its new target's own step 3b.
    spend_pool(sink, args, &soaked);

    // Step 5: apply, capping what a Trample source deals to a unit at its health (R63).
    let mut dealt = amount;
    let mut trample_excess = 0;
    if let Some(live) = &unit {
        let view = crate::layers::unit_view(sink.state, live);
        // E6: a Spell's printed Trample is read off it while it resolves, or stated. R1750000: a Unit's
        // own Trample is for its attack's hits only, never a strike back or its text's damage.
        // R1848001: a hit whose excess goes onto its target's neighbours tramples, stated.
        let trample = flags.is_some_and(|flags| flags.trample == Some(true) || flags.trample_onto.is_some())
            || (source_has(sink.state, source, KeywordKind::Trample)
                && (flags.is_some_and(|flags| flags.attacking == Some(true))
                    || crate::restrictions::is_spell_source(sink.state, source)));
        if trample && amount > view.health {
            dealt = view.health.max(0);
            trample_excess = amount - dealt;
        }
    }

    // R63's zero rule for the Trample cap: a unit already at 0 or less health is dealt nothing, which is
    // no damage instance (no event, no `lastDamagedBy`, no steps 6 to 8); step 9 sends the whole amount.
    if dealt <= 0 {
        let held = send_excess(sink, args, &unit, trample_excess, caught, hold);
        return Landed { dealt: 0, held };
    }

    // R42: whether something had killed the unit before this hit, which then kills nothing.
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
    });
    // R5183000: the hit went on past step 4a, so the Armor it met wears; a hit 4a canceled or moved
    // returned above and wore nothing here, as it spent no pool (R4022000).
    wear_hero_armor(sink, target, absorbed, wears);

    // Step 6 (on-damage triggers) is dispatched by the trigger loop from the `damage` event (§10.3).

    // Step 7: Poisonous destroys a damaged unit.
    if let (Some(live), Some(source_card)) = (&unit, source)
        && dealt >= 1
        && (source_has(sink.state, Some(source_card), KeywordKind::Poisonous)
            || flags.is_some_and(|flags| flags.poisonous == Some(true)))
        && let Some(card) = find_instance_mut(sink.state, &live.id)
    {
        card.marked_destroyed = Some(true);
        // R42: the Poisonous hit destroys it, whatever health it left, unless something killed it first.
        if !killed_before {
            let killer = crate::kill_credit::credited_killer_id(source_card, card);
            card.last_damaged_by = Some(killer);
            // R2783001: its `destroyed` says Poisonous, the first route recorded for its death kept.
            note_death_via(sink, &live.id, KeywordKind::Poisonous);
        }
    }

    // R5236010: Fragile is Poisonous on the target's side: a hit that lowered the Unit's Health (1 or
    // more dealt, so never one Divine Shield, an immunity or Armor took whole), with or without a
    // source (a Burn or Toxic tick too), destroys it at the state check. Indestructible still holds it,
    // as it holds a Poisonous hit (`already_killed`).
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

    // MD-D31, R1124: exile on damage rides beside Poisonous: the damaged Unit is marked and the next
    // state check exiles it ahead of deaths (§4.5 step 1). A hit the pipeline stopped never gets here.
    if let (Some(live), Some(source_card)) = (&unit, source)
        && dealt >= 1
        && crate::scripts::flags_of(sink.state, source_card).exiles_on_damage == Some(true)
        && let Some(card) = find_instance_mut(sink.state, &live.id)
    {
        card.marked_exiled = Some(true);
    }

    // R3550002, §4.4 step 7: "Freeze any Unit damaged by this" — a Unit dealt 1 or more by this
    // card's hit is Frozen. A hero is never Frozen, and a Unit gone by now is gone (R174).
    if let (Some(live), Some(source_card)) = (&unit, source)
        && dealt >= 1
        && crate::scripts::flags_of(sink.state, source_card).freezes_damaged == Some(true)
        && find_instance(sink.state, &live.id)
            .is_some_and(|card| crate::zones::acts_on_field(sink.state, card))
    {
        crate::freeze::freeze_unit(sink, &live.id);
    }

    // R3540002: "Damage also Burns N / applies Toxic N" adds N to a target the hit left standing, after
    // Poisonous and the exile have had their say; R4783001: "Damage dealt also Burns" adds what it dealt.
    if let Some(source_card) = source {
        crate::afflictions::ride_damage(sink, source_card, target, dealt);
    }

    // Step 8: Lifesteal heals the source's controller's hero by the amount dealt; R85: an effect may
    // state it without granting the source the keyword. With no source it heals nobody.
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

    // R3554007, §4.4 step 8b: what a shared-chained Unit was dealt is dealt again to each other
    // member of its chain, as its own chain hit, so no echo echoes again. R4599006: a Spell's echo
    // passes a member Immune to Spells by.
    if dealt > 0
        && flags.is_none_or(|flags| !flags.chain_hit)
        && let Some(live) = &unit
        && let Some(chain) = live.shared_chain
    {
        let chained = chain_flags(flags);
        for member in crate::geometry::chain_members(sink.state, chain, crate::geometry::ChainKind::Shared) {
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

    // Step 9: Trample sends the excess on (`send_excess`).
    let held = send_excess(sink, args, &unit, trample_excess, caught, hold);
    Landed { dealt, held }
}

/// §4.4 step 4a (E5, E9): whether a hit of `amount`, past steps 0 to 4, alone would bring its target to
/// 0 or less (R44), and if so what the lethal-hit replacements did with it (`lethal_hit_window`). A
/// hero's is judged against its own HP and, in a Duos duel, its team's pool together (#936 B17).
/// ME-LETHALGUARD (R1204): it opens for a Unit nothing has killed yet (R42) too, so a Divine Shield
/// or an Indestructible, which stop the hit before here, never opens it. `None` lets the hit go on.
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

/// §4.4 step 9: a Trample excess goes on as a new instance of the same hit (not raised again, keeping
/// its catchers, R1204) to the target's controller's hero, or onto its neighbours (R1848001), or back
/// to a caller that holds it. Returns what is held, else 0.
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
        trample_onto_adjacent(sink, args, struck, excess, onto, caught);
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

/// R2783001: the keyword behind a Unit's coming death (`Frontier::death_via`), the first one recorded
/// kept, which the state check's `destroyed` takes in this action.
pub(crate) fn note_death_via(sink: &mut DamageSink<'_>, id: &str, via: KeywordKind) {
    sink.frontier
        .get_mut()
        .death_via
        .entry(id.to_string())
        .or_insert(via);
}

/// R1848001 (Stinkyscape #3 Meteor): a Trample excess carried onto its target's §3.1 neighbours, as
/// Cleave's (`zones::adjacent`, R1081000), passing a Unit a Spell may not affect (R81), then with
/// `AdjacentAndHero` the hero. One neighbour first, by match rng when there are two (Rolling Fireball),
/// each a new instance counting up to its health; one that takes the hit whole stops the rest.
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

/// R1848001: the Units acting beside `struck` now (a Dormant card acts not, R1839000, R4453000), lane
/// order (its lower lane first), that a hit from `source` may reach.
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

/// R3550004: where a card with a damage pool notes what it has soaked, `{ turns, used }`, where
/// `turns` is its controller's `turns_started` — the pool refills at the start of its controller's
/// turn, and a note from an earlier turn is spent nothing.
const DAMAGE_POOL_KEY: &str = "@damagePool";

/// R3550004: how much `card`'s damage pool has soaked on its controller's current turn; a note from
/// another turn is 0. What the pool's rest is counted from, here and in its preview
/// (`query::damage_pool_left`).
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

/// R3550004: one pool card's share of a hit, worked out at §4.4 step 3b (`pool_soak`) and written to
/// the card (`spend_pool`) only once the hit lands (R4022000).
struct PoolSoak {
    card_id: String,
    take: i32,
    /// The card's note once it has soaked `take` (`DAMAGE_POOL_KEY`).
    note: serde_json::Value,
}

/// R3550004 (Stinkyscape+ #42 Force Projector), §4.4 step 3b: each card acting for `player` with a
/// pool, in R68's order, soaks what its declared `pool` (R386) has left of a hit of `amount`. Reads
/// only: R4022000's `spend_pool` writes the soaks once the hit lands.
fn pool_soak(state: &GameState, player: PlayerId, amount: i32) -> Vec<PoolSoak> {
    let mut rest = amount;
    let mut soaked = Vec::new();
    for card in acting_texts_of(state, player) {
        if rest <= 0 {
            break;
        }
        let Some(pool) = crate::scripts::flags_of(state, &card).damage_pool else {
            continue;
        };
        // R386: the card's declared number `pool` where it declares one.
        let cap = crate::params::declared_or(state, &card, "pool", pool).max(0);
        let used = damage_pool_used(state, &card);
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

/// R4022000: the hit `soaked` was worked out for has landed, so each pool card notes what it took.
/// R5045000: and reports it, `damageNullified`, withheld from the frontier as `damageAbsorbed` is
/// (R1361), so it takes no number in R68's order and moves no hash.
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

/// R4032000: what a projection's hits have soaked so far of each side's damage pools (§4.4 step 3b),
/// so the hits of one attack, and the attackers of one forecast, spend each pool once between them.
/// R5183000: and how many of its hits each hero's Armor has met, each wearing 1 off the Armor on the
/// hero itself, as `land` wears it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectedPools {
    soaked: PerPlayer<i32>,
    worn: PerPlayer<i32>,
}

/// R4032000: §4.4 steps 1 to 4 of one hit as `land` reads them after step 0: Divine Shield, Armor
/// unless it pierces (R346), divisors and caps, a conversion, which deals nothing (step 3a, R3540003),
/// then what the target side's pools have left past `pools` (step 3b, R3550004), never an
/// Indestructible Unit's. It writes no state; what the pools soak goes into `pools`, and so does each
/// hero hit's wear of its Armor (R5183000). Steps 0a, 0b and 4a's replacements are not projected.
pub fn project_hit(
    state: &GameState,
    source: Option<&CardInstance>,
    target: &DamageTarget,
    amount: i32,
    pools: &mut ProjectedPools,
) -> i32 {
    if amount <= 0 {
        return 0;
    }
    let pierce = pierces(state, source, None);
    let (side, after) = match target {
        // R5183000: a hit the Armor meets wears it for the projection's next hit, as `land` wears it.
        DamageTarget::Hero { player } => (
            *player,
            hero_hit_wearing(state, *player, amount, pierce, &mut pools.worn[*player]),
        ),
        DamageTarget::Unit { instance } => {
            // R4591004: a hit on a Unit immune to damage lands nothing, as `land` reads it; R5237010: nor
            // one from a source carrying a tag the Unit is immune to, step 0's (`spell_damage_cannot_reach`).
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
            let after_armor = if pierce {
                amount
            } else {
                (amount - armor_of(&view.keywords)).max(0)
            };
            let capped = unit_damage_cap(state, instance).map_or(after_armor, |cap| after_armor.min(cap));
            (instance.controller, capped)
        }
    };
    if after <= 0 || source.is_some_and(|source| crate::afflictions::converts_to(state, source).is_some()) {
        return 0;
    }
    // Step 3b: `damage_pool` soaks in R68's order, so what the side's pools take is their sum's part.
    let left: i32 = acting_texts_of(state, side)
        .iter()
        .filter_map(|card| crate::query::damage_pool_left(state, card))
        .sum();
    let take = after.min(left - pools.soaked[side]).max(0);
    pools.soaked[side] += take;
    after - take
}

/// R1849004: where a card with an own-turn redirect notes how much it has moved this turn,
/// `{ turn, moved }`, as an Activate ability notes its uses (`subsystems::activate`).
const OWN_TURN_REDIRECT_KEY: &str = "ownTurnRedirect";

/// R1849004: how much `card`'s own-turn redirect has taken off its controller's hero this turn, read
/// off its note (`OWN_TURN_REDIRECT_KEY`); a note from another turn is 0. What the cap's rest is
/// counted from, here and in its preview (`query::own_turn_redirect_left`, R2476000).
pub(crate) fn own_turn_redirect_moved(state: &GameState, card: &CardInstance) -> i32 {
    card.memory
        .get(OWN_TURN_REDIRECT_KEY)
        .filter(|record| {
            record.get("turn").and_then(serde_json::Value::as_i64) == Some(i64::from(state.turn))
        })
        .and_then(|record| record.get("moved").and_then(serde_json::Value::as_i64))
        .map_or(0, |moved| moved as i32)
}

/// What an own-turn redirect did to one hit: how much it took off the hero, and what that dealt to
/// the opponent's hero.
struct Moved {
    taken: i32,
    dealt: i32,
}

/// R1849004 (Stinkyscape #5 Masochism Unmasked), §4.4 step 0a: on `player`'s own turn, each card that
/// redirects, in R68's order, takes what its cap has left this turn off their hero's hit (the Radiant
/// doubling deals up to twice it) and deals it to the opponent's hero. `None` when nothing moved.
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
    for card in acting_texts_of(sink.state, player) {
        if rest <= 0 {
            break;
        }
        let Some(redirect) = crate::scripts::flags_of(sink.state, &card).own_turn_redirect else {
            continue;
        };
        // R386: the card's declared numbers `cap` and `multiplier` where it declares them.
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

/// R1849003 (Stinkyscape #104 Reflective Plating), §4.4 step 8a: what a reflecting `unit` was just
/// dealt is dealt again from it, to the enemy hero, and on the Radiant face to the attacker on the field
/// whose own strike it was. A reflected hit is no strike, so two Radiant Platings end after one each.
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

/// §6.3 Heal: units are capped at max health, heroes are not. E5, E8: the stated amount first meets
/// the "would be healed" replacements, on an undamaged unit too (R462), and one replaced heals nothing.
/// R1180003: only a heal no replacement took is then multiplied by its controller's healing
/// multiplier (`query::heal_multiplier_of`, Meditative+ #7's Radiant face), the cap still holding.
pub fn heal_unit(sink: &mut DamageSink<'_>, instance: &CardInstance, amount: i32) -> i32 {
    heal_unit_by(sink, instance, amount, true)
}

/// R1180003: "heal up to N" on a unit — what it heals is what it would restore to reach N, a floor
/// no healing multiplier pushes it past (§6.3).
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
        stated.saturating_mul(crate::query::heal_multiplier_of(sink.state, live.controller))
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

/// A hero's heal. R1180003: `multiplied` is whether the player's healing multiplier reaches it: every
/// heal of an amount, Lifesteal's included, but not "heal up to N", a floor (§6.3). `via` is the keyword
/// its `healed` names (R2783001).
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
    // R1180003: the heal no replacement took, multiplied by the player's healing multiplier.
    let healed = if multiplied {
        healed.saturating_mul(crate::query::heal_multiplier_of(sink.state, player))
    } else {
        healed
    };
    // #936 B14: a spent Duos hero heals its team's pool, never past its cap; any other heals as ever.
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

/// E7: "Set a hero's health to N" (Classic #29) — no pipeline, not damage and not a heal, like R18's
/// lose health: no Armor, no cap, no replacement, nothing that answers a hit or a heal. `healthSet`.
pub fn set_hero_health(sink: &mut DamageSink<'_>, player: PlayerId, value: i32, source_id: Option<String>) {
    // #936: a Duos hero's own HP, or its team's pool once spent (`duos_life::hero_set`); the event
    // reports the health the hero then reads, which outside Duos is `value`.
    crate::duos_life::hero_set(sink.state, player, value);
    let health = sink.state.players[player].hero.health;
    sink.events.push(GameEvent::HealthSet {
        player,
        health,
        source_id,
    });
}
