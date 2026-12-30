//! The cosmetic pack roll (SPEC §14.6; #1306), pure: from the shipped sets' pool, the account's
//! [`CosmeticHoldings`] and a seed to what each slot grants (R1306000, R1306001), on the cosmetics' own scale
//! with no pity, leaning toward the cards the account owns. [`roll_cosmetic_pack`] is the roll;
//! `economy::open::open_cosmetic_pack` is the decision around it. An opening replays from its log (R1306003).

use std::collections::BTreeSet;

use indexmap::IndexMap;
use jackioh_engine::config::MAX_COPIES;
use jackioh_engine::rng::Rng;
use serde::{Deserialize, Serialize};

use crate::config::{
    COSMETIC_PACK_CARD_WEIGHTS, COSMETIC_PACK_FLOOR_RARITY, COSMETIC_PACK_SLOTS, LEVEL_SKIP_WEIGHT,
    PACK_FLOORED_SLOT, TIER_WEIGHT_TOTAL,
};
use crate::cosmetics::{
    Cosmetic, CosmeticKind, CosmeticRarity, OwnedCosmetics, cosmetic_pack_cosmetics, implying,
    is_default_look, levels_below, offered,
};
use crate::economy::roll::PoolCard;
use crate::economy::tiers::{TierOdds, cosmetic_odds, cosmetic_tier, tier_draw};

const _: () = assert!(COSMETIC_PACK_SLOTS >= 1);

/// What the account holds as a cosmetic pack opens, read through the sets for membership alone, so no hash
/// order touches a draw (R1306003).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CosmeticHoldings {
    pub owned: IndexMap<String, i64>,
    pub card_cosmetics: BTreeSet<(String, String)>,
    pub account_cosmetics: BTreeSet<String>,
}

impl CosmeticHoldings {
    pub fn of(owned: IndexMap<String, i64>, cosmetics: &OwnedCosmetics) -> Self {
        CosmeticHoldings {
            owned,
            card_cosmetics: cosmetics
                .cards
                .iter()
                .map(|held| (held.card_id.clone(), held.cosmetic_id.clone()))
                .collect(),
            account_cosmetics: cosmetics.account.iter().cloned().collect(),
        }
    }

    /// Whether the account owns `MAX_COPIES` of `card_id`: the card is not "new" then.
    fn owns(&self, card_id: &str) -> bool {
        self.owned.get(card_id).copied().unwrap_or(0) >= i64::from(MAX_COPIES)
    }

    /// Whether the account owns the per-card cosmetic `cosmetic` on `card_id`: a row of it, or of a retired
    /// entry that owns it there (R2725002, R3015006), or (R3343000) the card's default look, which every
    /// account owns there. `cosmetic` is the roll's own entry, so an opening logged before a level became a
    /// default look replays with it unowned (R1306003).
    fn holds(&self, card_id: &str, cosmetic: &Cosmetic) -> bool {
        let row = |id: &str| {
            self.card_cosmetics
                .contains(&(card_id.to_string(), id.to_string()))
        };
        row(&cosmetic.id) || implying(&cosmetic.id).any(row) || is_default_look(cosmetic, card_id)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum CosmeticSlotGrant {
    /// An unowned cosmetic of `cosmetic_rarity`, the rarity rolled or the nearest one with something unowned.
    /// `card_id` is the card a per-card cosmetic goes on (`None` for an account cosmetic), and `card_granted`
    /// whether the account lacked that card, so the slot grants it too. R3015003: `below`, the levels an
    /// out-of-order pull grants on that card with its level, lowest first; empty, and left out, otherwise.
    Cosmetic {
        cosmetic_id: String,
        cosmetic_rarity: CosmeticRarity,
        card_id: Option<String>,
        card_granted: bool,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        below: Vec<String>,
    },
    /// A spent slot: nothing was left to own, so it grants nothing. Like every slot, it adds the points of
    /// the cosmetic rarity it rolled to both token bars (R1306001, R1953000, R1999000).
    Bars,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticSlot {
    pub rarity: CosmeticRarity,
    pub grant: CosmeticSlotGrant,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CosmeticOpening {
    pub slots: Vec<CosmeticSlot>,
    pub draws: u32,
}

/// What every economy row of an opening logs in its `ref` (R1306003, §14.11): everything the roll read but
/// the holdings before it, and its result. [`roll_cosmetic_pack`] over that catalog's pool, the holdings
/// before it and `cosmetics`, with `seed`, replays it however the live catalog or registry has moved since.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticOpeningLog {
    pub catalog: String,
    pub seed: String,
    /// The registry's droppable entries the roll picked from ([`cosmetic_pack_cosmetics`]), whole.
    pub cosmetics: Vec<Cosmetic>,
    pub slots: Vec<CosmeticSlot>,
    pub draws: u32,
}

impl CosmeticOpeningLog {
    pub fn of(catalog: &str, registry: &[Cosmetic], seed: &str, opening: &CosmeticOpening) -> Self {
        CosmeticOpeningLog {
            catalog: catalog.to_string(),
            seed: seed.to_string(),
            cosmetics: cosmetic_pack_cosmetics(registry),
            slots: opening.slots.clone(),
            draws: opening.draws,
        }
    }
}

/// The pool cards a per-card cosmetic is not owned on: those it is offered (R2725001), all of them for a
/// foil, a finish or a border, a full art's own card alone (R1313000). One a retired entry owns is owned
/// there (R2725002). An account cosmetic has none. R3015003: a level only where it is the next, every level
/// below it in `droppable` owned there.
fn placements<'p>(
    cosmetic: &'p Cosmetic,
    droppable: &'p [Cosmetic],
    pool: &'p [PoolCard],
    holdings: &'p CosmeticHoldings,
) -> Vec<&'p str> {
    open_places(cosmetic, droppable, pool, holdings, true).collect()
}

/// R3015003: the pool cards a level is open on out of order: offered, not owned, and some level below not.
fn skip_placements<'p>(
    cosmetic: &'p Cosmetic,
    droppable: &'p [Cosmetic],
    pool: &'p [PoolCard],
    holdings: &'p CosmeticHoldings,
) -> Vec<&'p str> {
    open_places(cosmetic, droppable, pool, holdings, false).collect()
}

/// The pool cards `cosmetic` is offered and not owned on, where every level below it is owned (`next`) or not:
/// none for an account cosmetic.
fn open_places<'p>(
    cosmetic: &'p Cosmetic,
    droppable: &'p [Cosmetic],
    pool: &'p [PoolCard],
    holdings: &'p CosmeticHoldings,
    next: bool,
) -> impl Iterator<Item = &'p str> {
    let below = levels_below(droppable, cosmetic);
    pool.iter()
        .filter(|_| cosmetic.kind.is_per_card())
        .filter(|card| offered(cosmetic, Some(&card.id)))
        .filter(|card| !holdings.holds(&card.id, cosmetic))
        .filter(move |card| below.iter().all(|level| holdings.holds(&card.id, level)) == next)
        .map(|card| card.id.as_str())
}

/// Whether the account can still gain `cosmetic` in order: an account cosmetic not owned, or a per-card one
/// with a card left to own it on as its next level.
fn is_open(
    cosmetic: &Cosmetic,
    droppable: &[Cosmetic],
    pool: &[PoolCard],
    holdings: &CosmeticHoldings,
) -> bool {
    if cosmetic.kind.is_per_card() {
        open_places(cosmetic, droppable, pool, holdings, true)
            .next()
            .is_some()
    } else {
        !holdings.account_cosmetics.contains(&cosmetic.id)
    }
}

/// A per-card cosmetic's card (R1306000): one of `placements`, each weighed by `COSMETIC_PACK_CARD_WEIGHTS`.
/// One draw; no placement is `None` and draws nothing.
pub fn pick_card<'c>(
    placements: &[&'c str],
    owned: &IndexMap<String, i64>,
    rng: &mut Rng,
) -> Option<&'c str> {
    let weight = |card_id: &str| {
        if owned.get(card_id).copied().unwrap_or(0) >= i64::from(MAX_COPIES) {
            COSMETIC_PACK_CARD_WEIGHTS.owned
        } else {
            COSMETIC_PACK_CARD_WEIGHTS.unowned
        }
    };
    if placements.is_empty() {
        return None;
    }
    let total: f64 = placements.iter().map(|card| weight(card)).sum();
    let mut point = rng.next() * total;
    for card in placements {
        point -= weight(card);
        if point < 0.0 {
            return Some(card);
        }
    }
    // Rounding can leave the point a hair past the last edge.
    placements.last().copied()
}

/// What a slot grants once its rarity `rolled` (R1306000, R1306001): the first rarity in
/// `rolled.floored_fallback_order(floor)` with a cosmetic of `droppable` still open supplies one, picked
/// uniformly (one draw); a per-card one then takes its card by [`pick_card`] (one draw), an account one has
/// none. A Legendary or Mythic one is a chase, and drops like any other (R1333000). With nothing open in any
/// rarity the slot is spent: `Bars`, with no draw.
///
/// R3015003: a level is open in order only as its card's next. Each rarity tried that has a level open out of
/// order on some card first takes one draw below `TIER_WEIGHT_TOTAL`: below `LEVEL_SKIP_WEIGHT` it picks such a
/// level (one draw) and its card among those (one draw), and grants it with every level below it the card does
/// not own (`below`); at or past it, the rarity is tried in order as ever.
pub fn slot_grant(
    rolled: CosmeticRarity,
    floor: CosmeticRarity,
    pool: &[PoolCard],
    droppable: &[Cosmetic],
    holdings: &CosmeticHoldings,
    rng: &mut Rng,
) -> CosmeticSlotGrant {
    for tier in rolled.floored_fallback_order(floor) {
        let skips: Vec<(&Cosmetic, Vec<&str>)> = droppable
            .iter()
            .filter(|cosmetic| cosmetic.rarity == tier && cosmetic.level.is_some())
            .map(|cosmetic| (cosmetic, skip_placements(cosmetic, droppable, pool, holdings)))
            .filter(|(_, places)| !places.is_empty())
            .collect();
        if !skips.is_empty()
            && tier_draw(rng) < LEVEL_SKIP_WEIGHT
            && let Some((cosmetic, places)) = rng.pick(&skips)
            && let Some(card) = pick_card(places, &holdings.owned, rng)
        {
            return CosmeticSlotGrant::Cosmetic {
                cosmetic_id: cosmetic.id.clone(),
                cosmetic_rarity: tier,
                card_id: Some(card.to_string()),
                card_granted: !holdings.owns(card),
                below: levels_below(droppable, cosmetic)
                    .into_iter()
                    .filter(|below| !holdings.holds(card, below))
                    .map(|below| below.id.clone())
                    .collect(),
            };
        }
        let open: Vec<&Cosmetic> = droppable
            .iter()
            .filter(|cosmetic| cosmetic.rarity == tier)
            .filter(|cosmetic| is_open(cosmetic, droppable, pool, holdings))
            .collect();
        let Some(cosmetic) = rng.pick(&open) else {
            continue;
        };
        let card_id = pick_card(
            &placements(cosmetic, droppable, pool, holdings),
            &holdings.owned,
            rng,
        )
        .map(str::to_string);
        let card_granted = card_id.as_deref().is_some_and(|card| !holdings.owns(card));
        return CosmeticSlotGrant::Cosmetic {
            cosmetic_id: cosmetic.id.clone(),
            cosmetic_rarity: tier,
            card_id,
            card_granted,
            below: Vec::new(),
        };
    }
    CosmeticSlotGrant::Bars
}

/// The whole opening (R1306003, R1339002). Slot by slot, its draws in this order and no other: the slot's
/// tier, then its cosmetic's pick and, for a per-card one, its card's, each only when there is something to
/// pick. A slot's tier is a tiered roll on `COSMETIC_TIER_WEIGHTS`, the one at `PACK_FLOORED_SLOT` floored at
/// `COSMETIC_PACK_FLOOR_RARITY`, and falls no lower than that floor while anything there or above is open
/// (R1339000, R1306001). Ownership moves slot by slot, so a grant earlier in the pack is owned later in it
/// (R1306000).
pub fn roll_cosmetic_pack(
    pool: &[PoolCard],
    holdings: &CosmeticHoldings,
    registry: &[Cosmetic],
    seed: &str,
) -> CosmeticOpening {
    let droppable = cosmetic_pack_cosmetics(registry);
    let mut rng = Rng::new(seed, 0);
    let mut holdings = holdings.clone();
    let mut slots = Vec::with_capacity(COSMETIC_PACK_SLOTS);
    for at in 0..COSMETIC_PACK_SLOTS {
        let floor = (at == PACK_FLOORED_SLOT).then_some(COSMETIC_PACK_FLOOR_RARITY);
        let rarity = cosmetic_tier(floor, &mut rng);
        let grant = slot_grant(
            rarity,
            floor.unwrap_or(CosmeticRarity::Common),
            pool,
            &droppable,
            &holdings,
            &mut rng,
        );
        if let CosmeticSlotGrant::Cosmetic {
            cosmetic_id,
            card_id,
            card_granted,
            below,
            ..
        } = &grant
        {
            match card_id {
                Some(card_id) => {
                    for cosmetic_id in below.iter().chain([cosmetic_id]) {
                        holdings
                            .card_cosmetics
                            .insert((card_id.clone(), cosmetic_id.clone()));
                    }
                    if *card_granted {
                        *holdings.owned.entry(card_id.clone()).or_insert(0) += 1;
                    }
                }
                None => {
                    holdings.account_cosmetics.insert(cosmetic_id.clone());
                }
            }
        }
        slots.push(CosmeticSlot { rarity, grant });
    }
    CosmeticOpening {
        slots,
        draws: rng.cursor(),
    }
}

/// R10042000: one slot's chance of each kind an account wears or plays rather than a card: a hero, an emote, a
/// profile picture and a profile frame. The chance left is every other cosmetic's, or nothing's.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KindOdds {
    pub hero: f64,
    pub emote: f64,
    pub picture: f64,
    pub frame: f64,
}

/// What one tier holds for a slot that tries it: whether an out-of-order level is open there, and how many of its
/// cosmetics are open in order, all of them and of each of [`KindOdds`]' kinds.
#[derive(Default)]
struct TierOpen {
    skips: bool,
    open: u32,
    hero: u32,
    emote: u32,
    picture: u32,
    frame: u32,
}

/// R10042000: the chance [`slot_grant`] gives each kind on `holdings` as they are, for an ordinary slot and for the
/// floored one, worked out from the same tables, fallback order, skip draw and uniform pick rather than sampled.
pub fn kind_odds(
    pool: &[PoolCard],
    holdings: &CosmeticHoldings,
    registry: &[Cosmetic],
) -> (KindOdds, KindOdds) {
    let droppable = cosmetic_pack_cosmetics(registry);
    let tiers = CosmeticRarity::ALL.map(|tier| {
        let mut at = TierOpen::default();
        for cosmetic in droppable.iter().filter(|cosmetic| cosmetic.rarity == tier) {
            at.skips |= cosmetic.level.is_some()
                && open_places(cosmetic, &droppable, pool, holdings, false)
                    .next()
                    .is_some();
            if !is_open(cosmetic, &droppable, pool, holdings) {
                continue;
            }
            at.open += 1;
            match cosmetic.kind {
                CosmeticKind::Portrait => at.hero += 1,
                CosmeticKind::Emote => at.emote += 1,
                CosmeticKind::ProfilePicture => at.picture += 1,
                CosmeticKind::ProfileFrame => at.frame += 1,
                _ => {}
            }
        }
        at
    });
    let odds = |floor: Option<CosmeticRarity>| {
        let TierOdds {
            common,
            rare,
            epic,
            legendary,
            mythic,
        } = cosmetic_odds(floor);
        let mut odds = KindOdds::default();
        for (rolled, chance) in CosmeticRarity::ALL
            .into_iter()
            .zip([common, rare, epic, legendary, mythic])
        {
            let mut reached = chance;
            for tier in rolled.floored_fallback_order(floor.unwrap_or(CosmeticRarity::Common)) {
                let Some(at) = tiers.get(usize::from(tier.tier())) else {
                    continue;
                };
                if at.skips {
                    reached *= 1.0 - f64::from(LEVEL_SKIP_WEIGHT) / f64::from(TIER_WEIGHT_TOTAL);
                }
                if at.open > 0 {
                    let share = |count: u32| reached * f64::from(count) / f64::from(at.open);
                    odds.hero += share(at.hero);
                    odds.emote += share(at.emote);
                    odds.picture += share(at.picture);
                    odds.frame += share(at.frame);
                    break;
                }
            }
        }
        odds
    };
    (odds(None), odds(Some(COSMETIC_PACK_FLOOR_RARITY)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cosmetics::CosmeticRarity::{Common, Epic, Legendary, Mythic, Rare};
    use crate::cosmetics::{CardCosmetic, registry, shipped_defs};
    use crate::economy::roll::{PackKind, pack_pool};
    use crate::economy::test_support::{foil, four_foils};
    use crate::economy::tiers::RATE_TOLERANCE;
    use jackioh_engine::wire::PrintedRarity;

    const DRAWS: usize = 20_000;

    fn card(id: &str, rarity: PrintedRarity) -> PoolCard {
        PoolCard {
            id: id.to_owned(),
            rarity,
        }
    }

    fn cosmetic(id: &str, kind: CosmeticKind, rarity: CosmeticRarity) -> Cosmetic {
        Cosmetic {
            id: id.to_owned(),
            kind,
            name: id.to_owned(),
            rarity,
            default: false,
            starter: false,
            chase: rarity.is_chase(),
            jlorious: false,
            track: None,
            track_level: None,
            card: None,
            offer: Vec::new(),
            level: None,
        }
    }

    fn table(id: &str, rarity: CosmeticRarity) -> Cosmetic {
        cosmetic(id, CosmeticKind::Table, rarity)
    }

    fn full_art(id: &str, rarity: CosmeticRarity, card_id: &str) -> Cosmetic {
        Cosmetic {
            card: Some(card_id.to_owned()),
            ..cosmetic(id, CosmeticKind::FullArt, rarity)
        }
    }

    fn pool_of(count: usize) -> Vec<PoolCard> {
        (0..count)
            .map(|at| {
                card(
                    &format!("card-{at}"),
                    *PrintedRarity::ALL.get(at % 5).unwrap_or(&PrintedRarity::Common),
                )
            })
            .collect()
    }

    fn owning(ids: &[&str]) -> IndexMap<String, i64> {
        ids.iter()
            .map(|id| ((*id).to_owned(), i64::from(MAX_COPIES)))
            .collect()
    }

    fn wearing(card_id: &str, cosmetics: &[&str]) -> CosmeticHoldings {
        CosmeticHoldings::of(
            IndexMap::new(),
            &OwnedCosmetics {
                cards: cosmetics
                    .iter()
                    .map(|cosmetic_id| CardCosmetic {
                        card_id: card_id.to_owned(),
                        cosmetic_id: (*cosmetic_id).to_owned(),
                    })
                    .collect(),
                account: Vec::new(),
            },
        )
    }

    fn named(grant: &CosmeticSlotGrant) -> Option<&str> {
        match grant {
            CosmeticSlotGrant::Cosmetic { cosmetic_id, .. } => Some(cosmetic_id),
            CosmeticSlotGrant::Bars => None,
        }
    }

    fn assert_lands_on(counts: [usize; 5], draws: usize, odds: TierOdds, what: &str) {
        let chances = [odds.common, odds.rare, odds.epic, odds.legendary, odds.mythic];
        for (tier, (count, chance)) in counts.into_iter().zip(chances).enumerate() {
            let share = count as f64 / draws as f64;
            assert!(
                (share - chance).abs() <= RATE_TOLERANCE,
                "{what}: tier {tier}'s share {share} outside tolerance of {chance}"
            );
        }
    }

    #[test]
    fn r1339000_r1306000_every_slot_rolls_the_cosmetic_table_the_first_floored_at_epic() {
        let pool = pool_of(10);
        let openings = DRAWS / COSMETIC_PACK_SLOTS;
        let mut floored = [0_usize; 5];
        let mut others = [0_usize; 5];
        for seed in 0..openings {
            let opening = roll_cosmetic_pack(
                &pool,
                &CosmeticHoldings::default(),
                &[],
                &format!("r1339000-{seed}"),
            );
            assert_eq!(opening.slots.len(), COSMETIC_PACK_SLOTS);
            assert_eq!(opening.draws as usize, COSMETIC_PACK_SLOTS);
            for (at, slot) in opening.slots.iter().enumerate() {
                assert_eq!(slot.grant, CosmeticSlotGrant::Bars);
                let tier = usize::from(slot.rarity.tier());
                if at == PACK_FLOORED_SLOT {
                    assert!(slot.rarity >= COSMETIC_PACK_FLOOR_RARITY, "{slot:?}");
                    floored[tier] += 1;
                } else {
                    others[tier] += 1;
                }
            }
        }
        assert_lands_on(
            floored,
            openings,
            cosmetic_odds(Some(COSMETIC_PACK_FLOOR_RARITY)),
            "the floored slot",
        );
        assert_lands_on(
            others,
            openings * (COSMETIC_PACK_SLOTS - 1),
            cosmetic_odds(None),
            "the other slots",
        );
    }

    #[test]
    fn r1339002_a_cosmetic_pack_draws_one_tier_per_slot_first() {
        let pool = pool_of(40);
        let mut registry = four_foils();
        registry.push(table("table-drop", CosmeticRarity::Rare));
        for seed in 0..50 {
            let seed = format!("r1339002-{seed}");
            let opening = roll_cosmetic_pack(&pool, &CosmeticHoldings::default(), &registry, &seed);
            let mut cursor = 0;
            for (at, slot) in opening.slots.iter().enumerate() {
                let floor = (at == PACK_FLOORED_SLOT).then_some(COSMETIC_PACK_FLOOR_RARITY);
                assert_eq!(
                    slot.rarity,
                    cosmetic_tier(floor, &mut Rng::new(&seed, cursor)),
                    "{seed}, slot {at}"
                );
                cursor += match &slot.grant {
                    CosmeticSlotGrant::Bars => 1,
                    CosmeticSlotGrant::Cosmetic { card_id: None, .. } => 2,
                    CosmeticSlotGrant::Cosmetic { card_id: Some(_), .. } => 3,
                };
            }
            assert_eq!(opening.draws, cursor, "{seed}");
        }
    }

    #[test]
    fn r1306000_common_cosmetics_drop_from_a_cosmetic_pack() {
        let pool = pool_of(40);
        let registry = four_foils();
        let mut common = 0;
        for seed in 0..200 {
            let opening = roll_cosmetic_pack(
                &pool,
                &CosmeticHoldings::default(),
                &registry,
                &format!("r1306000-{seed}"),
            );
            assert_eq!(opening.slots.len(), COSMETIC_PACK_SLOTS);
            let floored = &opening.slots[PACK_FLOORED_SLOT];
            assert!(floored.rarity >= COSMETIC_PACK_FLOOR_RARITY, "{floored:?}");
            for (at, slot) in opening.slots.iter().enumerate() {
                let CosmeticSlotGrant::Cosmetic { cosmetic_rarity, .. } = &slot.grant else {
                    panic!("an open registry spends no slot: {slot:?}");
                };
                if at == PACK_FLOORED_SLOT {
                    assert!(*cosmetic_rarity >= COSMETIC_PACK_FLOOR_RARITY, "{slot:?}");
                }
                if *cosmetic_rarity == Common {
                    common += 1;
                }
            }
        }
        assert!(common > 0, "no Common cosmetic in 200 openings");
    }

    #[test]
    fn r1306000_a_pack_drops_account_cosmetics_but_no_default_or_starter() {
        let default = Cosmetic {
            default: true,
            ..table("table-default", CosmeticRarity::Common)
        };
        let starter = Cosmetic {
            starter: true,
            ..foil("foil-starter", CosmeticRarity::Rare)
        };
        let registry = [
            default,
            starter,
            table("table-drop", CosmeticRarity::Common),
            foil("foil-drop", CosmeticRarity::Common),
            full_art("full-art-drop", CosmeticRarity::Epic, "card-1"),
        ];
        let ids: Vec<String> = cosmetic_pack_cosmetics(&registry)
            .into_iter()
            .map(|entry| entry.id)
            .collect();
        // R2725000: a full art is retired, so no pack drops one.
        assert_eq!(ids, ["table-drop", "foil-drop"]);

        let only_table = [table("table-drop", CosmeticRarity::Common)];
        let opening = roll_cosmetic_pack(
            &pool_of(10),
            &CosmeticHoldings::default(),
            &only_table,
            "r1306000",
        );
        let drops: Vec<&CosmeticSlotGrant> = opening.slots.iter().map(|slot| &slot.grant).collect();
        assert_eq!(
            drops[0],
            &CosmeticSlotGrant::Cosmetic {
                cosmetic_id: "table-drop".to_owned(),
                cosmetic_rarity: Common,
                card_id: None,
                card_granted: false,
                below: Vec::new(),
            }
        );
        assert!(drops[1..].iter().all(|grant| **grant == CosmeticSlotGrant::Bars));
    }

    #[test]
    fn r1306000_a_cosmetic_for_an_unowned_card_grants_it() {
        let pool = pool_of(10);
        let droppable = [full_art("full-art-3", CosmeticRarity::Epic, "card-3")];
        let mut rng = Rng::new("r1306000", 0);
        let unowned = slot_grant(
            Epic,
            Epic,
            &pool,
            &droppable,
            &CosmeticHoldings::default(),
            &mut rng,
        );
        assert_eq!(
            unowned,
            CosmeticSlotGrant::Cosmetic {
                cosmetic_id: "full-art-3".to_owned(),
                cosmetic_rarity: Epic,
                card_id: Some("card-3".to_owned()),
                card_granted: true,
                below: Vec::new(),
            }
        );
        let holdings = CosmeticHoldings {
            owned: owning(&["card-3"]),
            ..CosmeticHoldings::default()
        };
        let owned = slot_grant(Epic, Epic, &pool, &droppable, &holdings, &mut rng);
        assert_eq!(
            owned,
            CosmeticSlotGrant::Cosmetic {
                cosmetic_id: "full-art-3".to_owned(),
                cosmetic_rarity: Epic,
                card_id: Some("card-3".to_owned()),
                card_granted: false,
                below: Vec::new(),
            }
        );
        let stray = [full_art("full-art-x", CosmeticRarity::Epic, "not-a-card")];
        assert_eq!(
            slot_grant(Epic, Epic, &pool, &stray, &CosmeticHoldings::default(), &mut rng),
            CosmeticSlotGrant::Bars
        );
    }

    #[test]
    fn r1306000_ownership_moves_slot_by_slot() {
        let pool = [card("c", PrintedRarity::Epic)];
        let registry = [
            foil("foil-a", CosmeticRarity::Epic),
            foil("foil-b", CosmeticRarity::Epic),
        ];
        let opening = roll_cosmetic_pack(&pool, &CosmeticHoldings::default(), &registry, "r1306000");
        let grants: Vec<&CosmeticSlotGrant> = opening.slots.iter().map(|slot| &slot.grant).collect();
        let cosmetics: Vec<&str> = grants.iter().filter_map(|grant| named(grant)).collect();
        assert_eq!(cosmetics.len(), COSMETIC_PACK_SLOTS.min(2));
        assert_eq!(cosmetics.iter().collect::<BTreeSet<_>>().len(), cosmetics.len());
        for (at, grant) in grants.iter().enumerate() {
            match grant {
                CosmeticSlotGrant::Cosmetic { card_granted, .. } => assert_eq!(*card_granted, at == 0),
                CosmeticSlotGrant::Bars => assert!(at >= 2),
            }
        }
    }

    #[test]
    fn r1306000_the_card_leans_toward_owned_cards() {
        let owned = owning(&["owned"]);
        let places = ["owned", "new"];
        let mut rng = Rng::new("r1306000-lean", 0);
        let leaned = (0..DRAWS)
            .filter(|_| pick_card(&places, &owned, &mut rng) == Some("owned"))
            .count();
        let share = leaned as f64 / DRAWS as f64;
        let expected = COSMETIC_PACK_CARD_WEIGHTS.owned
            / (COSMETIC_PACK_CARD_WEIGHTS.owned + COSMETIC_PACK_CARD_WEIGHTS.unowned);
        assert!(
            (share - expected).abs() <= RATE_TOLERANCE,
            "owned share {share} outside tolerance of {expected}"
        );
        assert_eq!(rng.cursor() as usize, DRAWS);
        assert_eq!(pick_card(&[], &owned, &mut rng), None);
        assert_eq!(rng.cursor() as usize, DRAWS);
    }

    #[test]
    fn r1306001_a_tier_with_nothing_unowned_falls_below_then_above() {
        let pool = [card("c", PrintedRarity::Common)];
        let foils = four_foils();
        let none = CosmeticHoldings::default();
        let grant = |rolled, droppable: &[Cosmetic], holdings: &CosmeticHoldings| {
            let mut rng = Rng::new("r1306001", 0);
            slot_grant(rolled, Common, &pool, droppable, holdings, &mut rng)
        };
        let tier_of = |grant: &CosmeticSlotGrant| match grant {
            CosmeticSlotGrant::Cosmetic { cosmetic_rarity, .. } => Some(*cosmetic_rarity),
            CosmeticSlotGrant::Bars => None,
        };

        let below_legendary = &foils[..3];
        assert_eq!(tier_of(&grant(Mythic, below_legendary, &none)), Some(Epic));
        assert_eq!(tier_of(&grant(Legendary, below_legendary, &none)), Some(Epic));
        let epic_owned = wearing("c", &["foil-epic"]);
        assert_eq!(tier_of(&grant(Mythic, below_legendary, &epic_owned)), Some(Rare));
        let rare_owned = wearing("c", &["foil-epic", "foil-rare"]);
        assert_eq!(
            tier_of(&grant(Legendary, below_legendary, &rare_owned)),
            Some(Common)
        );
        assert_eq!(tier_of(&grant(Legendary, &foils, &epic_owned)), Some(Legendary));
        assert_eq!(tier_of(&grant(Common, &foils[1..], &none)), Some(Rare));
        assert_eq!(tier_of(&grant(Common, &foils[2..], &rare_owned)), Some(Legendary));

        let mut rng = Rng::new("r1306001", 0);
        let everything = wearing("c", &["foil-common", "foil-rare", "foil-epic", "foil-legendary"]);
        for rolled in CosmeticRarity::ALL {
            assert_eq!(
                slot_grant(rolled, Common, &pool, &foils, &everything, &mut rng),
                CosmeticSlotGrant::Bars
            );
            assert_eq!(
                slot_grant(rolled, Common, &pool, &[], &none, &mut rng),
                CosmeticSlotGrant::Bars
            );
        }
        assert_eq!(rng.cursor(), 0);
    }

    #[test]
    fn r1306001_the_guaranteed_slot_stays_epic_or_better_while_one_is_open() {
        let pool = [card("c", PrintedRarity::Common)];
        let rare_and_legendary = [
            foil("foil-rare", CosmeticRarity::Rare),
            foil("foil-legendary", CosmeticRarity::Legendary),
        ];
        let none = CosmeticHoldings::default();
        let mut rng = Rng::new("r1306001", 0);
        let tier_of = |grant: CosmeticSlotGrant| match grant {
            CosmeticSlotGrant::Cosmetic { cosmetic_rarity, .. } => Some(cosmetic_rarity),
            CosmeticSlotGrant::Bars => None,
        };
        let floor = COSMETIC_PACK_FLOOR_RARITY;
        assert_eq!(
            tier_of(slot_grant(
                Epic,
                floor,
                &pool,
                &rare_and_legendary,
                &none,
                &mut rng
            )),
            Some(Legendary)
        );
        assert_eq!(
            tier_of(slot_grant(
                Epic,
                Common,
                &pool,
                &rare_and_legendary,
                &none,
                &mut rng
            )),
            Some(Rare)
        );
        let only_rare = &rare_and_legendary[..1];
        assert_eq!(
            tier_of(slot_grant(Mythic, floor, &pool, only_rare, &none, &mut rng)),
            Some(Rare)
        );
    }

    #[test]
    fn r1306003_the_same_seed_and_holdings_roll_the_same_opening() {
        let pool = pool_of(40);
        let holdings = CosmeticHoldings {
            owned: owning(&["card-0", "card-1", "card-2"]),
            ..wearing("card-0", &["foil-common"])
        };
        let mut registry = four_foils();
        registry.push(table("table-drop", CosmeticRarity::Rare));
        let first = roll_cosmetic_pack(&pool, &holdings, &registry, "r1306003");
        assert_eq!(first.slots.len(), COSMETIC_PACK_SLOTS);
        assert_eq!(roll_cosmetic_pack(&pool, &holdings, &registry, "r1306003"), first);
        assert_ne!(
            roll_cosmetic_pack(&pool, &holdings, &registry, "r1306003-other"),
            first
        );
        assert!(first.draws as usize >= COSMETIC_PACK_SLOTS);
        assert!(first.draws as usize <= COSMETIC_PACK_SLOTS * 3);
    }

    #[test]
    fn r1306003_the_log_holds_the_result_and_replays_after_the_registry_moves() {
        let pool = pool_of(40);
        let holdings = CosmeticHoldings::default();
        let mut registry = four_foils();
        registry.push(Cosmetic {
            starter: true,
            ..foil("foil-starter", CosmeticRarity::Rare)
        });
        registry.push(table("table-drop", CosmeticRarity::Common));
        let opening = roll_cosmetic_pack(&pool, &holdings, &registry, "r1306003");
        let log = CosmeticOpeningLog::of("catalog-v1", &registry, "r1306003", &opening);
        let log: CosmeticOpeningLog =
            serde_json::from_str(&serde_json::to_string(&log).expect("a log")).expect("the log read back");
        assert_eq!(log.catalog, "catalog-v1");
        assert_eq!(log.seed, "r1306003");
        assert_eq!(log.slots, opening.slots);
        assert_eq!(log.draws, opening.draws);
        assert_eq!(log.cosmetics, cosmetic_pack_cosmetics(&registry));
        assert!(log.cosmetics.iter().all(|entry| !entry.starter));
        // The live registry moves on (all starters): the logged entries still replay the opening.
        let moved: Vec<Cosmetic> = registry
            .iter()
            .map(|entry| Cosmetic {
                starter: true,
                ..entry.clone()
            })
            .collect();
        assert_ne!(roll_cosmetic_pack(&pool, &holdings, &moved, &log.seed), opening);
        let replayed = roll_cosmetic_pack(&pool, &holdings, &log.cosmetics, &log.seed);
        assert_eq!(replayed, opening);
    }

    #[test]
    fn r1333000_a_chase_drops_from_a_cosmetic_pack_slot_that_lands_on_its_tier() {
        let registry = [
            foil("foil-epic", CosmeticRarity::Epic),
            foil("foil-legendary", CosmeticRarity::Legendary),
        ];
        assert!(registry[1].chase);
        assert_eq!(cosmetic_pack_cosmetics(&registry), registry);

        let pool = pool_of(10);
        let none = CosmeticHoldings::default();
        let mut rng = Rng::new("r1333000", 0);
        for (rolled, dropped) in [
            (Legendary, "foil-legendary"),
            (Mythic, "foil-legendary"),
            (Epic, "foil-epic"),
        ] {
            let grant = slot_grant(rolled, Common, &pool, &registry, &none, &mut rng);
            assert_eq!(named(&grant), Some(dropped), "{rolled}");
        }

        let pool = pool_of(40);
        let mut chases = 0;
        for seed in 0..200 {
            let opening = roll_cosmetic_pack(&pool, &none, &registry, &format!("r1333000-{seed}"));
            for slot in &opening.slots {
                if named(&slot.grant) == Some("foil-legendary") {
                    assert!(slot.rarity.is_chase(), "{slot:?}");
                    chases += 1;
                }
            }
        }
        assert!(chases > 0, "no chase in 200 openings");
    }

    #[test]
    fn r2715000_an_epic_slot_drops_a_card_s_animated_art() {
        // A card's still Epic full art held and its Animated art, an Epic too, not: the Epic slot drops the
        // Animated art on its card. R2725000: both are retired, so the shipped pool lists neither.
        let droppable = [
            full_art("full-art-a", CosmeticRarity::Epic, "card-1"),
            full_art("animated-a", CosmeticRarity::Epic, "card-1"),
        ];
        assert!(cosmetic_pack_cosmetics(&droppable).is_empty());
        let pool = pool_of(10);
        let holdings = CosmeticHoldings {
            owned: owning(&["card-1"]),
            ..wearing("card-1", &["full-art-a"])
        };
        let mut rng = Rng::new("r2715000", 0);
        assert_eq!(
            slot_grant(Epic, Epic, &pool, &droppable, &holdings, &mut rng),
            CosmeticSlotGrant::Cosmetic {
                cosmetic_id: "animated-a".to_owned(),
                cosmetic_rarity: Epic,
                card_id: Some("card-1".to_owned()),
                card_granted: false,
                below: Vec::new(),
            }
        );
        let both = CosmeticHoldings {
            owned: owning(&["card-1"]),
            ..wearing("card-1", &["full-art-a", "animated-a"])
        };
        assert_eq!(
            slot_grant(Epic, Epic, &pool, &droppable, &both, &mut rng),
            CosmeticSlotGrant::Bars
        );
    }

    #[test]
    fn r2725001_a_pack_places_a_version_on_an_offered_card() {
        use crate::cosmetics::{VERSION_FULL_ART_ID, registry};
        let droppable: Vec<Cosmetic> = cosmetic_pack_cosmetics(registry())
            .into_iter()
            .filter(|cosmetic| cosmetic.id == VERSION_FULL_ART_ID)
            .collect();
        assert_eq!(droppable.len(), 1);
        let pool = [
            PoolCard {
                id: "core-002".to_owned(),
                rarity: PrintedRarity::Common,
            },
            PoolCard {
                id: "classicplus-012".to_owned(),
                rarity: PrintedRarity::Legendary,
            },
        ];
        let holdings = CosmeticHoldings {
            owned: owning(&["core-002", "classicplus-012"]),
            ..CosmeticHoldings::default()
        };
        for seed in ["r2725001-a", "r2725001-b", "r2725001-c"] {
            let mut rng = Rng::new(seed, 0);
            assert_eq!(
                slot_grant(Legendary, Legendary, &pool, &droppable, &holdings, &mut rng),
                CosmeticSlotGrant::Cosmetic {
                    cosmetic_id: VERSION_FULL_ART_ID.to_owned(),
                    cosmetic_rarity: Legendary,
                    card_id: Some("classicplus-012".to_owned()),
                    card_granted: false,
                    below: Vec::new(),
                }
            );
        }
        // R2725002: its retired still Epic full art owns the version there, so nothing is left to place.
        let legacy = CosmeticHoldings {
            owned: owning(&["core-002", "classicplus-012"]),
            ..wearing("classicplus-012", &["full-art-the-mother-pancake"])
        };
        let mut rng = Rng::new("r2725001-d", 0);
        assert_eq!(
            slot_grant(Legendary, Legendary, &pool, &droppable, &legacy, &mut rng),
            CosmeticSlotGrant::Bars
        );
    }

    #[test]
    fn r3015003_a_slot_places_the_next_level_or_a_skip_with_its_levels_below() {
        use crate::cosmetics::LevelAdds;
        use crate::economy::test_support::level;
        let ids = [
            "version-a",
            "version-a-full-art",
            "version-a-animated",
            "version-a-signed",
        ];
        let droppable = vec![
            level(ids[0], "a", 1, LevelAdds::Art, Rare),
            level(ids[1], "a", 2, LevelAdds::FullArt, Epic),
            level(ids[2], "a", 3, LevelAdds::Animated, Legendary),
            level(ids[3], "a", 4, LevelAdds::Signed, Mythic),
        ];
        let pool = vec![card("core-022", PrintedRarity::Epic)];
        let holding = |held: &[&str]| CosmeticHoldings {
            owned: owning(&["core-022"]),
            ..wearing("core-022", held)
        };
        let grant = |id: &str, rarity: CosmeticRarity, below: &[&str]| CosmeticSlotGrant::Cosmetic {
            cosmetic_id: id.to_owned(),
            cosmetic_rarity: rarity,
            card_id: Some("core-022".to_owned()),
            card_granted: false,
            below: below.iter().map(|id| (*id).to_owned()).collect(),
        };
        for seed in 0..100 {
            let mut rng = Rng::new("r3015003-slot", seed);
            assert_eq!(
                slot_grant(Epic, Common, &pool, &droppable, &holding(&ids[..1]), &mut rng),
                grant(ids[1], Epic, &[]),
                "{seed}"
            );
        }
        // Nothing held: a Mythic slot finds only levels past the next until it falls to the art; a skip hit
        // places that level and every level below it, the misses fall to the art.
        let (mut skips, mut in_order) = (0, 0);
        for seed in 0..2000 {
            let mut rng = Rng::new("r3015003-slot", seed);
            let placed = slot_grant(Mythic, Common, &pool, &droppable, &holding(&[]), &mut rng);
            if placed == grant(ids[0], Rare, &[]) {
                in_order += 1;
                continue;
            }
            let at = ids
                .iter()
                .position(|id| named(&placed) == Some(*id))
                .unwrap_or_else(|| panic!("{placed:?}"));
            assert_eq!(placed, grant(ids[at], droppable[at].rarity, &ids[..at]), "{seed}");
            skips += 1;
        }
        assert!(
            skips > 0 && in_order > skips,
            "{skips} skips, {in_order} in order"
        );
        let placed = (0..2000)
            .map(|seed| {
                let mut rng = Rng::new("r3015003-slot", seed);
                slot_grant(Mythic, Mythic, &pool, &droppable, &holding(&ids[..2]), &mut rng)
            })
            .find(|placed| named(placed) == Some(ids[3]));
        assert_eq!(placed, Some(grant(ids[3], Mythic, &ids[2..3])));
    }

    /// R3015003: the skip draw is one integer below TIER_WEIGHT_TOTAL, and a slot skips below
    /// LEVEL_SKIP_WEIGHT, never at it: with nothing held, a Mythic slot whose first draw is one under it
    /// places the signed level.
    #[test]
    fn r3015003_a_slot_skips_below_the_skip_weight_and_not_at_it() {
        use crate::cosmetics::LevelAdds;
        use crate::economy::test_support::level;
        let signed = "version-a-signed";
        let droppable = vec![
            level("version-a", "a", 1, LevelAdds::Art, Rare),
            level("version-a-full-art", "a", 2, LevelAdds::FullArt, Epic),
            level("version-a-animated", "a", 3, LevelAdds::Animated, Legendary),
            level(signed, "a", 4, LevelAdds::Signed, Mythic),
        ];
        let pool = vec![card("core-022", PrintedRarity::Epic)];
        let nothing = CosmeticHoldings {
            owned: owning(&["core-022"]),
            ..wearing("core-022", &[])
        };
        let drawing = |wanted: u32| {
            (0..100_000)
                .find(|seed| tier_draw(&mut Rng::new("r3015003-edge", *seed)) == wanted)
                .unwrap_or_else(|| panic!("no seed draws {wanted} first"))
        };
        let placed = |seed: u32| {
            let mut rng = Rng::new("r3015003-edge", seed);
            slot_grant(Mythic, Common, &pool, &droppable, &nothing, &mut rng)
        };
        assert_eq!(named(&placed(drawing(LEVEL_SKIP_WEIGHT - 1))), Some(signed));
        assert_ne!(named(&placed(drawing(LEVEL_SKIP_WEIGHT))), Some(signed));
    }

    #[test]
    fn r3343000_a_slot_never_places_a_default_look_and_places_the_level_above_it_in_order() {
        use crate::cosmetics::{VERSION_FULL_ART_ANIMATED_ID, VERSION_FULL_ART_ID, registry};
        let droppable = cosmetic_pack_cosmetics(registry());
        let by_id = |id: &str| {
            droppable
                .iter()
                .find(|cosmetic| cosmetic.id == id)
                .unwrap_or_else(|| panic!("{id} drops"))
        };
        let nothing = CosmeticHoldings::default();
        assert!(nothing.holds("core-100", by_id(VERSION_FULL_ART_ID)));
        assert!(!nothing.holds("core-002", by_id(VERSION_FULL_ART_ID)));
        let pool = [card("core-100", PrintedRarity::Mythic)];
        assert!(placements(by_id(VERSION_FULL_ART_ID), &droppable, &pool, &nothing).is_empty());
        let animated = by_id(VERSION_FULL_ART_ANIMATED_ID);
        assert_eq!(placements(animated, &droppable, &pool, &nothing), ["core-100"]);
        assert!(skip_placements(animated, &droppable, &pool, &nothing).is_empty());
    }

    #[test]
    fn r3343000_r1306003_an_opening_logged_before_a_default_look_replays_with_it_unowned() {
        use crate::cosmetics::{VERSION_FULL_ART_ID, registry};
        let before: Vec<Cosmetic> = cosmetic_pack_cosmetics(registry())
            .into_iter()
            .map(|mut cosmetic| {
                if let Some(level) = cosmetic.level.as_mut() {
                    level.default_on.clear();
                }
                cosmetic
            })
            .collect();
        let full_art = before
            .iter()
            .find(|cosmetic| cosmetic.id == VERSION_FULL_ART_ID)
            .expect("Full art drops");
        let nothing = CosmeticHoldings::default();
        assert!(!nothing.holds("core-100", full_art));
        let pool = [card("core-100", PrintedRarity::Mythic)];
        assert_eq!(placements(full_art, &before, &pool, &nothing), ["core-100"]);
        let grants_full_art = |opening: &CosmeticOpening| {
            opening.slots.iter().any(|slot| match &slot.grant {
                CosmeticSlotGrant::Cosmetic {
                    cosmetic_id, below, ..
                } => cosmetic_id == VERSION_FULL_ART_ID || below.iter().any(|id| id == VERSION_FULL_ART_ID),
                CosmeticSlotGrant::Bars => false,
            })
        };
        let (seed, opening) = (0..400)
            .map(|seed| format!("r3343000-{seed}"))
            .map(|seed| {
                let opening = roll_cosmetic_pack(&pool, &nothing, &before, &seed);
                (seed, opening)
            })
            .find(|(_, opening)| grants_full_art(opening))
            .expect("an opening grants Full art on Ceaseless Void");
        let log = CosmeticOpeningLog::of("catalog-before-3343", &before, &seed, &opening);
        let json = serde_json::to_string(&log).expect("a log");
        assert!(!json.contains("defaultOn"), "{json}");
        let log: CosmeticOpeningLog = serde_json::from_str(&json).expect("the log read back");
        assert_eq!(
            roll_cosmetic_pack(&pool, &nothing, &log.cosmetics, &log.seed),
            opening
        );
        assert!(!grants_full_art(&roll_cosmetic_pack(
            &pool,
            &nothing,
            registry(),
            &seed
        )));
    }

    /// Which of [`KindOdds`]' kinds a slot granted: a hero, an emote, a picture or a frame, in that order.
    fn new_kind(grant: &CosmeticSlotGrant) -> Option<usize> {
        let id = named(grant)?;
        let kind = registry().iter().find(|cosmetic| cosmetic.id == id)?.kind;
        [
            CosmeticKind::Portrait,
            CosmeticKind::Emote,
            CosmeticKind::ProfilePicture,
            CosmeticKind::ProfileFrame,
        ]
        .iter()
        .position(|each| *each == kind)
    }

    /// A new account, one that opened `packs` packs, and one that owns every Epic account cosmetic, so its floored
    /// slot leans on the fallback order.
    fn accounts(pool: &[PoolCard], packs: usize) -> Vec<(&'static str, CosmeticHoldings)> {
        let mut played = CosmeticHoldings::default();
        for pack in 0..packs {
            for slot in
                roll_cosmetic_pack(pool, &played, registry(), &format!("r10042000-played-{pack}")).slots
            {
                if let CosmeticSlotGrant::Cosmetic {
                    cosmetic_id,
                    card_id,
                    below,
                    ..
                } = slot.grant
                {
                    match card_id {
                        Some(card) => {
                            for id in below.into_iter().chain([cosmetic_id]) {
                                played.card_cosmetics.insert((card.clone(), id));
                            }
                            played.owned.insert(card, i64::from(MAX_COPIES));
                        }
                        None => {
                            played.account_cosmetics.insert(cosmetic_id);
                        }
                    }
                }
            }
        }
        let epics = CosmeticHoldings {
            account_cosmetics: registry()
                .iter()
                .filter(|cosmetic| !cosmetic.kind.is_per_card() && cosmetic.rarity == Epic)
                .map(|cosmetic| cosmetic.id.clone())
                .collect(),
            ..CosmeticHoldings::default()
        };
        vec![
            ("a new account", CosmeticHoldings::default()),
            ("some packs in", played),
            ("every Epic account cosmetic", epics),
        ]
    }

    #[test]
    fn r10042000_the_kind_odds_match_the_roll() {
        const SLOTS: usize = 4_000;
        // The shipped registry on a few cards: the odds and the roll read the pool alike, and a handful is quick.
        let pool: Vec<PoolCard> = pack_pool(shipped_defs(), PackKind::Global)
            .into_iter()
            .step_by(250)
            .collect();
        let droppable = cosmetic_pack_cosmetics(registry());
        for (who, holdings) in accounts(&pool, 6) {
            let (slot, floored) = kind_odds(&pool, &holdings, registry());
            for (floor, odds) in [(None, slot), (Some(COSMETIC_PACK_FLOOR_RARITY), floored)] {
                let mut landed = [0_u32; 4];
                let mut rng = Rng::new(&format!("r10042000-{who}-{floor:?}"), 0);
                for _ in 0..SLOTS {
                    let rolled = cosmetic_tier(floor, &mut rng);
                    let grant = slot_grant(
                        rolled,
                        floor.unwrap_or(Common),
                        &pool,
                        &droppable,
                        &holdings,
                        &mut rng,
                    );
                    if let Some(count) = new_kind(&grant).and_then(|at| landed.get_mut(at)) {
                        *count += 1;
                    }
                }
                for (count, chance) in
                    landed
                        .into_iter()
                        .zip([odds.hero, odds.emote, odds.picture, odds.frame])
                {
                    let share = f64::from(count) / SLOTS as f64;
                    assert!(
                        (share - chance).abs() <= 1.5 * RATE_TOLERANCE,
                        "{who}, floor {floor:?}: landed {share}, the odds say {chance} ({odds:?})"
                    );
                }
            }
        }
        let every = CosmeticHoldings {
            account_cosmetics: registry().iter().map(|cosmetic| cosmetic.id.clone()).collect(),
            ..CosmeticHoldings::default()
        };
        let none = (KindOdds::default(), KindOdds::default());
        assert_eq!(
            kind_odds(&pool, &every, registry()),
            none,
            "nothing of a kind left to win"
        );
    }

    /// The new kinds take no share of their own: a new account's packs hold one more often than not. Run with
    /// `--nocapture` for the shares.
    #[test]
    fn r10042000_most_packs_hold_a_new_kind() {
        const PACKS: usize = 600;
        let pool: Vec<PoolCard> = pack_pool(shipped_defs(), PackKind::Global)
            .into_iter()
            .step_by(100)
            .collect();
        for (who, holdings) in accounts(&pool, 30).into_iter().take(2) {
            let mut any = 0_usize;
            let mut each = [0_usize; 4];
            for pack in 0..PACKS {
                let opening =
                    roll_cosmetic_pack(&pool, &holdings, registry(), &format!("r10042000-{who}-{pack}"));
                let kinds: BTreeSet<usize> = opening
                    .slots
                    .iter()
                    .filter_map(|slot| new_kind(&slot.grant))
                    .collect();
                any += usize::from(!kinds.is_empty());
                for kind in kinds {
                    if let Some(count) = each.get_mut(kind) {
                        *count += 1;
                    }
                }
            }
            let percent = |count: usize| 100.0 * count as f64 / PACKS as f64;
            println!(
                "{who}: a new kind in {:.0}% of packs; a hero {:.0}%, an emote {:.0}%, a picture {:.0}%, a frame {:.0}%",
                percent(any),
                percent(each[0]),
                percent(each[1]),
                percent(each[2]),
                percent(each[3]),
            );
            assert!(percent(any) > 50.0, "{who}: {}%", percent(any));
        }
    }
}
