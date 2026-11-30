//! ME-RANDOMTARGETS (Meditative #86 Mayor Medinamogger): while a Mayor acts on the field,
//! both players' declared targets, `target` prompts and attack targets are drawn at random from
//! the legal ones (R1200; MD-E9). The Radiant face's Lucky 1 rolls its controller's draws again
//! and keeps the better (R1201; MD-E10). A Nerf's Unlucky counts against it, and a net below 0
//! rolls them again keeping the worse (R5414000). Luck 0 draws exactly once, so a game with no
//! Lucky or Unlucky Mayor in it replays byte for byte (D14).

use crate::combat::AttackTarget;
use crate::damage::DamageTarget;
use crate::faces::card_type_of;
use crate::rng::Rng;
use crate::state::{CardInstance, GameState, ModifierKind};
use crate::wire::{CardType, KeywordKind, PLAYER_IDS, PlayerId, Selection, TargetAim, opponent_of};

/// R4590001 (IA #130 Prompt Injection, IA #142 The Jailbreaker): whether `player`'s play of
/// `card` draws its declared targets at random. A Mayor keeps drawing every play's, exactly as
/// `targets_random` does; otherwise only a face-up Spell play does — a cast never carries one
/// (R70), and a face-down set draws nothing — when the player holds a live
/// `RandomTargetsNextSpell`, or a card in the opponent's active units carries
/// `random_opponent_spell_targets`.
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

/// R1200: whether a Mayor acts on the field — a card in either player's active units whose running
/// face carries `random_targets`.
pub fn targets_random(state: &GameState) -> bool {
    PLAYER_IDS.into_iter().any(|player| {
        crate::zones::active_units_of(state, player)
            .into_iter()
            .any(|card| crate::scripts::flags_of(state, card).random_targets == Some(true))
    })
}

/// R1201, R5414000: the net luck of `chooser`'s acting Mayors, each one's Lucky less its Unlucky
/// (`unit_view`'s keywords), summed — the extra rolls their controller's random targets take, below
/// 0 when Unlucky outweighs, which `Rng::lucky` rolls worst-of (R5236020). The opponent's rolls take
/// none.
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

/// How many of these picks are on the aim's preferred side (R656's aim: an enemy for harm, a
/// friend for help), as `rng.lucky`'s ranking reads them.
fn aimed_count(state: &GameState, chooser: PlayerId, aim: TargetAim, picks: &[Selection]) -> usize {
    picks
        .iter()
        .filter(|pick| match aim {
            TargetAim::Harm => crate::random_cast::is_enemy_pick(state, chooser, pick),
            TargetAim::Help => crate::random_cast::is_friendly_pick(state, chooser, pick),
        })
        .count()
}

/// R1200, R1201: draw a declaration's picks at random — `random_picks`' uniform set — rolling
/// again for the chooser's Lucky and keeping the later roll only when it has strictly more picks
/// on the aim's side. Luck 0 rolls once. Below 0 (R5414000) it keeps the roll with no more picks
/// there.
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

/// R1201: how an attack target ranks for `attacker`: first one whose strike back it survives,
/// then one it destroys (MD-E10's order after the aim's side, which every attack target is). A
/// Duos hero is destroyed only once its own HP and its team's pool are both gone (R1168003).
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

/// R1200, R1201: draw an attack's target from the legal ones (`attack_targets`, §4.2 steps
/// 2 and 3). An empty list draws nothing (R129: a fizzle takes no randomness). The chooser's
/// Lucky rolls again, ranking by stats alone: surviving the strike back first, then destroying.
/// Below 0 (R5414000) it keeps the roll ranked no higher.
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
