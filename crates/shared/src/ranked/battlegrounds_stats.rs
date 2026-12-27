//! What ranked Battlegrounds games add up to (SPEC §18.14, #9259), pure: which patch a game counts in
//! ([`stats_patch`]), the figures a tally makes ([`BgTally`]), and the two answers a client reads,
//! `GET /api/battlegrounds/stats` ([`BgStatsView`]) and `GET /api/battlegrounds/me/stats` ([`BgMyStatsView`]).

use jackioh_run::battlegrounds::{BgFinish, BgStatKind};
use jackioh_run::config::BG_TOP_PLACES;
use serde::{Deserialize, Serialize};

use crate::config::{BG_BEST_HERO_MIN_GAMES, CARD_STATS_MIN_SAMPLE};

/// R9259003: the patch `version`'s games count in: a micro's is the patch it follows (R3631000's letters).
pub fn stats_patch(version: &str) -> &str {
    version.trim_end_matches(|letter: char| letter.is_ascii_lowercase())
}

/// What orders the patches `stats_patch` names, the oldest first: their numbers.
pub fn patch_order(patch: &str) -> Vec<u32> {
    let numbers = patch.trim_start_matches('v').split('.');
    numbers.map(|number| number.parse().unwrap_or(0)).collect()
}

/// Finished games, added up.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BgTally {
    pub games: i64,
    /// Their places, summed.
    pub places: i64,
    /// Those in `BG_TOP_PLACES`.
    pub top_places: i64,
    pub firsts: i64,
}

impl BgTally {
    pub fn of(place: i32) -> BgTally {
        BgTally {
            games: 1,
            places: i64::from(place),
            top_places: i64::from(place <= BG_TOP_PLACES),
            firsts: i64::from(place == 1),
        }
    }

    pub fn add(&mut self, other: BgTally) {
        self.games += other.games;
        self.places += other.places;
        self.top_places += other.top_places;
        self.firsts += other.firsts;
    }

    /// Its rates once it has `min_games`, and one game at least.
    pub fn figures(&self, min_games: i64) -> BgFigures {
        let of = |part: i64| (self.games >= min_games.max(1)).then(|| part as f64 / self.games as f64);
        BgFigures {
            games: self.games,
            average_place: of(self.places),
            top4_rate: of(self.top_places),
            first_rate: of(self.firsts),
        }
    }
}

/// How many games, and what they came to: no rate from too few of them.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgFigures {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub games: i64,
    pub average_place: Option<f64>,
    /// The share of them in the top 4, 0 to 1.
    pub top4_rate: Option<f64>,
    /// The share of them won, 0 to 1.
    pub first_rate: Option<f64>,
}

/// One hero, card, augment or tribe of a patch.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BgCardTotal {
    pub kind: BgStatKind,
    pub id: String,
    #[serde(flatten)]
    pub tally: BgTally,
    pub offers: i64,
    pub picks: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgStatsRow {
    pub kind: BgStatKind,
    pub id: String,
    #[serde(flatten)]
    pub figures: BgFigures,
    /// How often it was offered, to a hero's or an augment's pick or in the shop. A tribe never is.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub offers: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub picks: i64,
    /// The share of its offers taken, 0 to 1: none until it was offered `BgStatsView::min_games` times.
    pub pick_rate: Option<f64>,
}

impl BgStatsRow {
    pub fn of(total: BgCardTotal) -> BgStatsRow {
        BgStatsRow {
            figures: total.tally.figures(CARD_STATS_MIN_SAMPLE),
            pick_rate: (total.offers >= CARD_STATS_MIN_SAMPLE)
                .then(|| total.picks as f64 / total.offers as f64),
            kind: total.kind,
            id: total.id,
            offers: total.offers,
            picks: total.picks,
        }
    }
}

/// R9259003: whether a patch shows its statistics anew: it has counted `games` more than when it last did.
pub fn publish_due(counted: i64, published: i64, games: i64) -> bool {
    counted - published >= games
}

/// R9259003: what a patch shows next: `live`, but for the rows that gained fewer than `seats` since `shown`, which
/// stay as they were, shown or not.
pub fn publish(shown: &[BgCardTotal], live: Vec<BgCardTotal>, seats: i64) -> Vec<BgCardTotal> {
    live.into_iter()
        .filter_map(|row| {
            let before = shown
                .iter()
                .find(|old| (old.kind, &old.id) == (row.kind, &row.id));
            let gained = row.tally.games - before.map_or(0, |old| old.tally.games);
            if gained >= seats {
                Some(row)
            } else {
                before.cloned()
            }
        })
        .collect()
}

/// `GET /api/battlegrounds/stats?patch=`: people's ranked games on one patch.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgStatsView {
    pub patch: String,
    /// The patches a reader may ask for, newest first.
    pub patches: Vec<String>,
    /// The fewest games a row's rates are given from.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub min_games: i64,
    /// By kind and id, those counted often enough to be shown (`publish`).
    pub rows: Vec<BgStatsRow>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgHeroFigures {
    pub hero: String,
    #[serde(flatten)]
    pub figures: BgFigures,
}

/// R9259004: a person's heroes, best first: by average place once played `BG_BEST_HERO_MIN_GAMES` times, then the
/// others by games.
pub fn best_heroes(heroes: Vec<(String, BgTally)>) -> Vec<BgHeroFigures> {
    let mut heroes: Vec<BgHeroFigures> = heroes
        .into_iter()
        .map(|(hero, tally)| BgHeroFigures {
            hero,
            figures: tally.figures(1),
        })
        .collect();
    let known = |one: &BgHeroFigures| one.figures.games >= BG_BEST_HERO_MIN_GAMES;
    let place = |one: &BgHeroFigures| one.figures.average_place.filter(|_| known(one)).unwrap_or(0.0);
    heroes.sort_by(|a, b| {
        known(b)
            .cmp(&known(a))
            .then_with(|| place(a).total_cmp(&place(b)))
            .then_with(|| b.figures.games.cmp(&a.figures.games))
            .then_with(|| a.hero.cmp(&b.hero))
    });
    heroes
}

/// One ranked game of the reader's.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgHistoryGame {
    pub game_id: String,
    /// Epoch ms.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub ended_at: i64,
    pub patch: String,
    pub place: i32,
    pub hero: Option<String>,
    /// The warband they last fielded, and their augments.
    pub finish: BgFinish,
    /// Their rating as it is shown, before and after.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub rating_before: Option<i64>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub rating_after: Option<i64>,
}

/// `GET /api/battlegrounds/me/stats?after=`: the reader's own ranked games.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgMyStatsView {
    /// Of all of them, whatever page is read.
    pub total: BgFigures,
    /// `best_heroes`.
    pub heroes: Vec<BgHeroFigures>,
    /// A page of them, newest first.
    pub history: Vec<BgHistoryGame>,
    /// `?after=` for the next page; none on the last.
    pub next_after: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tally(places: &[i32]) -> BgTally {
        let mut sum = BgTally::default();
        for place in places {
            sum.add(BgTally::of(*place));
        }
        sum
    }

    #[test]
    fn a_tally_adds_places_up_and_gives_no_rate_from_too_few() {
        let four = tally(&[1, 4, 5, 8]);
        assert_eq!(
            (four.games, four.places, four.top_places, four.firsts),
            (4, 18, 2, 1)
        );
        assert_eq!(
            four.figures(4),
            BgFigures {
                games: 4,
                average_place: Some(4.5),
                top4_rate: Some(0.5),
                first_rate: Some(0.25),
            }
        );
        let few = four.figures(5);
        assert_eq!(
            (few.games, few.average_place, few.top4_rate, few.first_rate),
            (4, None, None, None)
        );
        assert_eq!(
            BgTally::default().figures(0).average_place,
            None,
            "nothing over nothing"
        );
    }

    #[test]
    fn r9259003_a_micros_games_count_in_the_patch_it_follows() {
        for (version, patch) in [
            ("v0.10.1", "v0.10.1"),
            ("v0.10.1d", "v0.10.1"),
            ("v0.5.12ab", "v0.5.12"),
        ] {
            assert_eq!(stats_patch(version), patch);
        }
        let mut patches = ["v0.10.1", "v0.9.12", "v0.10.0", "v1.0.0", "v0.9.2"];
        patches.sort_by_key(|patch| patch_order(patch));
        assert_eq!(patches, ["v0.9.2", "v0.9.12", "v0.10.0", "v0.10.1", "v1.0.0"]);
    }

    #[test]
    fn r9259003_a_row_shows_its_counts_always_and_its_rates_from_enough_games() {
        let row = |games: i64, offers: i64| {
            BgStatsRow::of(BgCardTotal {
                kind: BgStatKind::Unit,
                id: "bg-krul".into(),
                tally: BgTally {
                    games,
                    places: games * 3,
                    top_places: games,
                    firsts: 0,
                },
                offers,
                picks: offers / 2,
            })
        };
        let few = row(CARD_STATS_MIN_SAMPLE - 1, CARD_STATS_MIN_SAMPLE - 1);
        assert_eq!((few.figures.top4_rate, few.pick_rate), (None, None));
        assert_eq!(few.figures.games, CARD_STATS_MIN_SAMPLE - 1);
        let enough = row(CARD_STATS_MIN_SAMPLE, CARD_STATS_MIN_SAMPLE);
        assert_eq!(
            (enough.figures.average_place, enough.pick_rate),
            (Some(3.0), Some(0.5))
        );
        let json = serde_json::to_value(&enough).expect("json");
        assert_eq!(
            (&json["kind"], &json["games"], &json["firstRate"]),
            (&"unit".into(), &20.into(), &0.0.into())
        );
    }

    #[test]
    fn r9259004_one_lucky_game_makes_no_best_hero() {
        let heroes = best_heroes(vec![
            ("lucky".into(), tally(&[1])),
            ("often".into(), tally(&[5, 5, 5, 5])),
            ("steady".into(), tally(&[2, 3, 4])),
            ("twice".into(), tally(&[8, 8])),
        ]);
        let order: Vec<&str> = heroes.iter().map(|one| one.hero.as_str()).collect();
        assert_eq!(order, ["steady", "often", "twice", "lucky"]);
    }

    #[test]
    fn r9259003_a_row_moves_only_with_enough_seats_and_all_of_it_at_once() {
        let row = |id: &str, games: i64, offers: i64| BgCardTotal {
            kind: BgStatKind::Hero,
            id: id.to_string(),
            tally: BgTally {
                games,
                places: 2 * games,
                ..BgTally::default()
            },
            offers,
            picks: games,
        };
        let shown = publish(&[], vec![row("a", 20, 50), row("b", 19, 900)], 20);
        assert_eq!(shown, [row("a", 20, 50)], "never shown until it has enough");
        let live = vec![row("a", 39, 80), row("b", 20, 901)];
        assert_eq!(publish(&shown, live, 20), [row("a", 20, 50), row("b", 20, 901)]);
        assert_eq!(publish(&shown, vec![row("a", 40, 81)], 20), [row("a", 40, 81)]);

        let after = [(0, 0), (24, 0), (25, 0), (49, 25), (50, 25)];
        assert_eq!(
            after.map(|(counted, at)| publish_due(counted, at, 25)),
            [false, false, true, false, true]
        );
    }
}
