//! `jackioh`, the project's command-line tools (SURFACE §12), run as `cargo jackioh <cmd>`, one
//! subcommand per row of §12's table. Exit codes: 0 on success, 1 on a failed check (a `run` that
//! returns `Err`), 2 on bad usage (clap). Output goes to stdout (a fuzz wave's progress lines go to
//! stderr, `seed_watch.rs`); nothing is interactive.

mod agent;
mod arena;
mod assault_sim;
mod battlegrounds;
mod board;
mod bot_api;
mod bot_play;
mod card_lists;
mod carried;
mod catalog;
mod changed;
mod changed_sample;
mod claims;
mod classify;
mod comments;
mod compare_ai;
mod declined;
mod duos_compare;
mod duos_fuzz;
mod duos_gate;
mod fork_screen;
mod format_json;
mod fused_pairs;
mod fuzz;
mod fx_census;
mod gate;
mod gate_timing;
mod golden;
mod jlards_compare;
mod jlards_shops;
mod jlards_sim;
mod json_layout;
mod languages;
mod legibility;
mod names;
mod paired_save;
mod patches;
mod perf;
mod puzzle;
mod replay;
mod retcon;
mod run_sim;
mod sample_size;
#[cfg(test)]
mod scratch;
mod screen_verdict;
mod seed_watch;
mod selfplay;
mod spec;
mod spec_cards;
mod stats;
mod steer;
mod sweep;
mod technical;
mod think;
mod trace;
mod translations;
mod win_probability;
mod winrates;

use std::process::ExitCode;

use clap::{Parser, Subcommand};

// #9063: over glibc's malloc, release `fuzz --seeds 40` on a 4-core runner (5 alternating runs each) went
// from 58.1 s to 49.2 s of CPU and from 15.0 s to 13.6 s of wall, mean.
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[derive(Parser)]
#[command(name = "jackioh", version, about = "JackiOh's tools (SURFACE §12)")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Random-policy games, the invariants `testkit::invariants` lists checked at each applicable step, replay hash checked.
    Fuzz(fuzz::Args),
    /// Each triggered card's text fused onto each fusable Unit and played until the board settles; a daily sample, or one pair (#2381).
    FusedPairs(fused_pairs::Args),
    /// Each card's era on every older carried catalog, played and folded back as a replay pinned to it (#4382).
    Carried(carried::Args),
    /// Whole dungeon runs with the AI in the player's seat, and how each kind of fight goes (#3065).
    RunSim(run_sim::Args),
    /// Whole Infinite Assault days with the AI in the player's seat, and how each level goes (#4583).
    AssaultSim(assault_sim::Args),
    /// Whole games of Jlore Jlards between two policies: lengths, win reasons, seats and cards (#10374).
    JlardsSim(jlards_sim::Args),
    /// `battlegrounds sim`: whole Battlegrounds lobbies of bots, and how each hero, augment, Unit and comp places; `battlegrounds add`: saved runs as one; `battlegrounds daily`: the days battlegrounds.yml has played (#9248, #9955, #9956); `battlegrounds fuzz`: random-action lobbies with forged refusals among them (#10459).
    Battlegrounds(battlegrounds::Args),
    /// `fx census`: what each card's plays and hooks do on the board, from seeded games, with a suggested motif (#2788).
    Fx(fx_census::Args),
    /// Fold `{seed, decks, log, …}` from stdin; print `{"hash", "errors"}` (part 22).
    Replay(replay::Args),
    /// Fold `{seed, decks, log, state, …}` from stdin and hash its `state`; print `{"replayHash", "browserHash", "errors"}` (#4925).
    ReplayCheck(replay::ReplayCheckArgs),
    /// Print one gate game turn by turn (part 22).
    Trace(trace::Args),
    /// Fold `{seed, decks, log, …}` to one position and print it and the AI's decision there (#834).
    Think(think::Args),
    /// `catalog check` (the catalog's data checks), `catalog loc <path>` and `catalog levels` (part 22).
    Catalog(catalog::Args),
    /// What a change between two commits does: its kind, and for cards its tier (#1365, R1365000).
    Classify(classify::Args),
    /// The cards a pull request changes, as fuzz's gate reads them; none off a merge commit (#5099).
    ChangedCards(changed::Args),
    /// Print the newest version in `patches.json` (part 22).
    CatalogVersion(catalog::VersionArgs),
    /// The card patch history: `patches "<title>"`, `patches check`, `patches ship`, `patches cut`, `patches retcon`, `patches encode`, `patches backfill-simple`, `patches log` (part 22, R1369000).
    Patches(patches::Args),
    /// The AI's quality gates and `gate merge <dir>` (part 22).
    Gate(gate::Args),
    /// Two `gate --duos` runs compared: the Duos screen (R8199000).
    DuosCompare(duos_compare::Args),
    /// Two `jlards-sim --json` runs compared: the Jlards screen (training/improve.md, R4319000).
    JlardsCompare(jlards_compare::Args),
    /// The engine's and the replay fold's speed on a frozen corpus, each median held to its budget (#3429).
    Perf(perf::Args),
    /// R186's shadow-ban sweep (part 22).
    Sweep(sweep::Args),
    /// The turns the AI could play a card in pass 2's games and did not, its line replayed against the card's (#9816).
    Declined(declined::Args),
    /// R378's development run for the card statistics: `stats report`, `stats compare`, `stats sample-size`, `stats calibrate` (part 22).
    Stats(stats::Args),
    /// Golden traces: `golden check`, `golden record` (part 23; `bless` retired in #2578).
    Golden(golden::Args),
    /// The spec graph: `spec check`, `spec index`, `spec fold`, `spec next <issue>` (part 28).
    Spec(spec::Args),
    /// A card's name comments, written from catalog.json (#3111).
    Names(names::Args),
    /// `format-json [--check]`: the card data JSON laid out a record per line (R5289000).
    FormatJson(format_json::Args),
    /// `comments diff`, `comments report`, `comments check`: whether a change is only comments, how much of each crate is comment, and the density ratchet (#5312).
    Comments(comments::Args),
    /// The training arena (part 29).
    Arena(arena::Args),
    /// This build's AI against an older one, on today's cards, and `compare-ai merge [dir]` (R10153001).
    CompareAi(compare_ai::Args),
    /// The agent protocol on stdin and stdout (part 29).
    Agent(agent::Args),
    /// Self-play game logs (#1006), which `classify` compares across two builds (R1365000).
    Selfplay(selfplay::Args),
    /// `winrates --refresh <report.json>`: the win rates of record from production's windowed card figures, once per patch (R3882000).
    Winrates(winrates::Args),
    /// `bot-api openapi [--check]`: the Bot API's v1 `openapi.json`, from the server's v1 snapshot (#7864, R7864000).
    BotApi(bot_api::Args),
    /// The Bot API's reference bot: `bot-play --server <url> --mode qualify|arena|solo`, its token in `JACKIOH_BOT_TOKEN` (#7864, R7864001).
    BotPlay(bot_play::Args),
    /// `puzzle solve <file>`: one turn of a puzzle position searched in full, and the solver's report (§17.4);
    /// `puzzle gen`: generated puzzles and their reports (§17.5); `puzzle bg-solve` and `puzzle bg-gen`: the same of
    /// Battlegrounds puzzles (§18.15); `puzzle bg-hall`: their Hall of Fame as a table, solved anew (R9975000).
    Puzzle(puzzle::Args),
    /// The legibility scenarios: `legibility record` (#8518), `legibility streams` (#8520).
    Legibility(legibility::Args),
    /// `translations [--lang <tag>] [--out <file>] [--prune]`: what each language lacks or has out of date (R9599000).
    Translations(translations::Args),
}

fn main() -> ExitCode {
    let parsed = Cli::parse();
    let result = match parsed.command {
        Command::Fuzz(args) => fuzz::run(args),
        Command::FusedPairs(args) => fused_pairs::run(args),
        Command::Carried(args) => carried::run(args),
        Command::RunSim(args) => run_sim::run(args),
        Command::AssaultSim(args) => assault_sim::run(args),
        Command::JlardsSim(args) => jlards_sim::run(args),
        Command::Battlegrounds(args) => battlegrounds::run(args),
        Command::Fx(args) => fx_census::run(args),
        Command::Replay(args) => replay::run(args),
        Command::ReplayCheck(args) => replay::run_replay_check(args),
        Command::Trace(args) => trace::run(args),
        Command::Think(args) => think::run(args),
        Command::Catalog(args) => catalog::run(args),
        Command::Classify(args) => classify::run(args),
        Command::ChangedCards(args) => changed::run(args),
        Command::CatalogVersion(args) => catalog::run_version(args),
        Command::Patches(args) => patches::run(args),
        Command::Gate(args) => gate::run(args),
        Command::DuosCompare(args) => duos_compare::run(args),
        Command::JlardsCompare(args) => jlards_compare::run(args),
        Command::Perf(args) => perf::run(args),
        Command::Sweep(args) => sweep::run(args),
        Command::Declined(args) => declined::run(args),
        Command::Stats(args) => stats::run(args),
        Command::Golden(args) => golden::run(args),
        Command::Spec(args) => spec::run(args),
        Command::Names(args) => names::run(args),
        Command::FormatJson(args) => format_json::run(args),
        Command::Comments(args) => comments::run(args),
        Command::Arena(args) => arena::run(args),
        Command::CompareAi(args) => compare_ai::run(args),
        Command::Agent(args) => agent::run(args),
        Command::Selfplay(args) => selfplay::run(args),
        Command::Winrates(args) => winrates::run(args),
        Command::BotApi(args) => bot_api::run(args),
        Command::BotPlay(args) => bot_play::run(args),
        Command::Puzzle(args) => puzzle::run(args),
        Command::Legibility(args) => legibility::run(args),
        Command::Translations(args) => translations::run(args),
    };
    // R3925000: the measurement behind `RESOLUTION_EVENT_CAP`, the most events one interaction emitted in
    // the run (crates/tools/README.md, `JACKIOH_LOOP_PEAK`).
    if std::env::var_os("JACKIOH_LOOP_PEAK").is_some() {
        let peak = jackioh_engine::testkit::loop_peak::peak();
        let kind = peak.kind.map_or("setup", |kind| kind.as_str());
        eprintln!(
            "loop peak: {} events in one interaction ({kind}, turn {}); {} interaction(s) capped",
            peak.events, peak.turn, peak.capped
        );
    }
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error:#}");
            ExitCode::FAILURE
        }
    }
}
