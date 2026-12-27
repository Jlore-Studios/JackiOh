//! Vainglorious engine pieces (R5865200–R5865219).

use serde_json::json;

use crate::config::{PERCENT, SINCE_LAST_TURN};
use crate::damage::{DamageTarget, acting_texts_with};
use crate::effects::{BuffThisTurnArgs, RememberArgs, buff_this_turn, counter_play, remember};
use crate::script::{EngineSink, TriggerDef};
use crate::state::{CardInstance, GameState, find_instance, find_instance_mut};
use crate::wire::{CardType, GameEvent, GameEventType, Keyword, PlayerId};

/// `percent` of `amount`, rounded down.
pub fn percent_of(amount: i32, percent: i32) -> i32 {
    amount.saturating_mul(percent) / PERCENT
}

/// Each acting card of `player`'s declared number for a flag (R386).
pub(crate) fn declared_flags(
    state: &GameState,
    player: PlayerId,
    feature: crate::texts::Feature,
    pick: fn(&crate::script::StaticFlags) -> Option<i32>,
    key: &str,
) -> Vec<i32> {
    acting_texts_with(state, player, feature)
        .iter()
        .filter_map(|card| {
            pick(&crate::scripts::flags_of(state, card))
                .map(|flag| crate::params::declared_or(state, card, key, flag))
        })
        .collect()
}

/// The lowest hit cap acting for `player`, a percent of max health.
pub fn hit_cap_percent_of(state: &GameState, player: PlayerId) -> Option<i32> {
    declared_flags(
        state,
        player,
        crate::texts::Feature::hit_cap_percent,
        |flags| flags.hit_cap_percent,
        "hitCap",
    )
    .into_iter()
    .min()
}

/// §4.4 step 3: the most one hit may deal this Unit under its side's hit caps.
pub fn unit_hit_cap(state: &GameState, unit: &CardInstance) -> Option<i32> {
    let percent = hit_cap_percent_of(state, unit.controller)?;
    let max = crate::layers::unit_view(state, unit).max_health;
    Some(percent_of(max, percent).max(0))
}

/// §4.4 step 3: the most one hit may deal `player`'s hero under their hit caps.
pub fn hero_hit_cap(state: &GameState, player: PlayerId) -> Option<i32> {
    let percent = hit_cap_percent_of(state, player)?;
    Some(percent_of(hero_max_health(state, player), percent).max(0))
}

/// R5865201: the percent `player`'s hero takes less from each hit, summed.
pub fn hero_damage_cut_of(state: &GameState, player: PlayerId) -> i32 {
    declared_flags(
        state,
        player,
        crate::texts::Feature::hero_damage_cut_percent,
        |flags| flags.hero_damage_cut_percent,
        "damageCut",
    )
    .into_iter()
    .sum::<i32>()
    .clamp(0, PERCENT)
}

/// A hero hit after Armor and the divisors, less `cut` percent (`hero_damage_cut_of`) rounded down.
pub fn cut_hero_hit(amount: i32, cut: i32) -> i32 {
    if cut == 0 || amount <= 0 {
        return amount;
    }
    amount - percent_of(amount, cut)
}

/// Whether the game keeps each hit's turn.
pub fn keeps_damage_turns(state: &GameState) -> bool {
    state.damage_turns == Some(true)
}

/// At a turn start: open the record once any card in the game reads it.
pub(crate) fn open_damage_turns(state: &mut GameState) {
    if keeps_damage_turns(state) {
        return;
    }
    let reads = crate::state::every_instance(state)
        .any(|card| crate::scripts::flags_of(state, card).reads_damage_turns == Some(true));
    if reads {
        state.damage_turns = Some(true);
    }
}

/// §4.4 step 5: a hit dealt 1 or more to `target`.
pub(crate) fn note_damaged(state: &mut GameState, target: &DamageTarget) {
    if !keeps_damage_turns(state) {
        return;
    }
    let turn = state.turn;
    match target {
        DamageTarget::Hero { player } => state.players[*player].hero_damaged_on_turn = Some(turn),
        DamageTarget::Unit { instance } => {
            if let Some(card) = find_instance_mut(state, &instance.id) {
                card.damaged_on_turn = Some(turn);
            }
        }
    }
}

/// The last turn a hit dealt `target` 1 or more, if kept.
pub fn last_damaged_turn(state: &GameState, target: &DamageTarget) -> Option<i32> {
    match target {
        DamageTarget::Hero { player } => state.players[*player].hero_damaged_on_turn,
        DamageTarget::Unit { instance } => {
            find_instance(state, &instance.id).and_then(|card| card.damaged_on_turn)
        }
    }
}

/// Whether `target` has taken no damage this turn or the one before ("since your last turn").
pub fn undamaged_since_last_turn(state: &GameState, target: &DamageTarget) -> bool {
    last_damaged_turn(state, target).is_none_or(|turn| turn < state.turn - SINCE_LAST_TURN)
}

/// The health `player`'s acting health auras lend their hero, summed.
pub fn hero_health_aura_of(state: &GameState, player: PlayerId) -> i32 {
    declared_flags(
        state,
        player,
        crate::texts::Feature::hero_health_aura,
        |flags| flags.hero_health_aura,
        "heroHealth",
    )
    .into_iter()
    .sum::<i32>()
    .max(0)
}

/// The hero's max health for a percent: its starting health and what its auras lend now.
pub fn hero_max_health(state: &GameState, player: PlayerId) -> i32 {
    crate::query::starting_health_of(state, player) + state.players[player].hero_health_lent.unwrap_or(0)
}

/// What `player`'s hero lacks of `hero_max_health`, never below 0.
pub fn hero_missing_health(state: &GameState, player: PlayerId) -> i32 {
    (hero_max_health(state, player) - state.players[player].hero.health).max(0)
}

/// R5865203: at the settled state check each hero gains or loses what its auras' lending changed.
pub(crate) fn sync_hero_health_auras(sink: &mut EngineSink<'_>) {
    for player in crate::wire::PLAYER_IDS {
        let lent = sink.state.players[player].hero_health_lent.unwrap_or(0);
        let want = hero_health_aura_of(sink.state, player);
        if want == lent {
            continue;
        }
        let health = sink.state.players[player].hero.health;
        let next = if want > lent {
            health + (want - lent)
        } else {
            let floor = health.min(crate::query::starting_health_of(sink.state, player));
            (health - (lent - want)).max(floor)
        };
        sink.state.players[player].hero_health_lent = (want > 0).then_some(want);
        if next != health {
            crate::damage::set_hero_health(sink, player, next, None);
        }
    }
}

/// Whether an acting card of `player` makes their hero Immune to Spells.
pub fn hero_immune_to_spells(state: &GameState, player: PlayerId) -> bool {
    crate::query::acting_with_flag(
        state,
        player,
        crate::texts::Feature::hero_immune_to_spells,
        |flags| flags.hero_immune_to_spells,
    )
}

/// A Spell neither targets nor damages an immune hero.
pub fn spell_cannot_reach_hero(state: &GameState, source: Option<&CardInstance>, player: PlayerId) -> bool {
    crate::restrictions::is_spell_source(state, source) && hero_immune_to_spells(state, player)
}

/// The memory key of a counter's last turn.
pub const FIRST_SPELL_COUNTERED_KEY: &str = "firstSpellCountered";

/// The Spell `event` announces, if `card`'s opponent's first this turn.
pub fn first_enemy_spell(state: &GameState, card: &CardInstance, event: &GameEvent) -> Option<String> {
    let GameEvent::CardAnnounced {
        player,
        instance_id,
        card_type: CardType::Spell,
        ..
    } = event
    else {
        return None;
    };
    let countered = card.memory.get(FIRST_SPELL_COUNTERED_KEY) == Some(&json!(state.turn));
    let first = crate::query::played_this_turn_of_type(state, *player, &[CardType::Spell]) == 0;
    (*player != card.controller && first && !countered).then(|| instance_id.clone())
}

/// R5865204: "the first Spell your opponent plays each turn is Countered".
pub fn counter_first_enemy_spell() -> TriggerDef {
    TriggerDef::new(
        "counter-first-enemy-spell",
        &[GameEventType::CardAnnounced],
        |ctx, event| {
            let Some(me) = ctx.live_self() else {
                return Vec::new();
            };
            let Some(spell) = first_enemy_spell(ctx.state, me, event) else {
                return Vec::new();
            };
            vec![
                remember(RememberArgs {
                    key: FIRST_SPELL_COUNTERED_KEY.to_string(),
                    value: json!(ctx.state.turn),
                }),
                counter_play(crate::prelude::json_as(json!({
                    "target": { "of": "instance", "instanceId": spell }
                }))),
            ]
        },
    )
    .with_when(|ctx, event| {
        ctx.live_self()
            .is_some_and(|me| first_enemy_spell(ctx.state, me, event).is_some())
    })
}

/// A Spell whose catalog marks it as dealing damage (R1748001's `dealsDamage`).
pub fn is_damaging_spell(state: &GameState, card: &CardInstance) -> bool {
    crate::faces::card_type_of(state, card) == CardType::Spell
        && crate::catalog::find_def(Some(state), &card.def_id)
            .is_some_and(|def| def.deals_damage == Some(true))
}

/// The percent heals on `player`'s side are larger, every source summed.
pub fn heal_bonus_percent_of(state: &GameState, player: PlayerId) -> i32 {
    declared_flags(
        state,
        player,
        crate::texts::Feature::heal_bonus_percent,
        |flags| flags.heal_bonus_percent,
        "healBonus",
    )
    .into_iter()
    .sum::<i32>()
    .max(0)
}

/// R5865206: a heal on `player`'s side after R1180003's doubling and the bonus.
pub fn healed_amount(state: &GameState, player: PlayerId, stated: i32) -> i32 {
    let multiplied = stated.saturating_mul(crate::query::heal_multiplier_of(state, player));
    multiplied + percent_of(multiplied, heal_bonus_percent_of(state, player))
}

/// "Healing one of your Units gives it `keywords` until end of turn".
pub fn healed_units_gain(keywords: Vec<Keyword>) -> TriggerDef {
    TriggerDef::new(
        "healed-units-gain",
        &[GameEventType::Healed],
        move |ctx, event| {
            let GameEvent::Healed {
                target_id, amount, ..
            } = event
            else {
                return Vec::new();
            };
            let ours =
                find_instance(ctx.state, target_id).is_some_and(|unit| unit.controller == ctx.controller);
            if *amount < 1 || !ours {
                return Vec::new();
            }
            vec![buff_this_turn(BuffThisTurnArgs {
                target: crate::prelude::json_as(json!({ "of": "instance", "instanceId": target_id })),
                attack: None,
                keywords: Some(keywords.clone()),
            })]
        },
    )
}

/// R5865207: whether `defender` bars `attacker` by catalog rarity.
pub fn rarity_bars_attack(state: &GameState, attacker: &CardInstance, defender: &CardInstance) -> bool {
    let flags = crate::scripts::flags_of(state, defender);
    let Some(allowed) = flags.attackable_only_by.as_ref() else {
        return false;
    };
    let rarity = crate::catalog::find_def(Some(state), &attacker.def_id).map(|def| def.rarity);
    rarity.is_none_or(|rarity| !allowed.contains(&rarity))
}

/// Whether `decl` is an Activate Attack, used in place of an attack.
pub fn is_attack_ability(decl: &crate::script::ActivationDecl) -> bool {
    decl.cost.is_some_and(|cost| cost.attack == Some(true))
}

/// R5865209: the Attack a ramp adds to this attack, rounded half up.
pub fn ramp_bonus(state: &GameState, attacker: &CardInstance) -> i32 {
    ramp_after(state, attacker, attacks_made(attacker) - 1)
}

/// R5865940: the next attack's rise, as the forecast reads it.
pub fn next_ramp_bonus(state: &GameState, attacker: &CardInstance) -> i32 {
    ramp_after(state, attacker, attacks_made(attacker))
}

fn attacks_made(attacker: &CardInstance) -> i32 {
    attacker
        .exertion
        .attacks
        .unwrap_or(if attacker.exertion.attacked { 1 } else { 0 })
}

fn ramp_after(state: &GameState, attacker: &CardInstance, before: i32) -> i32 {
    let Some(ramp) = attacker.attack_ramp else {
        return 0;
    };
    let before = before.max(0);
    let base = crate::catalog::find_def(Some(state), &attacker.def_id)
        .and_then(|def| {
            if attacker.radiant {
                def.radiant.attack
            } else {
                def.base.attack
            }
        })
        .unwrap_or(0)
        .max(0);
    (base * ramp.percent * before + PERCENT / 2) / PERCENT
}

/// `rampAttacks`: the target Unit attacks `attacks` times a turn, each `percent`% of its base more.
pub fn ramp_attacks(target: crate::effects::TargetSpec, attacks: i32, percent: i32) -> crate::script::Effect {
    crate::script::Effect::new("rampAttacks", move |ctx| {
        let Some(DamageTarget::Unit { instance }) = crate::effects::resolve_target(ctx, &target) else {
            return;
        };
        if instance.zone.z() != crate::wire::ZoneName::Field {
            return;
        }
        if let Some(live) = find_instance_mut(ctx.sink.state, &instance.id) {
            live.attack_ramp = Some(crate::state::AttackRamp {
                attacks,
                percent,
                ends_on_hero: None,
            });
        }
    })
}

pub fn ramp_attacks_units(
    target: crate::effects::TargetSpec,
    attacks: i32,
    percent: i32,
) -> crate::script::Effect {
    crate::script::Effect::new("rampAttacks", move |ctx| {
        let Some(DamageTarget::Unit { instance }) = crate::effects::resolve_target(ctx, &target) else {
            return;
        };
        if instance.zone.z() != crate::wire::ZoneName::Field {
            return;
        }
        if let Some(live) = find_instance_mut(ctx.sink.state, &instance.id) {
            live.attack_ramp = Some(crate::state::AttackRamp {
                attacks,
                percent,
                ends_on_hero: Some(true),
            });
        }
    })
}

/// R5865210: the enemies in `unit`'s path: per lane the enemy Unit, backrow Unit, then the hero.
pub fn enemies_in_path(state: &GameState, unit: &CardInstance) -> Vec<DamageTarget> {
    let enemy = crate::wire::opponent_of(unit.controller);
    let mut out = Vec::new();
    for lane in crate::giga::lanes_of(unit) {
        for row in crate::zones::BOTH_ROWS {
            let slot = crate::zones::ZoneSlot {
                player: enemy,
                row,
                lane,
            };
            let Some(card) = crate::giga::occupant_at(state, slot) else {
                continue;
            };
            let standing = crate::zones::in_units_row_or_standing(state, card)
                && crate::zones::acts_on_field(state, card);
            let met = out
                .iter()
                .any(|target| matches!(target, DamageTarget::Unit { instance } if instance.id == card.id));
            if standing && !met {
                out.push(DamageTarget::Unit {
                    instance: card.clone(),
                });
            }
        }
    }
    out.push(DamageTarget::Hero { player: enemy });
    out
}

/// `player`'s Units a chain holds with `hit`.
fn chained_with(state: &GameState, source: Option<&CardInstance>, hit: &CardInstance) -> Vec<CardInstance> {
    crate::zones::active_units_of(state, hit.controller)
        .into_iter()
        .filter(|member| {
            member.id == hit.id || !crate::restrictions::spell_cannot_reach(state, source, member)
        })
        .cloned()
        .collect()
}

/// The echo an enemy chain acting against `player` deals: the most declared `chainEcho`, if any.
pub fn enemy_echo_against(state: &GameState, player: PlayerId) -> Option<i32> {
    declared_flags(
        state,
        crate::wire::opponent_of(player),
        crate::texts::Feature::chains_enemies,
        |flags| flags.chains_enemies,
        "chainEcho",
    )
    .into_iter()
    .max()
}

/// R5865211: each other Unit an enemy chain holds with `hit`, and what it is dealt for `dealt`.
pub fn enemy_echoes(
    state: &GameState,
    source: Option<&CardInstance>,
    hit: &CardInstance,
    dealt: i32,
) -> Vec<(CardInstance, i32)> {
    let Some(times) = enemy_echo_against(state, hit.controller) else {
        return Vec::new();
    };
    chained_with(state, source, hit)
        .into_iter()
        .filter(|member| member.id != hit.id)
        .map(|member| (member, dealt.saturating_mul(times.max(0))))
        .collect()
}

pub fn enemy_spread_against(state: &GameState, player: PlayerId) -> Option<i32> {
    declared_flags(
        state,
        crate::wire::opponent_of(player),
        crate::texts::Feature::spreads_enemies,
        |flags| flags.spreads_enemies,
        "chainSpread",
    )
    .into_iter()
    .max()
}

pub fn enemy_spreads(
    state: &GameState,
    source: Option<&CardInstance>,
    hit: &CardInstance,
    dealt: i32,
) -> Vec<(CardInstance, i32)> {
    let Some(times) = enemy_spread_against(state, hit.controller) else {
        return Vec::new();
    };
    spread_shares(
        chained_with(state, source, hit),
        dealt.saturating_mul(times.max(0)),
    )
}

pub fn spread_shares(members: Vec<CardInstance>, total: i32) -> Vec<(CardInstance, i32)> {
    let count = i32::try_from(members.len()).unwrap_or(i32::MAX);
    if count == 0 || total <= 0 {
        return Vec::new();
    }
    let share = total / count;
    if share <= 0 {
        return Vec::new();
    }
    members.into_iter().map(|member| (member, share)).collect()
}

pub fn aura_chain_of(state: &GameState, player: PlayerId) -> Option<crate::geometry::ChainKind> {
    use crate::geometry::ChainKind;
    if enemy_spread_against(state, player).is_some() {
        Some(ChainKind::Spread)
    } else if enemy_echo_against(state, player).is_some() {
        Some(ChainKind::Shared)
    } else {
        ally_split_of(state, player).map(|_| ChainKind::Split)
    }
}

/// R5865212: the split an ally chain of `player`'s side makes, if one acts.
pub fn ally_split_of(state: &GameState, player: PlayerId) -> Option<crate::script::AllySplit> {
    acting_texts_with(state, player, crate::texts::Feature::chains_allies)
        .iter()
        .find_map(|card| crate::scripts::flags_of(state, card).chains_allies)
}

/// R5865212: each Unit an ally chain holds with `hit` and its share of `amount`.
pub fn ally_shares(
    state: &GameState,
    source: Option<&CardInstance>,
    hit: &CardInstance,
    amount: i32,
) -> Option<Vec<(CardInstance, i32)>> {
    let split = ally_split_of(state, hit.controller)?;
    let members = chained_with(state, source, hit);
    if members.len() < 2 {
        return None;
    }
    let mut rest = amount;
    let mut shares: Vec<i32> = vec![0; members.len()];
    if split == crate::script::AllySplit::ArmorFirst {
        for (share, member) in shares.iter_mut().zip(&members) {
            let armor = crate::wire::armor_of(&crate::layers::unit_view(state, member).keywords);
            let take = armor.min(rest).max(0);
            *share += take;
            rest -= take;
        }
    }
    let even = rest / members.len() as i32;
    Some(
        members
            .into_iter()
            .zip(shares)
            .map(|(member, share)| (member, share + even))
            .collect(),
    )
}

/// Whether `args` is an attack's hit from a delaying source, set aside now (`GameState.delayed_hits`).
pub(crate) fn sets_aside(sink: &mut EngineSink<'_>, args: &crate::damage::DamageArgs) -> bool {
    let Some(source) = args.source.as_ref() else {
        return false;
    };
    let attacking = args
        .flags
        .is_some_and(|flags| flags.attacking == Some(true) && !flags.delayed);
    if !attacking || crate::scripts::flags_of(sink.state, source).delays_attack_damage != Some(true) {
        return false;
    }
    let player = source.controller;
    let due = sink.state.players[player].turns_started + 1;
    let hit = crate::state::DelayedHit {
        source: source.clone(),
        target_id: crate::reduce::attack_target_id(&args.target),
        amount: args.amount,
        player,
        due,
    };
    sink.state.delayed_hits.get_or_insert_with(Vec::new).push(hit);
    true
}

/// At `player`'s turn start: deal their set-aside hits now due.
pub(crate) fn deal_delayed_hits(sink: &mut EngineSink<'_>, player: PlayerId) {
    let Some(held) = sink.state.delayed_hits.take() else {
        return;
    };
    let started = sink.state.players[player].turns_started;
    let (due, kept): (Vec<_>, Vec<_>) = held
        .into_iter()
        .partition(|hit| hit.player == player && hit.due <= started);
    sink.state.delayed_hits = (!kept.is_empty()).then_some(kept);
    for hit in due {
        let Some(target) = crate::combat::attack_target_of(sink.state, &hit.target_id) else {
            continue;
        };
        let source = crate::zones::live_or(sink.state, &hit.source);
        crate::damage::deal_damage(
            sink,
            crate::damage::DamageArgs {
                source: Some(source),
                target,
                amount: hit.amount,
                flags: Some(crate::damage::DamageFlags {
                    combat: Some(true),
                    attacking: Some(true),
                    delayed: true,
                    ..crate::damage::DamageFlags::default()
                }),
            },
        );
    }
}

/// After a strike that dealt `amount` to a Unit, a source whose attack damage chains jumps on from it.
pub(crate) fn chain_attack_damage(
    sink: &mut EngineSink<'_>,
    attacker: &CardInstance,
    target: &DamageTarget,
    amount: i32,
) {
    let DamageTarget::Unit { instance } = target else {
        return;
    };
    if amount <= 0 || crate::scripts::flags_of(sink.state, attacker).chains_attack_damage != Some(true) {
        return;
    }
    let flags = crate::damage::DamageFlags {
        combat: Some(true),
        chain_hit: true,
        ..crate::damage::DamageFlags::default()
    };
    crate::effects::geometry::chain_jumps(
        sink,
        Some(attacker.clone()),
        instance.clone(),
        amount,
        Some(flags),
        false,
    );
}

pub const FIRST_ATTACK_RIDDEN_KEY: &str = "firstAttackRidden";

/// R5865217: as `attacker` declares an attack, each first-attack rider not yet given this turn gives it.
pub(crate) fn ride_first_attack(sink: &mut EngineSink<'_>, attacker: &CardInstance) {
    ride_first_attack_on(sink.state, attacker);
}

fn pending_riders(
    state: &GameState,
    attacker: &CardInstance,
) -> Vec<(String, crate::script::FirstAttackRider)> {
    let turn = state.turn;
    acting_texts_with(
        state,
        attacker.controller,
        crate::texts::Feature::first_attack_rider,
    )
    .iter()
    .filter(|card| card.memory.get(FIRST_ATTACK_RIDDEN_KEY) != Some(&json!(turn)))
    .filter_map(|card| {
        crate::scripts::flags_of(state, card)
            .first_attack_rider
            .clone()
            .map(|mut rider| {
                // R5865850: a tuned `bonus` moves its damage.
                rider.damage = rider
                    .damage
                    .map(|n| crate::params::declared_or(state, card, "bonus", n));
                (card.id.clone(), rider)
            })
    })
    .collect()
}

/// R3100000: `state` once `attacker` declares, its riders given (R5865217); `None` with none pending.
pub(crate) fn as_ridden(state: &GameState, attacker: &CardInstance) -> Option<GameState> {
    if state.active != attacker.controller || pending_riders(state, attacker).is_empty() {
        return None;
    }
    let mut ridden = state.clone();
    ride_first_attack_on(&mut ridden, attacker);
    Some(ridden)
}

fn ride_first_attack_on(state: &mut GameState, attacker: &CardInstance) {
    let turn = state.turn;
    let riders = pending_riders(state, attacker);
    // R5865937: another card's keywords skip an Immutable attacker (R5113000).
    let immutable = crate::layers::is_immutable(state, attacker);
    for (card_id, rider) in riders {
        if let Some(card) = find_instance_mut(state, &card_id) {
            card.memory
                .insert(FIRST_ATTACK_RIDDEN_KEY.to_string(), json!(turn));
        }
        let Some(live) = find_instance_mut(state, &attacker.id) else {
            continue;
        };
        let held = live.attack_rider.get_or_insert_with(Default::default);
        held.damage = Some(held.damage.unwrap_or(0) + rider.damage.unwrap_or(0));
        held.crit = (held.crit == Some(true) || rider.crit == Some(true)).then_some(true);
        if !rider.keywords.is_empty() && !immutable {
            let buff = live.turn_buff.take().filter(|buff| buff.turn == turn);
            let mut buff = buff.unwrap_or(crate::state::TurnBuff {
                turn,
                ..Default::default()
            });
            for keyword in rider.keywords {
                if !buff.keywords.iter().any(|held| held.kind() == keyword.kind()) {
                    buff.keywords.push(keyword);
                }
            }
            live.turn_buff = Some(buff);
        }
    }
}

/// The rider `attacker` holds for this strike, taken off it.
pub(crate) fn take_attack_rider(
    state: &mut GameState,
    attacker: &CardInstance,
) -> Option<crate::script::FirstAttackRider> {
    find_instance_mut(state, &attacker.id).and_then(|live| live.attack_rider.take())
}

/// R5865217: `attacker_id`'s declared attack is over, struck or not, and its rider's damage and crit with it.
/// Never called while the attack only waits on a prompt (R113).
pub(crate) fn drop_attack_rider(state: &mut GameState, attacker_id: &str) {
    if let Some(live) = find_instance_mut(state, attacker_id) {
        live.attack_rider = None;
    }
}

/// R5865216, R5865908: the target Unit, unless Immutable, becomes a Field Spell with Animated on your turn.
pub fn become_animated_field_spell(target: crate::effects::TargetSpec) -> crate::script::Effect {
    crate::script::Effect::new("becomeAnimatedFieldSpell", move |ctx| {
        let Some(DamageTarget::Unit { instance }) = crate::effects::resolve_target(ctx, &target) else {
            return;
        };
        if crate::layers::is_immutable(ctx.sink.state, &instance) {
            return;
        }
        let Some(live) = find_instance_mut(ctx.sink.state, &instance.id) else {
            return;
        };
        if live.zone.z() != crate::wire::ZoneName::Field {
            return;
        }
        live.became = Some(CardType::FieldSpell);
        crate::effects::buff::grant_onto(live, &Keyword::AnimatedOnYourTurn);
        let live = live.clone();
        if !crate::state::is_turn_of(ctx.sink.state, live.controller) {
            crate::animated::return_home(&mut ctx.sink, &live);
        }
    })
}
