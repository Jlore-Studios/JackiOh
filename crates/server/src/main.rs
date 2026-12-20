//! `jackioh-server`: the server binary and its command-line tools (docs/v0.3.0/SURFACE.md §11.1).
//! `serve` is the default; `release` is what the Docker image runs (migrate, seed the catalog,
//! serve). Every other subcommand gets the arguments after its name. A failure exits 1; bad usage
//! exits 2 (clap).

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use jackioh_server::{app, cli, config, db};

#[derive(Parser)]
#[command(
    name = "jackioh-server",
    version,
    about = "The JackiOh server and its tools (SURFACE §11)"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Serve the HTTP API and the match actors on $PORT (the default; TS `pnpm start`).
    Serve,
    /// Migrate, seed the catalog, then serve: what the Docker image runs (TS `pnpm release` + start).
    Release,
    /// Apply the pending migrations (TS `db:migrate`).
    Migrate(Rest),
    /// Upsert `public.cards` from the compiled-in catalog (TS `db:seed-catalog`).
    SeedCatalog(Rest),
    /// Mint invite codes (TS `codes:mint`).
    MintCode(Rest),
    /// Seed the active test accounts; refused under production (TS `db:seed-accounts`).
    SeedAccounts(Rest),
    /// Open a ranked season (TS `db:season-start`).
    SeasonStart(Rest),
    /// Card win rates off the game records (TS `stats:cards`).
    StatsCards(Rest),
    /// Flag outlier card win rates as Markdown to paste into #699 (SPEC §9.11): advisory, nothing changed.
    BalanceWatch(Rest),
    /// Load an `ai:stats` development run's game records (TS `stats:import`).
    StatsImport(Rest),
    /// Write the game records `stats-cards` reads to a JSONL file.
    StatsExport(Rest),
    /// Fold a development run's game records into a site's statistics files (R8150002).
    StatsFold(Rest),
    /// Write a database's development statistics to a new directory of statistics files (R8150001).
    StatsSeed(Rest),
    /// Write one stored match as the file `cargo jackioh replay` folds, as the server folds it (README, "A match its log does not reproduce").
    MatchExport(Rest),
    /// Watch for clusters of accounts sharing an IP hash (SPEC §9.8): an advisory report, nothing changed.
    InviteClusters(Rest),
    /// Ban, unban, revoke a code, pause redemption: the operator's abuse levers (SPEC §9.4).
    Moderate(Rest),
    /// Print log-normal fits of human think times to paste into config (R1442).
    TimingFit(Rest),
    /// Print what people wear by account age as the ladder bots' cosmetic fits to paste into config (R1834006).
    CosmeticsFit(Rest),
    /// Play the ladder bots' strengths against each other and print their seed ratings (or rewrite them in config with `--write`) (R748000).
    BotCalibrate(Rest),
    /// The strongest ladder bot's rating from its rated games against people (R748000).
    BotCalibrateLive(Rest),
}

/// The arguments after the subcommand, passed through untouched to the tool's own parser.
#[derive(clap::Args)]
struct Rest {
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    args: Vec<String>,
}

fn main() -> ExitCode {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_stack_size(config::SERVER_WORKER_STACK_BYTES)
        .build();
    match runtime {
        Ok(runtime) => runtime.block_on(run()),
        Err(error) => {
            eprintln!("starting the runtime: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> ExitCode {
    let parsed = Cli::parse();
    let result = match parsed.command.unwrap_or(Command::Serve) {
        Command::Serve => serve().await,
        Command::Release => release().await,
        Command::Migrate(rest) => db::migrate::run(rest.args).await,
        Command::SeedCatalog(rest) => cli::seed_catalog::run(rest.args).await,
        Command::MintCode(rest) => cli::mint_code::run(rest.args).await,
        Command::SeedAccounts(rest) => cli::seed_accounts::run(rest.args).await,
        Command::SeasonStart(rest) => cli::season_start::run(rest.args).await,
        Command::StatsCards(rest) => cli::card_stats::run(rest.args).await,
        Command::BalanceWatch(rest) => cli::balance_watch::run(rest.args).await,
        Command::StatsImport(rest) => cli::import_dev_records::run(rest.args).await,
        Command::StatsExport(rest) => cli::export_records::run(rest.args).await,
        Command::StatsFold(rest) => cli::stats_files::run_fold(rest.args).await,
        Command::StatsSeed(rest) => cli::stats_files::run_seed(rest.args).await,
        Command::MatchExport(rest) => cli::match_export::run(rest.args).await,
        Command::InviteClusters(rest) => cli::invite_clusters::run(rest.args).await,
        Command::Moderate(rest) => cli::moderate::run(rest.args).await,
        Command::TimingFit(rest) => cli::timing_fit::run(rest.args).await,
        Command::CosmeticsFit(rest) => cli::cosmetics_fit::run(rest.args).await,
        Command::BotCalibrate(rest) => cli::bot_calibrate::run(rest.args).await,
        Command::BotCalibrateLive(rest) => cli::bot_calibrate::run_live(rest.args).await,
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// Boot from the process environment (E2E placeholders applied when `E2E` asks).
async fn serve() -> anyhow::Result<()> {
    let source: indexmap::IndexMap<String, String> = std::env::vars().collect();
    let env = app::load_server_env(&source)?;
    app::serve(env).await
}

/// The image's release, on every container boot: migrations, the catalog, then the server (SURFACE §11.3).
async fn release() -> anyhow::Result<()> {
    db::migrate::run(Vec::new()).await?;
    cli::seed_catalog::run(Vec::new()).await?;
    serve().await
}
