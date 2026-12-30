//! A run's games on disk, so that runs can be added (`battlegrounds add`): the options and content they were played with
//! on the first line, then a game a line. The games are kept rather than the report, whose averages do not add.
//!
//! Two runs are on the same content when nothing a shop or a fight reads differs (R9956000): the content, its words
//! too, since the bots read them, and the code, which `rules` tells by a few fixed games played on it.

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use anyhow::{Context, bail};
use jackioh_run::battlegrounds::BgContent;
use serde::{Deserialize, Serialize};

use super::{Game, Gift, SimArgs, play_all};

/// The lobbies `rules` plays of each kind.
const PROBE_GAMES: u32 = 12;

#[derive(Serialize, Deserialize)]
pub struct Header {
    pub args: SimArgs,
    content: BgContent,
    rules: String,
}

impl Header {
    /// What `path` starts with, its games left unread.
    pub fn read(path: &Path) -> anyhow::Result<Header> {
        let name = path.display().to_string();
        let file = File::open(path).with_context(|| format!("reading {name}"))?;
        let mut line = String::new();
        BufReader::new(file).read_line(&mut line)?;
        header(&name, &line)
    }

    /// One name for all a fight and a shop read.
    pub fn mark(&self) -> String {
        let content = serde_json::to_string(&self.content).unwrap_or_default();
        hash(&format!("{content}{}", self.rules))
    }
}

fn header(name: &str, line: &str) -> anyhow::Result<Header> {
    serde_json::from_str(line)
        .with_context(|| format!("{name} does not start as a run this build saved with --save"))
}

/// FNV-1a, 64 bits.
fn hash(text: &str) -> String {
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

/// A few games of each kind on `content`, as a hash: it moves when a card's script, a rule or a bot does, which the
/// content does not say.
pub fn rules(content: &BgContent) -> anyhow::Result<String> {
    probed(content, PROBE_GAMES)
}

/// The games `probed` hashes, as text: the coverage sets a game keeps are left out, so the mark
/// does not move when what a shop showed changes (R9956000 counts only what a fight and a shop
/// read).
fn probe_text(content: &BgContent, of_each: u32) -> anyhow::Result<String> {
    let mut games = String::new();
    for gift in [None, Some(Gift::Unit), Some(Gift::Backrow), Some(Gift::Spell)] {
        let args = SimArgs {
            games: of_each,
            seed: "probe".into(),
            deal: gift.is_none(),
            gift,
            quick: true,
            ..SimArgs::default()
        };
        let mut played = play_all(&args, content);
        for game in played.iter_mut().flatten() {
            game.shown.clear();
            game.bought.clear();
            // The fold flag is per-run proof, not content: clearing it keeps the probe
            // hash (and the content mark) exactly as saves without the flag hash.
            game.folded = false;
        }
        games.push_str(&serde_json::to_string(&played)?);
    }
    Ok(games)
}

fn probed(content: &BgContent, of_each: u32) -> anyhow::Result<String> {
    Ok(hash(&probe_text(content, of_each)?))
}

pub type Played = Vec<Result<Game, String>>;

pub struct Saved {
    /// The file, for what is said of it.
    name: String,
    header: Header,
    played: Played,
}

pub fn lines(args: &SimArgs, content: &BgContent, rules: String, played: &Played) -> anyhow::Result<String> {
    let header = Header {
        args: args.clone(),
        content: content.clone(),
        rules,
    };
    let mut lines = serde_json::to_string(&header)?;
    for game in played {
        lines.push('\n');
        lines.push_str(&serde_json::to_string(game)?);
    }
    lines.push('\n');
    Ok(lines)
}

pub fn read(path: &Path) -> anyhow::Result<Saved> {
    let name = path.display().to_string();
    let file = File::open(path).with_context(|| format!("reading {name}"))?;
    parse(&name, BufReader::new(file))
}

/// A line at a time: two weeks of games are gigabytes.
pub fn parse(name: &str, from: impl BufRead) -> anyhow::Result<Saved> {
    let mut lines = from.lines();
    let header = header(name, &lines.next().transpose()?.unwrap_or_default())?;
    let played: Played = lines
        .map(|line| Ok(serde_json::from_str(&line?)?))
        .collect::<anyhow::Result<_>>()
        .with_context(|| format!("{name} holds a game this build cannot read"))?;
    if played.len() != header.args.games as usize {
        bail!("{name} holds {} of its {} games", played.len(), header.args.games);
    }
    Ok(Saved {
        name: name.to_string(),
        header,
        played,
    })
}

/// `args` without what tells one run from another of the same kind. `quick` changes no game,
/// only whether each one folds, so it stays out of the kind and old headers without it still add.
pub fn kind(args: &SimArgs) -> SimArgs {
    SimArgs {
        games: 0,
        from: 0,
        seed: String::new(),
        quick: false,
        ..args.clone()
    }
}

/// The runs as one, its games in the same order whatever the files'.
pub fn join(mut runs: Vec<Saved>) -> anyhow::Result<(SimArgs, BgContent, Played)> {
    runs.sort_by(|a, b| {
        (&a.header.args.seed, a.header.args.from).cmp(&(&b.header.args.seed, b.header.args.from))
    });
    for pair in runs.windows(2) {
        let [one, two] = pair else { continue };
        let [first, second] = [&one.header.args, &two.header.args];
        if kind(first) != kind(second) {
            bail!("{} and {} were played with other options", one.name, two.name);
        }
        if one.header.mark() != two.header.mark() {
            bail!("{} and {} were played on other content", one.name, two.name);
        }
        if first.seed == second.seed && second.from - first.from < first.games {
            bail!(
                "{} and {} both hold game {}-{}",
                one.name,
                two.name,
                second.seed,
                second.from
            );
        }
    }
    let mut runs = runs.into_iter();
    let first = runs.next().context("no run to add")?;
    let mut played = first.played;
    played.extend(runs.flat_map(|run| run.played));
    Ok((first.header.args, first.header.content, played))
}

/// An `f64` as its bits: read as a decimal it may come back a bit off.
pub mod bits {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(value: &f64, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_u64(value.to_bits())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<f64, D::Error> {
        u64::deserialize(from).map(f64::from_bits)
    }
}

#[cfg(test)]
mod tests {
    use jackioh_run::battlegrounds::bg_content;

    use super::*;

    fn mark(content: &BgContent, rules: &str) -> String {
        let header = Header {
            args: SimArgs::default(),
            content: content.clone(),
            rules: rules.into(),
        };
        header.mark()
    }

    #[test]
    fn r9956000_a_mark_moves_with_a_number_a_word_or_a_rule() {
        jackioh_cards::register_all();
        let content = bg_content();
        let mut words = content.clone();
        words
            .units
            .values_mut()
            .for_each(|unit| unit.text = "Other".into());
        let mut numbers = content.clone();
        numbers.units.values_mut().for_each(|unit| unit.health += 1);
        assert_eq!(mark(&content, "a"), mark(&content.clone(), "a"));
        assert_ne!(mark(&content, "a"), mark(&words, "a"));
        assert_ne!(mark(&content, "a"), mark(&numbers, "a"));
        assert_ne!(mark(&content, "a"), mark(&content, "b"));
        let rules = |content| probed(content, 1).expect("they serialize");
        assert_eq!(rules(&content), rules(&content));
        assert_ne!(rules(&content), rules(&numbers));
    }

    #[test]
    fn the_probe_leaves_coverage_out() {
        jackioh_cards::register_all();
        let text = probe_text(&bg_content(), 1).expect("they serialize");
        assert!(!text.contains("\"shown\""), "{text}");
        assert!(!text.contains("\"bought\""), "{text}");
    }
}
