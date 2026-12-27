//! ME-RANDOMTARGETS (Meditative #86): while a Mayor acts, every declared, prompted and attack target is drawn
//! at random from the legal ones (R1200; MD-E9). Radiant Lucky 1 keeps the better of two (R1201; MD-E10), a
//! net below 0 the worse (R5414000). Luck 0 draws once, so a game with no Lucky or Unlucky Mayor replays
//! byte for byte (D14).

use crate::combat::AttackTarget;
use crate::damage::DamageTarget;
use crate::faces::card_type_of;
use crate::rng::Rng;
use crate::state::{CardInstance, GameState, ModifierKind};
use crate::texts::Feature;
use crate::wire::{CardType, KeywordKind, PLAYER_IDS, PlayerId, Selection, TargetAim, opponent_of};

/// R4590001 (IA #130, IA #142): under a Mayor (`targets_random`), or for a face-up Spell play (not a cast,
/// R70) with a live `RandomTargetsNextSpell` or an opposing `random_opponent_spell_targets` unit.
pub fn play_targets_random(state: &GameState, player: PlayerId, card: &CardInstance) -> bool {
    if targets_random(state) {
        return true;
    }
    if card_type_of(state, card) != CardType::Spell || card.set_as.is_some() {
        return false;
    }
    if state.players[player].mods.iter().any(|modifier| {
        matches!(modifier.kind, ModifierKind::RandomTargetsNextSpell)
            && crate::mana::modifier_is_live(state, modifier)
    }) {
        return true;
    }
    crate::zones::active_units_of(state, opponent_of(player))
        .into_iter()
        .any(|unit| crate::scripts::flags_of(state, unit).random_opponent_spell_targets == Some(true))
}

/// R1200: an active unit of either side runs `random_targets`.
pub fn targets_random(state: &GameState) -> bool {
    state.may_have(Feature::random_targets)
        && PLAYER_IDS.into_iter().any(|player| {
            crate::zones::active_units_of(state, player)
                .into_iter()
                .any(|card| crate::scripts::flags_of(state, card).random_targets == Some(true))
        })
}

/// R1201, R5414000: the summed Lucky less Unlucky of `chooser`'s acting Mayors, its random targets' extra
/// rolls (worst-of below 0, R5236020).
pub fn mayor_luck(state: &GameState, chooser: PlayerId) -> i32 {
    crate::zones::active_units_of(state, chooser)
        .into_iter()
        .filter(|card| crate::scripts::flags_of(state, card).random_targets == Some(true))
        .map(|card| {
            let keywords = crate::layers::unit_view(state, card).keywords;
            let lucky = crate::tuning::numbered_sum(&keywords, KeywordKind::Lucky).unwrap_or(0);
            let unlucky = crate::tuning::numbered_sum(&keywords, KeywordKind::Unlucky).unwrap_or(0);
            lucky - unlucky
        })
        .sum::<i32>()
}

/// Picks on the aim's side (R656: enemy for harm, friend for help), `rng.lucky`'s ranking.
fn aimed_count(state: &GameState, chooser: PlayerId, aim: TargetAim, picks: &[Selection]) -> usize {
    picks
        .iter()
        .filter(|pick| match aim {
            TargetAim::Harm => crate::random_cast::is_enemy_pick(state, chooser, pick),
            TargetAim::Help => crate::random_cast::is_friendly_pick(state, chooser, pick),
        })
        .count()
}

/// R1200, R1201: a declaration's random picks (`random_picks`), rerolled for Lucky, keeping a later roll only
/// with strictly more picks on the aim's side; below 0 (R5414000), one with no more.
pub fn draw_picks(
    state: &GameState,
    rng: &mut Rng,
    chooser: PlayerId,
    options: &[Selection],
    low: i32,
    high: i32,
    aim: TargetAim,
) -> Vec<Selection> {
    let luck = mayor_luck(state, chooser);
    rng.lucky(
        luck,
        |rng| crate::random_cast::random_picks(rng, options, low, high),
        |first, second| {
            if aimed_count(state, chooser, aim, &second) > aimed_count(state, chooser, aim, &first) {
                second
            } else {
                first
            }
        },
    )
}

/// R1201: an attack target's rank for `attacker`: survives the strike back, then destroys (MD-E10's order). A
/// Duos hero dies only with its HP and team pool gone (R1168003).
fn attack_score(
    state: &GameState,
    attacker: &crate::state::CardInstance,
    target: &AttackTarget,
) -> (bool, bool) {
    let view = crate::layers::unit_view(state, attacker);
    match target {
        DamageTarget::Hero { player } => {
            let health = crate::duos_life::effective_life(state, *player);
            (true, view.attack >= health)
        }
        DamageTarget::Unit { instance } => {
            let defender = crate::layers::unit_view(state, instance);
            let survives = defender.attack < view.health;
            let destroys = view.attack >= defender.health;
            (survives, destroys)
        }
    }
}

/// R1200, R1201: an attack's random target (`attack_targets`, §4.2 steps 2 and 3), none from an empty list
/// (R129); Lucky reranks by survive-then-destroy, below 0 (R5414000) keeping the lower.
pub fn draw_attack_target(
    state: &GameState,
    rng: &mut Rng,
    attacker: &crate::state::CardInstance,
) -> Option<AttackTarget> {
    let options = crate::combat::attack_targets(state, attacker);
    if options.is_empty() {
        return None;
    }
    let luck = mayor_luck(state, attacker.controller);
    let at = rng.lucky(
        luck,
        |rng| rng.int(options.len() as i32),
        |first, second| {
            let rank = |at: i32| {
                usize::try_from(at)
                    .ok()
                    .and_then(|at| options.get(at))
                    .map(|target| attack_score(state, attacker, target))
                    .unwrap_or((false, false))
            };
            if rank(second) > rank(first) { second } else { first }
        },
    );
    usize::try_from(at).ok().and_then(|at| options.get(at)).cloned()
}
