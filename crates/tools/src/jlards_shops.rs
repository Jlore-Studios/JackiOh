//! Which Jlards shops hold named cards (#10633), shared by `jlards-sim --cards` and the fuzz's
//! changed-Jlards rotation. A shop is a function of its seed string (`deal::deal_shop` reads only
//! `state.seed`), so asking `create_game` for a seed names exactly what a game of it can hold,
//! without playing it.

use indexmap::{IndexMap, IndexSet};

use jackioh_cards::{CATALOG, register_all};
use jackioh_engine::jlards::JlardsSetup;
use jackioh_engine::jlards::deal::starting_deck;
use jackioh_engine::jlards::pool::{DRAFT_POOL, PROPHET_POOL, RESOURCE_PILES, VALOR_PILES};
use jackioh_engine::testkit::preview_every_set;
use jackioh_engine::{CreateGameOptions, create_game};

/// How many `<seed>:<n>` shops one scan block reads before the picker checks whether the games
/// asked for are filled.
pub(crate) const CARD_SCAN_BLOCK: usize = 400;

/// The `<seed>:<n>` shops a `--cards` run may read for each game asked for. The rarest card is held
/// by about one shop in 43, so this is over twice what filling the run takes.
pub(crate) const CARD_SCAN_PER_GAME: usize = 100;

/// The fewest shops a `--cards` run may read, so a short run still finds a rare card.
pub(crate) const CARD_SCAN_MIN: usize = 16_000;

/// The most `<seed>:<n>` shops a `--cards` run of `games` games reads.
pub(crate) fn card_scan_max(games: usize) -> usize {
    games.saturating_mul(CARD_SCAN_PER_GAME).max(CARD_SCAN_MIN)
}

/// What one Jlards game's shop can hold under `seed`: its piles, the starting deck, and any card no
/// pile sells that one of those names in its `refs` (Cursed Pig, which the witches make). Creating
/// a game is cheap, so this asks `create_game` rather than copying the shop's dealing rules.
pub(crate) fn held_ids_for_seed(seed: &str) -> IndexSet<String> {
    let _preview = preview_every_set();
    register_all();
    held_ids_unguarded(seed)
}

fn held_ids_unguarded(seed: &str) -> IndexSet<String> {
    let state = create_game(&CreateGameOptions {
        seed: seed.to_string(),
        jlards: Some(JlardsSetup::default()),
        ..CreateGameOptions::default()
    });
    let mut held: IndexSet<String> = starting_deck(JlardsSetup::default().complexity)
        .into_iter()
        .collect();
    if let Some(jlards) = &state.jlards {
        held.extend(jlards.piles.iter().map(|pile| pile.def_id.clone()));
    }
    let sold = sold_ids();
    let made: Vec<String> = held
        .iter()
        .filter_map(|id| CATALOG.get(id.as_str()))
        .flat_map(|def| def.refs.iter().flatten())
        .filter(|id| !sold.contains(id.as_str()))
        .cloned()
        .collect();
    held.extend(made);
    held
}

/// Every id a Jlards shop can sell, whatever its set.
pub(crate) fn sold_ids() -> IndexSet<&'static str> {
    RESOURCE_PILES
        .iter()
        .chain(VALOR_PILES)
        .map(|pile| pile.def_id)
        .chain(DRAFT_POOL.iter().copied())
        .chain(PROPHET_POOL.iter().map(|card| card.def_id))
        .collect()
}

/// The seeds of `shops` to play for `ids`, ascending, at most `max_games`. Each pick is the seed
/// holding the most ids not held yet, then the most still short of `deals_per_card` games, then
/// the lowest.
pub(crate) fn rotation_seeds<K: Copy + Ord>(
    shops: &[(K, IndexSet<String>)],
    ids: &[String],
    deals_per_card: usize,
    max_games: usize,
) -> Vec<K> {
    let mut games: IndexMap<&str, usize> = ids.iter().map(|id| (id.as_str(), 0)).collect();
    let mut chosen: Vec<K> = Vec::new();
    while chosen.len() < max_games {
        let holding = |held: &IndexSet<String>, below: usize| {
            games
                .iter()
                .filter(|(id, count)| **count < below && held.contains(**id))
                .count()
        };
        let best = shops
            .iter()
            .filter(|(seed, _)| !chosen.contains(seed))
            .map(|(seed, held)| {
                let short = holding(held, deals_per_card);
                ((holding(held, 1), short, std::cmp::Reverse(*seed)), held)
            })
            .filter(|((_, short, _), _)| *short > 0)
            .max_by_key(|(rank, _)| *rank);
        let Some(((_, _, std::cmp::Reverse(seed)), held)) = best else {
            break;
        };
        chosen.push(seed);
        for (id, count) in &mut games {
            *count += usize::from(held.contains(*id));
        }
    }
    chosen.sort_unstable();
    chosen
}

/// The shops of `count` `<seed>:<n>` games from `start`, in order.
pub(crate) fn shops_in(seed: &str, start: usize, count: usize) -> Vec<(usize, IndexSet<String>)> {
    let _preview = preview_every_set();
    register_all();
    (start..start + count)
        .map(|index| (index, held_ids_unguarded(&format!("{seed}:{index}"))))
        .collect()
}

/// A `--cards` run's shops: the game indices to play and what the search covered.
pub(crate) struct CardSelection {
    /// The indices `n` to play as `<seed>:<n>`, ascending, at most the games asked for.
    pub picked: Vec<usize>,
    /// How many `<seed>:<n>` shops were read.
    pub scanned: usize,
    /// The named ids no scanned shop held.
    pub unheld: Vec<String>,
}

/// The game indices under `seed` whose shops hold a named id, reading at most `max_scanned`
/// shops in `CARD_SCAN_BLOCK` blocks and stopping once the games asked for are filled. Several
/// ids rotate greedily like the fuzz's changed-Jlards rotation, with each id held once before any
/// is held twice, up to the games asked for.
pub(crate) fn select_card_games(
    seed: &str,
    ids: &[String],
    games: usize,
    max_scanned: usize,
) -> CardSelection {
    let mut unique = ids.to_vec();
    unique.sort();
    unique.dedup();
    // Only a shop holding a named id can be picked, so only those are kept.
    let mut holding: Vec<(usize, IndexSet<String>)> = Vec::new();
    let mut scanned = 0;
    while holding.len() < games && scanned < max_scanned {
        let block = CARD_SCAN_BLOCK.min(max_scanned - scanned);
        let shops = shops_in(seed, scanned, block).into_iter();
        holding.extend(shops.filter(|(_, held)| unique.iter().any(|id| held.contains(id))));
        scanned += block;
    }
    let picked = rotation_seeds(&holding, &unique, games, games);
    let unheld = unique
        .into_iter()
        .filter(|id| !holding.iter().any(|(_, held)| held.contains(id)))
        .collect();
    CardSelection {
        picked,
        scanned,
        unheld,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    #[test]
    fn cards_picks_only_holding_seeds_over_first_search_seeds() {
        let shops = shops_in("jlards-shops-test", 0, 64);
        assert_eq!(shops.len(), 64);
        // A fixed pile is held everywhere: the first indices, in order.
        assert_eq!(
            rotation_seeds(&shops, &ids(&["jlorejlards-001"]), 64, 4),
            [0, 1, 2, 3]
        );
        let picked = rotation_seeds(&shops, &ids(&["jlorejlards-001", "jlorejlards-009"]), 64, 4);
        assert_eq!(picked.len(), 4);
        let mut ascending = picked.clone();
        ascending.sort_unstable();
        assert_eq!(picked, ascending, "{picked:?}");
        for index in &picked {
            let held = &shops[*index].1;
            assert!(
                held.contains("jlorejlards-001") || held.contains("jlorejlards-009"),
                "index {index} holds none of the named ids"
            );
        }
        assert!(rotation_seeds(&shops, &ids(&["no-such-card"]), 4, 16).is_empty());
        assert!(rotation_seeds(&shops, &[], 4, 16).is_empty());
        assert!(rotation_seeds(&shops, &ids(&["jlorejlards-001"]), 4, 0).is_empty());
    }
}
