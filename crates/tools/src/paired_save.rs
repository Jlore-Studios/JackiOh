//! R4607000, R4319000: `--save` and `--extend` for the screens whose builds each play a deal once in a run
//! of their own (`gate --duos`, `jlards-sim`). One run cannot see which deals the change decided, so
//! `--extend` names the other build's save file: both runs count the same pairs and stop at the same deal.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::sync::Mutex;

use anyhow::{Context, Result, anyhow, bail};
use rayon::prelude::*;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::arena::{SCREEN_MIN_DECIDED, decided_of};
use crate::fork_screen::{
    SaveHeader, append_save_line, check_header, create_save, parse_save_lines, plan_missing, split_save,
};

/// One finished game, as its screen's compare reads it.
pub(crate) trait SavedGame: Serialize + DeserializeOwned + Send {
    fn seed(&self) -> &str;
    /// The score the compare gives it, so a pair's edge here is the compare's.
    fn score(&self) -> f64;
    /// What a second play of it must repeat.
    fn identity(&self) -> String;
}

/// A save file's line: the game and its number in the run, from 1.
#[derive(Serialize, Deserialize)]
struct Line<G> {
    number: i32,
    game: G,
}

pub(crate) struct PairedScreen<'a> {
    pub(crate) save: &'a Path,
    /// What the file must have been started with; `games` counts deals of `matchups` games each.
    pub(crate) header: SaveHeader,
    /// The other build's save file, with `--extend`.
    pub(crate) other: Option<&'a Path>,
    pub(crate) matchups: i32,
}

/// A finished run: its games in order, and how many of them this call played.
#[derive(Debug)]
pub(crate) struct PairedRun<G> {
    pub(crate) games: Vec<G>,
    pub(crate) played: usize,
}

type Games<G> = BTreeMap<i32, Line<G>>;

/// Plays the games the save file is missing through `play`, which takes a game's number. An error when
/// the next step is the other build's, so that no half of an undecided screen is printed as a result.
pub(crate) fn play_saved<G: SavedGame>(
    screen: &PairedScreen<'_>,
    play: &(dyn Fn(i32) -> Result<G> + Sync),
) -> Result<PairedRun<G>> {
    if screen.header.games < 1 {
        bail!("arena: a saved run plays at least 1 game");
    }
    let mut games: Games<G> = if screen.save.exists() {
        let (header, lines) = split_save(screen.save)?;
        check_header(&header, &screen.header, screen.save)?;
        let (games, torn) = parse_save_lines(screen.save, &lines, |line: &Line<G>| line.number)?;
        if torn {
            drop_torn_line(screen.save, &header, &lines)?;
        }
        games
    } else {
        create_save(screen.save, &screen.header)?;
        BTreeMap::new()
    };
    let mut played = 0;
    let mut checked = false;
    while let Some(deals) = next_target(screen, &games)? {
        if !checked {
            check_identity(screen, &games, play)?;
            checked = true;
        }
        let missing: Vec<i32> = (1..=deals * screen.matchups)
            .filter(|number| !games.contains_key(number))
            .collect();
        let append = Mutex::new(());
        let fresh: Vec<Line<G>> = missing
            .par_iter()
            .map(|&number| {
                let line = Line {
                    number,
                    game: play(number)?,
                };
                let _guard = append
                    .lock()
                    .map_err(|_| anyhow!("arena: save: the save writer is poisoned"))?;
                append_save_line(screen.save, &line)?;
                // Read back as a resume reads it, so a cut run and an uncut one print the same digits.
                Ok(serde_json::from_str(&serde_json::to_string(&line)?)?)
            })
            .collect::<Result<_>>()?;
        played += fresh.len();
        games.extend(fresh.into_iter().map(|line| (line.number, line)));
    }
    Ok(PairedRun {
        games: games.into_values().map(|line| line.game).collect(),
        played,
    })
}

/// Rewrites the file without its last line, the others as they were written: a float read and written again
/// can change its last digit, and the run prints what it reads.
fn drop_torn_line(path: &Path, header: &SaveHeader, lines: &[String]) -> Result<()> {
    let mut kept = serde_json::to_string(header)?;
    kept.push('\n');
    for line in &lines[..lines.len() - 1] {
        kept.push_str(line);
        kept.push('\n');
    }
    std::fs::write(path, kept).with_context(|| format!("arena: cannot write {}", path.display()))
}

/// The deals to play up to next, or `None` when the run is finished.
fn next_target<G: SavedGame>(screen: &PairedScreen<'_>, games: &Games<G>) -> Result<Option<i32>> {
    let other = match screen.other {
        Some(path) => read_other::<G>(screen, path)?,
        None => BTreeMap::new(),
    };
    let mut awaited = None;
    let target = plan_missing(
        |deal| holds(games, deal, screen.matchups),
        |deals| {
            if screen.other.is_some() && !(1..=deals).all(|deal| holds(&other, deal, screen.matchups)) {
                awaited = Some(deals);
                // Any count at the floor stops the walk here; `awaited` says it is not a finish.
                return SCREEN_MIN_DECIDED;
            }
            decided_pairs(games, &other, deals * screen.matchups)
        },
        screen.other.is_some(),
        screen.header.games,
        screen.matchups,
    );
    if let (None, Some(deals), Some(other)) = (target, awaited, screen.other) {
        bail!(
            "arena: save {} holds its first {} games and {} does not yet: run the other build up to there, \
             then this command again (R4319000)",
            screen.save.display(),
            deals * screen.matchups,
            other.display()
        );
    }
    Ok(target)
}

fn holds<G>(games: &Games<G>, deal: i32, matchups: i32) -> bool {
    ((deal - 1) * matchups + 1..=deal * matchups).all(|number| games.contains_key(&number))
}

/// R4319000: the deals of the first `upto` games the two builds scored differently, paired on their seeds.
fn decided_pairs<G: SavedGame>(games: &Games<G>, other: &Games<G>, upto: i32) -> usize {
    let scores: HashMap<&str, f64> = other
        .range(..=upto)
        .map(|(_, line)| (line.game.seed(), line.game.score()))
        .collect();
    let edges: Vec<f64> = games
        .range(..=upto)
        .filter_map(|(_, line)| Some(line.game.score() - scores.get(line.game.seed())?))
        .collect();
    decided_of(&edges).0
}

/// The other build's games: none before its first run. Its header must be this run's but for what two
/// builds may differ in: the agents, the search budget and the catalog.
fn read_other<G: SavedGame>(screen: &PairedScreen<'_>, path: &Path) -> Result<Games<G>> {
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    if path.canonicalize()? == screen.save.canonicalize()? {
        bail!("arena: --extend names the other build's save file, not this run's own --save");
    }
    let (header, lines) = split_save(path)?;
    let expected = SaveHeader {
        budget: header.budget,
        catalog: header.catalog.clone(),
        a_label: header.a_label.clone(),
        b_label: header.b_label.clone(),
        ..screen.header.clone()
    };
    check_header(&header, &expected, path)?;
    Ok(parse_save_lines(path, &lines, |line: &Line<G>| line.number)?.0)
}

/// R10836000: the game numbers a save file already holds, so a timed screen can tell the games
/// it played now (whose wall time it measured) from the resumed ones (whose it did not). A file that
/// does not exist holds none.
pub(crate) fn saved_numbers(path: &Path) -> Result<BTreeSet<i32>> {
    use crate::fork_screen::{parse_save_lines, split_save};
    if !path.exists() {
        return Ok(BTreeSet::new());
    }
    let (_, lines) = split_save(path)?;
    let (games, _) = parse_save_lines(path, &lines, |line: &Line<serde_json::Value>| line.number)?;
    Ok(games.keys().copied().collect())
}

/// R4607000: plays each matchup's first saved game again and refuses the file when one differs, which
/// catches a rebuilt binary of another AI behind the same flags.
fn check_identity<G: SavedGame>(
    screen: &PairedScreen<'_>,
    games: &Games<G>,
    play: &(dyn Fn(i32) -> Result<G> + Sync),
) -> Result<()> {
    for matchup in 0..screen.matchups {
        let first = games
            .values()
            .find(|line| (line.number - 1) % screen.matchups == matchup);
        let Some(saved) = first else { continue };
        let again = play(saved.number)?.identity();
        if again != saved.game.identity() {
            bail!(
                "arena: save {}: game {} plays as {again}, not the saved {}",
                screen.save.display(),
                saved.number,
                saved.game.identity()
            );
        }
    }
    Ok(())
}

/// A save file path of a test's own, in a directory removed when it drops.
#[cfg(test)]
pub(crate) struct TestSaves(std::path::PathBuf);

#[cfg(test)]
impl TestSaves {
    pub(crate) fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("jackioh-paired-save-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the test directory is made");
        Self(dir)
    }

    pub(crate) fn path(&self, file: &str) -> std::path::PathBuf {
        self.0.join(file)
    }

    /// Cuts `file` down to its header and its `games` lowest-numbered lines, as a killed run leaves it, with
    /// the next line torn when `torn`. By number, since a run writes its games in the order they finish.
    pub(crate) fn cut(&self, file: &str, games: usize, torn: bool) {
        let text = std::fs::read_to_string(self.path(file)).expect("the save reads");
        let mut lines: Vec<&str> = text.lines().collect();
        lines[1..].sort_by_key(|line| {
            let line: serde_json::Value = serde_json::from_str(line).expect("a saved game parses");
            line["number"].as_i64().expect("a saved game has its number")
        });
        let mut kept = lines[..=games].join("\n");
        kept.push('\n');
        if torn {
            kept.push_str(&lines[games + 1][..lines[games + 1].len() / 2]);
        }
        std::fs::write(self.path(file), kept).expect("the cut save writes");
    }
}

#[cfg(test)]
impl Drop for TestSaves {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::TestSaves;

    /// A cut on the file's own order left out game 1 whenever it finished late (#10792's red run).
    #[test]
    fn test_saves_cut_keeps_the_lowest_numbered_games_whatever_order_they_finished_in() {
        let saves = TestSaves::new("cut-order");
        let line = |number: i32| format!("{{\"number\":{number}}}\n");
        let written = ["{\"header\":1}\n".to_owned(), line(10), line(3), line(1), line(2)].concat();
        for (torn, tail) in [(false, ""), (true, "{\"numb")] {
            std::fs::write(saves.path("run.save"), &written).expect("the save writes");
            saves.cut("run.save", 2, torn);
            let cut = std::fs::read_to_string(saves.path("run.save")).expect("the save reads");
            assert_eq!(cut, format!("{{\"header\":1}}\n{}{}{tail}", line(1), line(2)));
        }
    }
}
