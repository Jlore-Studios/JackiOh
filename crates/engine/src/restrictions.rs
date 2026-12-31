//! What a card may not be done to (docs/classic-sets.md B5 E35): one call for a client's greyed pick and the
//! reducer's refusal (§10.2).
//!
//! - Immune to Spells: targeting is `play_choices`'s; "doesn't affect it" is `unaffected_by`, asked of every
//!   named card, by each board walk (R4453000) and by `crush` (R5117000).
//! - Evasive (R4353002, R450): `evasive_bars` bars a Spell's and a Field Spell's aim. Immutable bars none
//!   (R4353001): its text half (R23) is read at each verb (`layers::is_immutable`, Indestructible too,
//!   R4353000).
//! - Attack restrictions (Classic+ #51, #19.1, a carried Unit's R446, Flying's #783, the Gauntlet's
//!   R1849005): `attack_restriction`, for a declared attack (§4.2 step 2), the Taunt wall (step 3) and a
//!   forced one, which skips steps 1 to 3 (R53) but not these.
//!
//! Also Stinkyscape's (#1849) Immune to Spell Damage (R1849000) and no Defense Position (R1849006). A printed
//! restriction is a static flag a Vanilla takes; a carried Unit's is read where it stands, not registered
//! (SURFACE §6.6).

use crate::config::GAUNTLET_LANES;
use crate::damage::{DamageTarget, StrikeAim};
use crate::faces::card_type_of_face;
use crate::layers::{AuraTable, unit_has};
use crate::script::{EffectContext, StaticFlags};
use crate::state::{CardInstance, EngineError, GameState, Position};
use crate::wire::{CardType, KeywordKind, PLAYER_IDS, Row, Zone, has_keyword};
use crate::zones::{card_at, slot_of};

/// E35: Immune to Spells now (a layered keyword).
pub fn immune_to_spells(state: &GameState, card: &CardInstance) -> bool {
    unit_has(state, card, KeywordKind::ImmuneToSpells)
}

/// E35: `source` is a Spell (not a Field Spell or Trap).
pub fn is_spell_source(state: &GameState, source: Option<&CardInstance>) -> bool {
    match source {
        Some(source) => crate::faces::card_type_of(state, source) == CardType::Spell,
        None => false,
    }
}

/// E35: a Spell neither targets nor affects an immune `card`; R5237010: nor a source of its immune tag.
pub fn spell_cannot_reach(state: &GameState, source: Option<&CardInstance>, card: &CardInstance) -> bool {
    (is_spell_source(state, source) && immune_to_spells(state, card)) || tag_cannot_reach(state, source, card)
}

/// R5237010 (FvH #100.1, #100.2): `card`, on the field, is immune to a tag `source` carries
/// (`StaticFlags.immune_to_tag`, granted included): no pick, effect or hit, but no attack bar. Its own
/// effects, and no source (a Burn tick), still reach it.
pub fn tag_cannot_reach(state: &GameState, source: Option<&CardInstance>, card: &CardInstance) -> bool {
    let Some(source) = source else {
        return false;
    };
    if source.id == card.id || !matches!(card.zone, Zone::Field { .. }) {
        return false;
    }
    let Some(tag) = crate::scripts::flags_of(state, card).immune_to_tag else {
        return false;
    };
    crate::query::has_tag(state, source, tag)
}

/// R5237010 for an effect list: its card as it stands, else (gone, R127) its definition's tags.
fn tag_keeps_effect_off(ctx: &EffectContext<'_>, card: &CardInstance) -> bool {
    // Own flag first: cheap, and every walk asks this of each card.
    if !matches!(card.zone, Zone::Field { .. })
        || crate::scripts::flags_of(ctx.sink.state, card)
            .immune_to_tag
            .is_none()
    {
        return false;
    }
    if let Some(source) = ctx.live_self() {
        return tag_cannot_reach(ctx.sink.state, Some(source), card);
    }
    let Some(def_id) = ctx.def_id.as_deref().filter(|def_id| !def_id.is_empty()) else {
        return false;
    };
    let Some(tag) = crate::scripts::flags_of(ctx.sink.state, card).immune_to_tag else {
        return false;
    };
    crate::catalog::find_def(Some(&*ctx.sink.state), def_id).is_some_and(|def| def.tags.contains(&tag))
}

/// E35: the effect list in `ctx` is a Spell's, by its card's type, else (R98, R127: gone) by `ctx.def_id` on
/// its recorded face.
pub fn effect_is_from_spell(ctx: &EffectContext<'_>) -> bool {
    if let Some(card) = ctx.live_self() {
        return is_spell_source(ctx.sink.state, Some(card));
    }
    match ctx.def_id.as_deref() {
        None | Some("") => false,
        Some(def_id) => card_type_of_face(ctx.sink.state, def_id, ctx.radiant) == CardType::Spell,
    }
}

/// E35: "doesn't affect it", for every named card and field walk (R4453000): a Spell's effects pass an immune
/// field unit by. R1839000: every effect passes a Dormant card by; only `effects::awaken` names it.
pub fn unaffected_by(ctx: &EffectContext<'_>, card: &CardInstance) -> bool {
    if crate::slumber::is_slumbering(card) {
        return true;
    }
    // R5237010: as does one of a tag it is immune to.
    if tag_keeps_effect_off(ctx, card) {
        return true;
    }
    matches!(card.zone, Zone::Field { .. })
        && effect_is_from_spell(ctx)
        && immune_to_spells(ctx.sink.state, card)
}

/// R5113000: Immutable (`layers::is_immutable`, Indestructible included, R4353000) keeps an effect's change
/// to `card`'s stats or keywords off; its own text still changes it (R23).
pub fn immutable_keeps_off(ctx: &EffectContext<'_>, card: &CardInstance) -> bool {
    ctx.self_.as_ref().is_none_or(|me| me.id != card.id) && crate::layers::is_immutable(ctx.sink.state, card)
}

/// R4353002 (R781001's reading): the type Evasive reads off a source: a Unit in a unit zone (Animated
/// included), else its running face's printed type (a revealed face-down Spell, ME-ALTPLAY, R1044, is a
/// Spell).
pub fn targeting_type_of(state: &GameState, source: &CardInstance) -> CardType {
    if let Zone::Field { row: Row::Units, .. } = source.zone {
        return CardType::Unit;
    }
    card_type_of_face(state, &source.def_id, source.radiant)
}

/// R781001, R4353000: Immutable or Indestructible, on the field face-up (a face-down card's text is dormant;
/// reading it would reveal it).
pub fn immutable_in_play(state: &GameState, card: &CardInstance) -> bool {
    matches!(card.zone, Zone::Field { .. })
        && !crate::preview::is_face_down(state, card)
        && crate::layers::is_immutable(state, card)
}

/// R4353002: Evasive on the field face-up.
pub fn evasive_in_play(state: &GameState, card: &CardInstance) -> bool {
    matches!(card.zone, Zone::Field { .. })
        && !crate::preview::is_face_down(state, card)
        && unit_has(state, card, KeywordKind::Evasive)
}

/// R4353002: Spells and Field Spells (`targeting_type_of`) can't target an Evasive card, even its
/// controller's, as Hearthstone's Elusive. Immutable bars none (R4353001).
pub fn evasive_bars(state: &GameState, source: Option<&CardInstance>, card: &CardInstance) -> bool {
    let Some(source) = source else {
        return false;
    };
    matches!(
        targeting_type_of(state, source),
        CardType::Spell | CardType::FieldSpell
    ) && evasive_in_play(state, card)
}

/// MD-B1, R940: the tribal-hate immunity, only while acting on the field.
pub fn immune_to_tribal_hate(state: &GameState, card: &CardInstance) -> bool {
    matches!(card.zone, Zone::Field { .. })
        && crate::scripts::flags_of(state, card).immune_to_tribal_hate == Some(true)
}

/// MD-B1, R940: a harmful filter naming a tribal tag (`TRIBAL_TAGS`) neither picks nor reaches an immune
/// `card`; helpful ones (the caller passes the aim) do. R5237009: nor one naming a tag its harm passes by
/// (`StaticFlags.harm_ignores_tags`, FvH #88), in any zone.
pub fn tribal_hate_cannot_reach(
    state: &GameState,
    card: &CardInstance,
    tags: Option<&[crate::wire::Tag]>,
    not_tags: Option<&[crate::wire::Tag]>,
) -> bool {
    if harm_ignores_tag_in(state, card, tags) {
        return true;
    }
    if !immune_to_tribal_hate(state, card) {
        return false;
    }
    let names_tribal = |list: Option<&[crate::wire::Tag]>| {
        list.is_some_and(|list| list.iter().any(|tag| crate::config::TRIBAL_TAGS.contains(tag)))
    };
    names_tribal(tags) || names_tribal(not_tags)
}

/// R5237009: a harmful filter's `tags` name one the card's harm passes by.
fn harm_ignores_tag_in(state: &GameState, card: &CardInstance, tags: Option<&[crate::wire::Tag]>) -> bool {
    let Some(named) = tags.filter(|named| !named.is_empty()) else {
        return false;
    };
    crate::scripts::flags_of(state, card)
        .harm_ignores_tags
        .as_ref()
        .is_some_and(|ignored| named.iter().any(|tag| ignored.contains(tag)))
}

/// A card acting on either side (§3.2; asleep face-down, R1487000, or Dormant, R1839000) has the flag.
fn any_acting_flag(
    state: &GameState,
    feature: crate::texts::Feature,
    has: impl Fn(&StaticFlags) -> bool,
) -> bool {
    PLAYER_IDS.into_iter().any(|side| {
        crate::damage::acting_texts_with(state, side, feature)
            .into_iter()
            .any(|card| has(&crate::scripts::flags_of(state, card)))
    })
}

/// R1849000: "Immune to Spell Damage": a Spell's hit on this field Unit is no damage instance (§4.4 step 0);
/// the Spell still targets it.
pub fn spell_damage_cannot_reach(
    state: &GameState,
    source: Option<&CardInstance>,
    unit: &CardInstance,
) -> bool {
    (matches!(unit.zone, Zone::Field { .. })
        && is_spell_source(state, source)
        && crate::scripts::flags_of(state, unit).immune_to_spell_damage == Some(true))
        // R5237010: nor a hit from a card of a tag it is immune to.
        || tag_cannot_reach(state, source, unit)
}

/// R1849005: a Gauntlet acts on the field (Stinkyscape #157).
pub fn gauntlet_acts(state: &GameState) -> bool {
    any_acting_flag(state, crate::texts::Feature::gauntlet, |flags| {
        flags.gauntlet == Some(true)
    })
}

/// R1849005: in a unit zone of `GAUNTLET_LANES`, either side.
pub fn in_gauntlet(state: &GameState, unit: &CardInstance) -> bool {
    // R3546001: a GIGA is in the Gauntlet in either of its lanes.
    slot_of(state, unit).is_some_and(|at| at.row == Row::Units)
        && crate::giga::lanes_of(unit)
            .iter()
            .any(|lane| GAUNTLET_LANES.contains(lane))
}

/// R1849006: an aura bars Defense Position for both sides (Stinkyscape #23).
pub fn defense_barred(state: &GameState) -> bool {
    any_acting_flag(state, crate::texts::Feature::units_never_defense, |flags| {
        flags.units_never_defense == Some(true)
    })
}

// The attack restrictions

/// R1839000: the reason (`legal_actions`, reducer, view) a Dormant card may neither attack, be attacked,
/// switch nor be picked.
pub const SLUMBER_REFUSAL: &str = "that card is Dormant";

/// R4665000: the reason a card lying on a unit zone may neither attack, be attacked nor switch.
pub const NOT_A_UNIT_REFUSAL: &str = "that card is no Unit";

/// R10343021: the reason the back card of a Two-Man pair may not be attacked.
pub const REAR_REFUSAL: &str = "only the front card of a pair can be attacked";

/// R3554003: the one reason a Unit may not attack across the slash.
pub const SLASH_REFUSAL: &str = "that unit is across the slash";

/// E35: no attack, declared or forced.
pub fn cannot_attack(state: &GameState, unit: &CardInstance) -> bool {
    crate::scripts::flags_of(state, unit).cant_attack_or_be_attacked == Some(true)
        || crate::effects::firewall::is_contained(state, unit)
}

/// E35: no attack on it, declared or forced; effects still hit it.
pub fn cannot_be_attacked(state: &GameState, unit: &CardInstance) -> bool {
    let flags = crate::scripts::flags_of(state, unit);
    flags.cant_be_attacked == Some(true)
        || flags.cant_attack_or_be_attacked == Some(true)
        || crate::effects::firewall::is_contained(state, unit)
}

/// R3543002: Can't be attacked, or Evasive ("Can't be attacked" as a keyword): no attack, declared or forced,
/// may name `unit`, whoever attacks. The attacker-independent bar both Taunt walls read (R3551003).
pub fn no_attack_may_name(auras: &AuraTable<'_>, unit: &CardInstance) -> bool {
    cannot_be_attacked(auras.state(), unit) || auras.unit_has(unit, KeywordKind::Evasive)
}

/// E35: only a unit in this unit's lane may attack it.
pub fn attackable_only_from_lane(state: &GameState, unit: &CardInstance) -> bool {
    crate::scripts::flags_of(state, unit).attacked_only_from_lane == Some(true)
}

/// E35 (SURFACE §4.4.9): why restrictions bar `attacker` from `target`, forced too (R53), or `Ok`. A hero
/// carries none.
pub fn attack_restriction(
    state: &GameState,
    attacker: &CardInstance,
    target: &DamageTarget,
) -> Result<(), EngineError> {
    attack_restriction_in(&AuraTable::lazy(state), attacker, target)
}

/// `attack_restriction` through a sweep's `AuraTable`.
pub fn attack_restriction_in(
    auras: &AuraTable<'_>,
    attacker: &CardInstance,
    target: &DamageTarget,
) -> Result<(), EngineError> {
    aim_restriction_in(auras, attacker, StrikeAim::from(target))
}

/// `attack_restriction_in` of a target read where it stands.
pub fn aim_restriction_in(
    auras: &AuraTable<'_>,
    attacker: &CardInstance,
    target: StrikeAim<'_>,
) -> Result<(), EngineError> {
    let refused = restriction_within(auras, attacker, target, Reach::Kept);
    if refused.is_err() && nothing_in_reach(auras, attacker, target) {
        return restriction_within(auras, attacker, target, Reach::Waived);
    }
    refused
}

/// Whether Flying, Evasive and "Can't be attacked" bar an attacker.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reach {
    Kept,
    Waived,
}

/// R9249022: in a skirmish those three give way while they leave `attacker` no enemy Unit to attack.
fn nothing_in_reach(auras: &AuraTable<'_>, attacker: &CardInstance, target: StrikeAim<'_>) -> bool {
    let state = auras.state();
    let enemy = crate::wire::opponent_of(attacker.controller);
    crate::skirmish::is_skirmish(state)
        && matches!(target, StrikeAim::Unit(instance) if instance.controller == enemy)
        && !crate::skirmish::fighters_of(state, enemy)
            .into_iter()
            .any(|unit| restriction_within(auras, attacker, StrikeAim::Unit(unit), Reach::Kept).is_ok())
}

fn restriction_within(
    auras: &AuraTable<'_>,
    attacker: &CardInstance,
    target: StrikeAim<'_>,
    reach: Reach,
) -> Result<(), EngineError> {
    let state = auras.state();
    // R1839000: a Dormant card neither attacks nor is attacked.
    if crate::slumber::is_slumbering(attacker) {
        return Err(EngineError::new(SLUMBER_REFUSAL));
    }
    // R4665000: nor does a card lying on a unit zone, which is no Unit, by a forced attack (R53) either.
    if crate::zones::lies_on_unit_zone(state, attacker)
        || matches!(target, StrikeAim::Unit(instance) if crate::zones::lies_on_unit_zone(state, instance))
    {
        return Err(EngineError::new(NOT_A_UNIT_REFUSAL));
    }
    if cannot_attack(state, attacker) {
        return Err(EngineError::new("that unit cannot attack"));
    }
    // R1849005: inside the Gauntlet a Unit attacks only a Unit inside, and none from outside one inside.
    // Board walk only when they differ.
    let inside = in_gauntlet(state, attacker);
    let target_inside = matches!(target, StrikeAim::Unit(instance) if in_gauntlet(state, instance));
    if inside != target_inside && gauntlet_acts(state) {
        return Err(EngineError::new("the Gauntlet's Units fight only each other"));
    }
    // R3554003: a Unit attacks only Units on its half of a slashed board (a Taunt across walls nothing here);
    // shared heroes from either.
    if let StrikeAim::Unit(instance) = target
        && !crate::geometry::reaches(state, Some(attacker), instance)
    {
        return Err(EngineError::new(SLASH_REFUSAL));
    }
    // R3550001: only the enemy Unit directly across, never a hero.
    if crate::scripts::flags_of(state, attacker).attacks_only_across == Some(true) {
        let across = match target {
            StrikeAim::Hero(_) => false,
            StrikeAim::Unit(instance) => crate::combat::stands_across(state, attacker, instance),
        };
        if !across {
            return Err(EngineError::new(
                "this Unit can only attack the Unit directly across from it",
            ));
        }
    }
    let defender = match target {
        StrikeAim::Hero(_) => return Ok(()),
        StrikeAim::Unit(instance) => instance,
    };
    if crate::slumber::is_slumbering(defender) {
        return Err(EngineError::new(SLUMBER_REFUSAL));
    }
    // R3543002: Evasive is "Can't be attacked" as a keyword.
    let unnameable = match reach {
        Reach::Kept => no_attack_may_name(auras, defender),
        Reach::Waived => crate::effects::firewall::is_contained(state, defender),
    };
    if unnameable {
        return Err(EngineError::new("that unit cannot be attacked"));
    }
    // R3546001: a GIGA meets "this lane" from either lane (Top Loser's attacker included).
    if attackable_only_from_lane(state, defender) && !crate::giga::lanes_meet(attacker, defender) {
        return Err(EngineError::new("only a unit in its lane may attack that unit"));
    }
    // R5865207: only an attacker of the rarities it names.
    if crate::items::rarity_bars_attack(state, attacker, defender) {
        return Err(EngineError::new(
            "that unit can be attacked only by cards of another rarity",
        ));
    }
    if reach == Reach::Kept && flies_out_of_reach(auras, attacker, defender) {
        return Err(EngineError::new(
            "only a Flying or Ranged unit may attack that unit",
        ));
    }
    Ok(())
}

/// R783002, R783003: in Attack Position, a Flying unit is attacked only by Flying or Ranged.
fn flies_out_of_reach(auras: &AuraTable<'_>, attacker: &CardInstance, defender: &CardInstance) -> bool {
    if !flies_aloft(auras, defender) {
        return false;
    }
    !auras.unit_has(attacker, KeywordKind::Flying) && !auras.unit_has(attacker, KeywordKind::Ranged)
}

/// R783002, R783003: the defender's half of `flies_out_of_reach`: Flying and not in Defense Position.
pub(crate) fn flies_aloft(auras: &AuraTable<'_>, defender: &CardInstance) -> bool {
    let view = auras.unit_view(defender);
    has_keyword(&view.keywords, KeywordKind::Flying) && view.position != Position::Def
}

// Berserk

/// B5 E35: a status kept until it leaves the field (R78).
pub fn is_berserk(card: &CardInstance) -> bool {
    card.berserk == Some(true)
}

/// B5 E35: on the field, not yet Berserk, not immune.
pub fn can_go_berserk(state: &GameState, card: &CardInstance) -> bool {
    // R1081000: as may one standing in the backrow.
    if !crate::zones::in_units_row_or_standing(state, card) {
        return false;
    }
    if !active_on_field(state, card) {
        return false;
    }
    card.berserk != Some(true) && crate::scripts::flags_of(state, card).never_berserk != Some(true)
}

/// On the field and atop its pile (§3.2, R13).
fn active_on_field(state: &GameState, card: &CardInstance) -> bool {
    match slot_of(state, card) {
        Some(at) => card_at(state, at).is_some_and(|held| held.id == card.id),
        None => false,
    }
}
