//! What the Shop sells by name for Jlore (SPEC §14.6; #10042), pure: a cosmetic's price, the featured section at a
//! time and the hero bundles. The registry, what the account owns and the clock come in as arguments; the server
//! spends, grants and refuses (`crates/server/src/economy/shop.rs`).
//!
//! - [`price_of`] is the one gate on what may be sold (R10042001): the featured pools, a bundle and both buy routes
//!   ask it, so a cosmetic it refuses is sold nowhere.
//! - [`featured_at`] (R10042001): one item for each of [`FEATURED_SLOTS`], a pure function of the registry and the
//!   time, so every account sees the same and no table or job holds it.
//! - [`BUNDLES`] and [`quote`] (R10042002): a hero with the picture, frame and emotes that match, each piece at
//!   `BUNDLE_PRICE_PERCENT` of its price, an owned one costing nothing.

use std::collections::BTreeSet;

use jackioh_engine::rng::Rng;
use serde::{Deserialize, Serialize};

use crate::config::{BUNDLE_PRICE_PERCENT, COSMETIC_PRICES_JLORE, FEATURED_PERIOD_DAYS, MS_PER_DAY};
use crate::cosmetics::{Cosmetic, CosmeticKind, CosmeticRarity};

const PERCENT: i64 = 100;
const FEATURED_PERIOD_MS: i64 = FEATURED_PERIOD_DAYS * MS_PER_DAY;

/// The featured section's places, each with the kinds its item is one of.
pub const FEATURED_SLOTS: [&[CosmeticKind]; 5] = [
    &[CosmeticKind::Portrait],
    &[CosmeticKind::Emote],
    &[CosmeticKind::ProfilePicture],
    &[CosmeticKind::ProfileFrame],
    &[CosmeticKind::Table, CosmeticKind::Field, CosmeticKind::CardBack],
];

/// R10042001: the Jlore `cosmetic` costs by name, or `None` when it is never sold: a per-card one, a default or a
/// starter (every account owns it), a retired one, and one only earning gives (`Cosmetic::earned_only`: reaching
/// Jlorious, the Fleet track, the Puzzle Hall of Fame).
pub fn price_of(cosmetic: &Cosmetic) -> Option<i64> {
    if cosmetic.kind.is_per_card()
        || cosmetic.default
        || cosmetic.starter
        || cosmetic.is_retired()
        || cosmetic.earned_only()
    {
        return None;
    }
    match cosmetic.rarity {
        CosmeticRarity::Common | CosmeticRarity::Rare => None,
        CosmeticRarity::Epic => Some(COSMETIC_PRICES_JLORE.epic),
        CosmeticRarity::Legendary => Some(COSMETIC_PRICES_JLORE.legendary),
        CosmeticRarity::Mythic => Some(COSMETIC_PRICES_JLORE.mythic),
    }
}

/// One cosmetic on sale by name, and its price.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ForSale {
    pub cosmetic_id: String,
    pub price: i64,
}

/// The featured section at a time: its items in [`FEATURED_SLOTS`]' order and how long they still stand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Featured {
    pub items: Vec<ForSale>,
    pub ends_in_ms: i64,
}

/// R10042001: a slot's pool in the order lap `lap` shows it, one a period, so each comes round before any repeats.
/// A lap that would open on the item the one before it closed on trades its first two.
fn lap_order(pool: &[ForSale], slot: usize, lap: i64) -> Vec<ForSale> {
    let dealt = |lap: i64| Rng::new(&format!("featured:{slot}:{lap}"), 0).shuffle(pool);
    let mut order = dealt(lap);
    // The trade never moves the last of three or more, so the lap before's last is its deal's last.
    if order.len() > 2 && order.first() == dealt(lap - 1).last() {
        order.swap(0, 1);
    }
    order
}

/// R10042001: what the featured section sells at `now_ms`. Every item changes at once, at UTC midnight each
/// `FEATURED_PERIOD_DAYS`. A slot nothing in `registry` fills is left out.
pub fn featured_at(registry: &[Cosmetic], now_ms: i64) -> Featured {
    let period = now_ms.div_euclid(FEATURED_PERIOD_MS);
    let items = FEATURED_SLOTS
        .iter()
        .enumerate()
        .filter_map(|(slot, kinds)| {
            let pool: Vec<ForSale> = registry
                .iter()
                .filter(|cosmetic| kinds.contains(&cosmetic.kind))
                .filter_map(|cosmetic| {
                    price_of(cosmetic).map(|price| ForSale {
                        cosmetic_id: cosmetic.id.clone(),
                        price,
                    })
                })
                .collect();
            let size = i64::try_from(pool.len()).ok().filter(|size| *size > 0)?;
            let at = usize::try_from(period.rem_euclid(size)).ok()?;
            lap_order(&pool, slot, period.div_euclid(size))
                .into_iter()
                .nth(at)
        })
        .collect();
    Featured {
        items,
        ends_in_ms: FEATURED_PERIOD_MS - now_ms.rem_euclid(FEATURED_PERIOD_MS),
    }
}

/// A hero bundle: its id, which a purchase's ledger rows keep, and its cosmetics, the hero first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bundle {
    pub id: &'static str,
    pub pieces: &'static [&'static str],
}

/// R10042002: every bundle, always on sale: a hero, a picture, a frame and one or two emotes.
pub const BUNDLES: [Bundle; 6] = [
    Bundle {
        id: "bundle-gary",
        pieces: &[
            "portrait-gary",
            "picture-dice",
            "frame-ink",
            "emote-gary-wink",
            "emote-dice",
        ],
    },
    Bundle {
        id: "bundle-shredder",
        pieces: &[
            "portrait-shredder",
            "picture-drone",
            "frame-circuit",
            "emote-shredder-beep",
        ],
    },
    Bundle {
        id: "bundle-felinors",
        pieces: &[
            "portrait-felinors",
            "picture-felinor",
            "frame-paws",
            "emote-felinors-purr",
        ],
    },
    Bundle {
        id: "bundle-zephrys",
        pieces: &[
            "portrait-zephrys",
            "picture-crystal",
            "frame-orbit",
            "emote-treasure",
        ],
    },
    Bundle {
        id: "bundle-wagtoggle",
        pieces: &[
            "portrait-wagtoggle",
            "picture-crown",
            "frame-embers",
            "emote-wagtoggle-roar",
        ],
    },
    Bundle {
        id: "bundle-yile",
        pieces: &[
            "portrait-yile",
            "picture-paperclip",
            "frame-circuit",
            "emote-yilegpt-think",
        ],
    },
];

/// One piece of a bundle for one account: what it adds to the price while unowned.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BundlePiece {
    pub cosmetic_id: String,
    pub price: i64,
    pub owned: bool,
}

/// What a bundle costs one account.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BundleQuote {
    pub bundle_id: String,
    pub pieces: Vec<BundlePiece>,
    /// The unowned pieces' prices summed; 0 for a bundle owned in full, which is not for sale.
    pub price: i64,
    /// What those same pieces cost by name.
    pub apart: i64,
}

impl BundleQuote {
    /// The pieces a purchase grants, those the account lacks: none for a bundle owned in full.
    pub fn missing(&self) -> impl Iterator<Item = &BundlePiece> {
        self.pieces.iter().filter(|piece| !piece.owned)
    }
}

/// R10042002: `bundle` for an account owning `owned` (its account cosmetics), or `None` when `registry` lacks a
/// piece or never sells one ([`price_of`]), so a bundle holding an earned-only cosmetic is not for sale at all.
pub fn quote(registry: &[Cosmetic], bundle: &Bundle, owned: &BTreeSet<String>) -> Option<BundleQuote> {
    let mut quote = BundleQuote {
        bundle_id: bundle.id.to_owned(),
        pieces: Vec::with_capacity(bundle.pieces.len()),
        price: 0,
        apart: 0,
    };
    for id in bundle.pieces {
        let by_name = registry
            .iter()
            .find(|cosmetic| cosmetic.id == *id)
            .and_then(price_of)?;
        let piece = BundlePiece {
            cosmetic_id: (*id).to_owned(),
            price: by_name * BUNDLE_PRICE_PERCENT / PERCENT,
            owned: owned.contains(*id),
        };
        if !piece.owned {
            quote.price += piece.price;
            quote.apart += by_name;
        }
        quote.pieces.push(piece);
    }
    Some(quote)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cosmetics::{CosmeticTrack, registry};

    /// Long enough for every slot to end a lap: more periods than any pool has items.
    const PERIODS: i64 = 120;

    fn entry(id: &str) -> &'static Cosmetic {
        registry()
            .iter()
            .find(|cosmetic| cosmetic.id == id)
            .unwrap_or_else(|| panic!("no cosmetic is named {id}"))
    }

    fn at_period(period: i64) -> Vec<String> {
        featured_at(registry(), period * FEATURED_PERIOD_MS)
            .items
            .into_iter()
            .map(|item| item.cosmetic_id)
            .collect()
    }

    #[test]
    fn r10042001_no_earned_only_cosmetic_is_sold_or_bundled() {
        let mut tracks = BTreeSet::new();
        let mut sold = 0;
        for cosmetic in registry() {
            let barred = cosmetic.jlorious
                || cosmetic.track.is_some()
                || cosmetic.default
                || cosmetic.starter
                || cosmetic.kind.is_per_card();
            assert_eq!(price_of(cosmetic).is_none(), barred, "{}", cosmetic.id);
            sold += usize::from(!barred);
            if cosmetic.jlorious {
                tracks.insert("jlorious");
            }
            match cosmetic.track {
                Some(CosmeticTrack::Fleet) => tracks.insert("fleet"),
                Some(CosmeticTrack::HallOfFame) => tracks.insert("hall of fame"),
                None => false,
            };
        }
        assert_eq!(
            tracks.len(),
            3,
            "the registry has each earned-only sort: {tracks:?}"
        );
        assert!(sold > 0);

        for period in 0..PERIODS {
            for id in at_period(period) {
                assert!(!entry(&id).earned_only(), "{id} was featured");
            }
        }
        let nothing = BTreeSet::new();
        for bundle in &BUNDLES {
            assert!(
                quote(registry(), bundle, &nothing).is_some(),
                "{} sells",
                bundle.id
            );
            for id in bundle.pieces {
                assert!(!entry(id).earned_only(), "{id} is in {}", bundle.id);
            }
        }
        for pieces in [
            &["portrait-gary", "table-stinkyscape"],
            &["portrait-gary", "card-back-qed"],
            &["portrait-gary", "card-back-jlorious"],
            &["portrait-gary", "portrait-vanilla"],
            &["portrait-gary", "no-such-cosmetic"],
        ] as [&'static [&'static str]; 5]
        {
            let doctored = Bundle {
                id: "bundle-doctored",
                pieces,
            };
            assert_eq!(quote(registry(), &doctored, &nothing), None, "{pieces:?}");
        }
    }

    #[test]
    fn r10042001_everyone_sees_the_same_items_until_the_period_ends() {
        for period in [0, 1, 10_409] {
            let start = period * FEATURED_PERIOD_MS;
            let first = featured_at(registry(), start);
            assert_eq!(first.ends_in_ms, FEATURED_PERIOD_MS);
            assert_eq!(first.items.len(), FEATURED_SLOTS.len());
            for (item, kinds) in first.items.iter().zip(FEATURED_SLOTS) {
                let cosmetic = entry(&item.cosmetic_id);
                assert!(kinds.contains(&cosmetic.kind), "{item:?}");
                assert_eq!(Some(item.price), price_of(cosmetic));
            }
            let last = featured_at(registry(), start + FEATURED_PERIOD_MS - 1);
            assert_eq!((last.items, last.ends_in_ms), (first.items.clone(), 1));
            let next = featured_at(registry(), start + FEATURED_PERIOD_MS);
            for (was, is) in first.items.iter().zip(&next.items) {
                assert_ne!(was, is, "every item changes");
            }
            assert_eq!((start + first.ends_in_ms) % MS_PER_DAY, 0, "at UTC midnight");
        }
        assert_eq!(featured_at(&[], 0).items, Vec::new());
    }

    #[test]
    fn r10042001_every_sellable_item_is_featured_once_a_lap() {
        for (slot, kinds) in FEATURED_SLOTS.iter().enumerate() {
            let pool: BTreeSet<String> = registry()
                .iter()
                .filter(|cosmetic| kinds.contains(&cosmetic.kind) && price_of(cosmetic).is_some())
                .map(|cosmetic| cosmetic.id.clone())
                .collect();
            let size = i64::try_from(pool.len()).expect("a pool's size");
            let mut before: Option<String> = None;
            for lap in 0..4 {
                let shown: Vec<String> = (lap * size..(lap + 1) * size)
                    .filter_map(|period| at_period(period).into_iter().nth(slot))
                    .collect();
                assert_eq!(shown.len(), pool.len());
                assert_eq!(
                    shown.iter().cloned().collect::<BTreeSet<_>>(),
                    pool,
                    "slot {slot}, lap {lap}"
                );
                assert_ne!(
                    shown.first().cloned(),
                    before,
                    "slot {slot}, lap {lap} repeats across the laps"
                );
                before = shown.last().cloned();
            }
        }
    }

    #[test]
    fn r10042002_a_bundle_costs_less_than_the_pieces_left() {
        for bundle in &BUNDLES {
            let ids: BTreeSet<&str> = bundle.pieces.iter().copied().collect();
            assert_eq!(
                ids.len(),
                bundle.pieces.len(),
                "{} names a piece twice",
                bundle.id
            );
            let kinds: Vec<CosmeticKind> = bundle.pieces.iter().map(|id| entry(id).kind).collect();
            assert_eq!(
                kinds.get(..3),
                Some(
                    [
                        CosmeticKind::Portrait,
                        CosmeticKind::ProfilePicture,
                        CosmeticKind::ProfileFrame
                    ]
                    .as_slice()
                ),
                "{}",
                bundle.id
            );
            assert!(
                kinds.len() > 3 && kinds.iter().skip(3).all(|kind| *kind == CosmeticKind::Emote),
                "{}",
                bundle.id
            );
            for subset in 0..1_u32 << bundle.pieces.len() {
                let owned: BTreeSet<String> = bundle
                    .pieces
                    .iter()
                    .enumerate()
                    .filter(|(at, _)| subset & (1 << at) != 0)
                    .map(|(_, id)| (*id).to_owned())
                    .collect();
                let quoted = quote(registry(), bundle, &owned).expect("a bundle for sale");
                let apart: i64 = bundle
                    .pieces
                    .iter()
                    .filter(|id| !owned.contains(**id))
                    .filter_map(|id| price_of(entry(id)))
                    .sum();
                assert_eq!(quoted.apart, apart);
                assert_eq!(quoted.missing().count(), bundle.pieces.len() - owned.len());
                assert_eq!(
                    quoted.price,
                    quoted.missing().map(|piece| piece.price).sum::<i64>()
                );
                if owned.len() == bundle.pieces.len() {
                    assert_eq!(quoted.price, 0, "owned in full");
                } else {
                    assert!(quoted.price < apart, "{}: {quoted:?}", bundle.id);
                }
            }
        }
        let ids: BTreeSet<&str> = BUNDLES.iter().map(|bundle| bundle.id).collect();
        assert_eq!(ids.len(), BUNDLES.len());
    }
}
