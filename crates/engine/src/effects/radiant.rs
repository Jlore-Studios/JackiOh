//! Make Radiant (SPEC §6.3, §5.2, R74): a flag, so the face swaps on the next read; damage and buffs stay and
//! no Cry fires, as it is not an entry (R22).

use indexmap::IndexSet;
use serde::{Deserialize, Serialize};

use crate::catalog::def_of;
use crate::chance::{ChanceRoll, tell_own_chance};
use crate::effects::targets::{PlayerSpec, TargetSpec, instance_by_id_or_spec, player_of};
use crate::faces::card_type_of;
use crate::rng::Rng;
use crate::script::{Effect, EffectContext, EngineSink};
use crate::state::{CardInstance, find_instance_mut};
use crate::wire::{GameEvent, Keyword, KeywordKind, OneOrMany, PlayerId, Row, Zone, ZoneName};

/// Which card: a pick (#26 Glowy Jelly Bean, R81), `{ of: "self" }` (Radiant Saintess, R22) or a captured id;
/// plain data keeps card files pure (CLAUDE.md rule 5).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RadiantTarget {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
}

/// Where a random "becomes Radiant" looks (#28).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum RadiantZone {
    Hand,
    Library,
    Field,
}

/// R97, R177: hidden from someone: a hand (§9.1), a library or a face-down trap (R33, §10.8).
fn hidden_from_someone(ctx: &EffectContext<'_>, card: &CardInstance) -> bool {
    match card.zone {
        Zone::Hand { .. } | Zone::Library { .. } => return true,
        Zone::Field {
            row: Row::Backrow, ..
        } => {}
        _ => return false,
    }
    if card.face_up == Some(true) {
        return false;
    }
    let card_type = card_type_of(ctx.state, card);
    crate::catalog::TRAP_TYPES.contains(&card_type)
}

/// §5.2, §6.3: a Radiant card is untouched, but a hidden one is cued anyway (R97), else the cues would tell
/// which of #29's hand or #26's pick was already Radiant, which R177 hides (random picks skip Radiant, R60).
/// `card` is a snapshot.
pub(crate) fn make_radiant(ctx: &mut EffectContext<'_>, card: &CardInstance) -> bool {
    // R3558001: no longer a lend.
    crate::hand_order::forget_lend(ctx.state, &card.id);
    let card = crate::zones::live_or(ctx.state, card);
    if card.radiant {
        if hidden_from_someone(ctx, &card) {
            ctx.events.push(GameEvent::RadiantSet {
                instance_id: card.id.clone(),
                def_id: card.def_id.clone(),
                zone: card.zone.clone(),
            });
        }
        return false;
    }
    // R311: a library card's `knownAs` stays.
    if let Some(live) = find_instance_mut(ctx.state, &card.id) {
        live.radiant = true;
    }
    gain_newly_printed(ctx, &card);
    // R4817000: the face's Brittle.
    crate::brittle_count::refit_brittle_to_face(ctx.state, &card.id);
    // R6554000: a Radiant face printing Lucky cancels the Unlucky a Nerf left on the base face at once.
    crate::luck::settle(ctx.state, &card.id);
    // R3778000: an Aura draws what the Radiant face asks beyond its list.
    crate::effects::buff::follow_combat_keywords(ctx, &card.id);
    ctx.events.push(GameEvent::RadiantSet {
        instance_id: card.id.clone(),
        def_id: card.def_id.clone(),
        zone: card.zone.clone(),
    });
    true
}

/// §5.2: "newly gained keywords apply at once": a Divine Shield (#20, #50, #89) or, R4817001, Reborn
/// (#25, #56, C+ #6, …) only the radiant face prints comes up again (§10.4, `buff::grant_onto`).
fn gain_newly_printed(ctx: &mut EffectContext<'_>, card: &CardInstance) {
    // A Vanilla unit prints nothing (§6.3).
    if card.zone.z() != ZoneName::Field || card.vanilla {
        return;
    }
    let def = def_of(Some(&*ctx.state), &card.def_id);
    let newly = |kind: KeywordKind| {
        let prints = |keywords: &[Keyword]| keywords.iter().any(|keyword| keyword.kind() == kind);
        prints(def.radiant.keywords.as_slice()) && !prints(def.base.keywords.as_slice())
    };
    let shield = card.divine_shield_spent == Some(true) && newly(KeywordKind::DivineShield);
    let reborn = card.reborn_spent == Some(true) && newly(KeywordKind::Reborn);
    if let Some(live) = find_instance_mut(ctx.state, &card.id) {
        if shield {
            live.divine_shield_spent = None;
        }
        if reborn {
            live.reborn_spent = None;
        }
    }
}

/// §3.2, R13: only a pile's top or a carried Unit (R446, R1824000) is on the field.
fn field_cards_of(ctx: &EffectContext<'_>, player: PlayerId) -> Vec<CardInstance> {
    // R1839000, R4322000: no Dormant card; R4453000: no Spell-immune Unit for a Spell.
    crate::plague::reachable_permanents_on_field(ctx.state, player)
        .into_iter()
        .filter(|card| card.controller == player)
        .filter(|card| !crate::restrictions::unaffected_by(ctx, card))
        .cloned()
        .collect()
}

/// The zones' cards, Radiant included, in hand, library-top-down and lane order, so a draw hangs only on
/// (seed, cursor); picks narrow it (R60, R242).
fn pool_of(ctx: &EffectContext<'_>, player: PlayerId, zones: &[RadiantZone]) -> Vec<CardInstance> {
    let side = &ctx.state.players[player];
    let mut seen: IndexSet<String> = IndexSet::new();
    let mut pool: Vec<CardInstance> = Vec::new();
    for zone in zones {
        let cards: Vec<CardInstance> = match zone {
            RadiantZone::Hand => side.hand.clone(),
            RadiantZone::Library => side.library.clone(),
            RadiantZone::Field => field_cards_of(ctx, player),
        };
        for card in cards {
            if seen.contains(&card.id) {
                continue;
            }
            seen.insert(card.id.clone());
            pool.push(card);
        }
    }
    pool
}

/// §6.3 Make Radiant: one named card.
pub fn set_radiant(args: RadiantTarget) -> Effect {
    Effect::new("setRadiant", move |ctx| {
        let Some(card) = instance_by_id_or_spec(ctx, args.instance_id.as_deref(), args.target.as_ref())
        else {
            return;
        };
        make_radiant(ctx, &card);
    })
}

/// R3569000 (S+ Tears of the Kwzki Tree): sets `GameState.radiantWorld`, which `radiate_world` applies at
/// every settled check.
pub fn make_all_radiant() -> Effect {
    Effect::new("makeAllRadiant", |ctx| {
        ctx.state.radiant_world = Some(true);
    })
}

/// R3569000: `make_all_radiant`'s sweep at the settled `state_check`: every card in every zone but the
/// resolving and the gone turns Radiant, active side first (R68), drawing nothing (R129). A hidden pile
/// (hand, face-down trap, library) holding any non-Radiant card cues all its cards, so cues count nothing
/// unreadable (R97, R177, R440). Returns whether any card turned (a cue alone is no change), so the check
/// judges the board left (R3908000).
pub(crate) fn radiate_world(sink: &mut EngineSink<'_>) -> bool {
    if sink.state.radiant_world != Some(true) {
        return false;
    }
    let active = sink.state.active;
    let mut ctx = EffectContext::new(sink.reborrow(), active);
    let mut swept: Vec<CardInstance> = Vec::new();
    for player in crate::state::active_first(ctx.state) {
        let cards: Vec<CardInstance> = crate::state::side_cards(&ctx.state.players[player])
            .filter(|card| !matches!(card.zone, Zone::Resolving { .. } | Zone::Gone { .. }))
            .cloned()
            .collect();
        for reader in READERS {
            let group: Vec<&CardInstance> = cards
                .iter()
                .filter(|card| readers_of(&ctx, card) == reader)
                .collect();
            let whole = reader != Readers::Everyone && group.iter().any(|card| !card.radiant);
            swept.extend(group.into_iter().filter(|card| whole || !card.radiant).cloned());
        }
    }
    let mut changed = false;
    for card in &swept {
        changed |= make_radiant(&mut ctx, card);
    }
    changed
}

/// MD-D6 (§5.2's exception, Meditative #53 Prestige): Make Radiant reversed (`deradianted`): damage, buffs
/// and tuning stay, Radiant-only keywords go, no Cry, Brittle follows the face (R4817000); a fused card
/// returns to its fused base (R77).
pub fn clear_radiant(args: RadiantTarget) -> Effect {
    Effect::new("clearRadiant", move |ctx| {
        let Some(card) = instance_by_id_or_spec(ctx, args.instance_id.as_deref(), args.target.as_ref())
        else {
            return;
        };
        let card = crate::zones::live_or(ctx.state, &card);
        if !card.radiant {
            return;
        }
        // R311, as Make Radiant.
        if let Some(live) = find_instance_mut(ctx.state, &card.id) {
            live.radiant = false;
        }
        // R4817000: the base face's Brittle.
        crate::brittle_count::refit_brittle_to_face(ctx.state, &card.id);
        ctx.events.push(GameEvent::Deradianted {
            instance_id: card.id.clone(),
            def_id: card.def_id.clone(),
            zone: card.zone.clone(),
        });
    })
}

/// `setRadiantRandom`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SetRadiantRandomArgs {
    pub zones: OneOrMany<RadiantZone>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// A random "becomes Radiant" (#23, #27, #28, #93 grade B): `count` different non-Radiant cards drawn
/// uniformly, all when fewer (R60), split by who may read each (R242).
pub fn set_radiant_random(args: SetRadiantRandomArgs) -> Effect {
    Effect::new("setRadiantRandom", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let zones: Vec<RadiantZone> = args.zones.as_slice().to_vec();
        let count = args.count.unwrap_or(1).max(0) as usize;
        // Read before any change.
        let every_card = pool_of(ctx, player, &zones);
        let mut groups: Vec<Vec<CardInstance>> = Vec::new();
        for reader in READERS {
            let mut group = Vec::new();
            for card in &every_card {
                if readers_of(ctx, card) == reader {
                    group.push(card.clone());
                }
            }
            groups.push(group);
        }
        // R242: a public group's slots are its non-Radiant cards; a hidden card is a slot whatever its face.
        let sizes: Vec<usize> = groups
            .iter()
            .enumerate()
            .map(|(at, cards)| {
                if READERS[at] == Readers::Everyone {
                    cards.iter().filter(|card| !card.radiant).count()
                } else {
                    cards.len()
                }
            })
            .collect();
        let quotas = split_picks(ctx.sink.rng, &sizes, count);

        let mut chosen: IndexSet<String> = IndexSet::new();
        for (at, cards) in groups.iter().enumerate() {
            let quota = quotas.get(at).copied().unwrap_or(0);
            if quota == 0 {
                continue;
            }
            // R60 in the group; R129: none drawn when none left.
            let fresh: Vec<CardInstance> = cards.iter().filter(|card| !card.radiant).cloned().collect();
            let picks: Vec<CardInstance> = if fresh.is_empty() {
                Vec::new()
            } else {
                ctx.sink.rng.shuffle(&fresh).into_iter().take(quota).collect()
            };
            for card in &picks {
                chosen.insert(card.id.clone());
            }
            // R177: unmade picks are cued on its Radiant cards, so a hidden group's cues number its share.
            for card in cards.iter().filter(|held| held.radiant).take(quota - picks.len()) {
                chosen.insert(card.id.clone());
            }
        }
        // R242: events go group by group (`READERS`), lest a pick's place beside a public one tell which
        // hidden card it was.
        for cards in &groups {
            for card in cards {
                if chosen.contains(&card.id) {
                    make_radiant(ctx, card);
                }
            }
        }
    })
}

/// R242: a pool card's readers: everyone, its side's player (hand, face-down trap: §9.1, R33) or nobody
/// (library, §3), in event order.
const READERS: [Readers; 3] = [Readers::Everyone, Readers::Owner, Readers::Nobody];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Readers {
    Everyone,
    Owner,
    Nobody,
}

fn readers_of(ctx: &EffectContext<'_>, card: &CardInstance) -> Readers {
    if card.zone.z() == ZoneName::Library {
        return Readers::Nobody;
    }
    if hidden_from_someone(ctx, card) {
        Readers::Owner
    } else {
        Readers::Everyone
    }
}

/// R242: each reader group's share of `count`: uniform slots among all, a hidden card a slot whatever its
/// face, so the split hangs on sizes alone (§9.1). All slots taken or one group draws nothing (R129), leaving
/// R60's pick.
fn split_picks(rng: &mut Rng, sizes: &[usize], count: usize) -> Vec<usize> {
    let total: usize = sizes.iter().sum();
    let groups = sizes.iter().filter(|size| **size > 0).count();
    if total <= count || groups <= 1 {
        return sizes.iter().map(|size| (*size).min(count)).collect();
    }
    let slots: Vec<usize> = sizes
        .iter()
        .enumerate()
        .flat_map(|(at, size)| std::iter::repeat_n(at, *size))
        .collect();
    let mut quotas: Vec<usize> = vec![0; sizes.len()];
    for at in rng.shuffle(&slots).into_iter().take(count) {
        quotas[at] += 1;
    }
    quotas
}

/// §6.1's Lucky X keeps "the best": a success (R32).
fn keep_success(a: bool, b: bool) -> bool {
    a || b
}

/// `radiantChance`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RadiantChanceArgs {
    /// Which zones are rolled; singular as the card files spell it (`set_radiant_random`'s `zones` differs,
    /// reported).
    pub zone: OneOrMany<RadiantZone>,
    /// Per-card probability: 0.3 for "30%".
    pub chance: f64,
    /// §6.1 Lucky X: extra rolls per card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lucky: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// A per-card chance (#42 Selective Breeding): one roll per card in `pool_of`'s order (§10.7). EVERY card is
/// rolled, Radiant included (§8 #42 is not R60's pick), so the draw count never hangs on unreadable faces
/// (R177, §9.1). Read as this applies, so an earlier exile is never rolled (§4.5, R59).
pub fn radiant_chance(args: RadiantChanceArgs) -> Effect {
    Effect::new("radiantChance", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let zones: Vec<RadiantZone> = args.zone.as_slice().to_vec();
        // R987: the controller's Luck adds rolls.
        let luck = crate::query::luck_of(&*ctx.sink.state, ctx.controller);
        // R5236020: net luck; below 0 keeps the worst roll.
        let lucky = args.lucky.unwrap_or(0) + luck;
        let chance = args.chance;

        // A snapshot, so each card gets exactly its own rolls.
        for card in pool_of(ctx, player, &zones) {
            let hit = ctx.sink.rng.lucky(lucky, |rng| rng.chance(chance), keep_success);
            tell_own_chance(
                ctx,
                ChanceRoll::of(hit, chance, lucky, "Made Radiant", "Unchanged"),
            );
            if hit {
                make_radiant(ctx, &card);
            }
        }
    })
}
