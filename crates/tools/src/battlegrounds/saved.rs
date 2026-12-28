//! A run's games on disk, so that runs can be added (`battlegrounds add`): the options and content they were played with
//! on the first line, then a game a line. The games are kept rather than the report, whose averages do not add.

use std::path::Path;

use anyhow::{Context, bail};
use jackioh_run::battlegrounds::BgContent;
use serde::{Deserialize, Serialize};

use super::{Game, SimArgs};

#[derive(Serialize, Deserialize)]
struct Header {
    args: SimArgs,
    content: BgContent,
}

pub type Played = Vec<Result<Game, String>>;

pub struct Saved {
    /// The file, for what is said of it.
    name: String,
    args: SimArgs,
    content: BgContent,
    played: Played,
}

pub fn lines(args: &SimArgs, content: &BgContent, played: &Played) -> anyhow::Result<String> {
    let header = Header {
        args: args.clone(),
        content: content.clone(),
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
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {name}"))?;
    parse(&name, &text)
}

pub fn parse(name: &str, text: &str) -> anyhow::Result<Saved> {
    let mut lines = text.lines();
    let header: Header = serde_json::from_str(lines.next().unwrap_or_default())
        .with_context(|| format!("{name} does not start as a run this build saved with --save"))?;
    let played: Played = lines
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()
        .with_context(|| format!("{name} holds a game this build cannot read"))?;
    if played.len() != header.args.games as usize {
        bail!("{name} holds {} of its {} games", played.len(), header.args.games);
    }
    Ok(Saved {
        name: name.to_string(),
        args: header.args,
        content: header.content,
        played,
    })
}

/// `args` without what tells one run from another of the same kind.
fn kind(args: &SimArgs) -> SimArgs {
    SimArgs {
        games: 0,
        from: 0,
        seed: String::new(),
        ..args.clone()
    }
}

/// The runs as one, its games in the same order whatever the files'.
pub fn join(mut runs: Vec<Saved>) -> anyhow::Result<(SimArgs, BgContent, Played)> {
    runs.sort_by(|a, b| (&a.args.seed, a.args.from).cmp(&(&b.args.seed, b.args.from)));
    for pair in runs.windows(2) {
        let [one, two] = pair else { continue };
        if kind(&one.args) != kind(&two.args) {
            bail!("{} and {} were played with other options", one.name, two.name);
        }
        if one.content != two.content {
            bail!("{} and {} were played on other content", one.name, two.name);
        }
        if one.args.seed == two.args.seed && two.args.from - one.args.from < one.args.games {
            bail!(
                "{} and {} both hold game {}-{}",
                one.name,
                two.name,
                two.args.seed,
                two.args.from
            );
        }
    }
    let mut runs = runs.into_iter();
    let first = runs.next().context("no run to add")?;
    let mut played = first.played;
    played.extend(runs.flat_map(|run| run.played));
    Ok((first.args, first.content, played))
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
