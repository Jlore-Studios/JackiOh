# JackiOh

A 1v1 card game: Hearthstone-style mana, combat and keywords played on Yu-Gi-Oh-style lanes with
a hidden trap backrow. Games are short: 25-card decks with no duplicates, 4 max mana, 30 health
and a 30-turn cap. Every card has a stronger Radiant form. A pure, seeded rules engine runs every
match, so any game replays exactly from its seed and action log. You can play a friend on
one screen, play online, or practice against the AI.

| Read | For |
|---|---|
| [`SPEC.md`](SPEC.md), [`spec/`](spec/README.md) | The rules, every card and token of Core, Classic, Classic+, Meditative, Meditative+, Stinkyscape, Training Grounds, Stinkyscape+ and Felinors vs Humans, the architecture and the engine design, one note per section and per ruling. The only source of rules |
| [`BUILD.md`](BUILD.md) | The work order: milestones, acceptance criteria, the definition of done |
| [`REVIEW.md`](REVIEW.md) | The audit procedure |
| [`CLAUDE.md`](CLAUDE.md) | How the codebase is laid out, the rules every change follows, and the commands |
| [`bot/README.md`](bot/README.md) | The night bot that builds issues while nobody is awake |
| [`bot/machine/README.md`](bot/machine/README.md) | The two AWS boxes: the night box and the Muse box |

## How it is built

The rules engine, the 318 card scripts, the deck validator, the practice AI, the server and every
tool are Rust, in one Cargo workspace; the browser client is TypeScript and React, and runs the
engine and the AI as WebAssembly.

| Path | What |
|---|---|
| [`crates/engine`](crates/engine/README.md) | the rules, the wire types and the deck validator: pure and seeded |
| [`crates/cards`](crates/cards/README.md) | `catalog.json`, one script per card with its tests, the patch history |
| [`crates/ai`](crates/ai/README.md) | the practice opponent |
| [`crates/shared`](crates/shared/README.md) | the logic the server and the clients share, pure; its README is the host contract (first: the Conquest series rules) |
| [`crates/wasm`](crates/wasm/README.md) | the engine, cards and AI as WebAssembly for the browser |
| [`crates/server`](crates/server/README.md) | the HTTP API and the match actors, one binary in a Docker image |
| [`crates/tools`](crates/tools/README.md) | `jackioh`: fuzz, replay, the catalog and spec checks, the AI's gates, the training arena |
| [`apps/web`](apps/web/README.md) | the client (Vite, React) |
| [`e2e`](e2e/README.md) | the Cypress specs |
| [`training`](training/README.md) | the AI's training: the gather lane, the gate, the screens and the history |

## Running it

Rust 1.97 (pinned in `rust-toolchain.toml`), Node 22.13 or newer and pnpm 11.

```sh
cargo test --workspace --features jackioh-engine/testkit   # every crate's tests
cargo jackioh fuzz --seeds 200                              # seeded random games, each replayed to its hash
pnpm install
pnpm --dir apps/web dev        # the client at http://localhost:5173 (hotseat at /dev/hotseat, AI at /practice)
pnpm --dir apps/web test       # the client's tests
```

`CLAUDE.md` lists the everyday commands, including the server, the database suites and the Cypress specs,
and where the rest are.

## Where it runs

```mermaid
flowchart LR
  subgraph play["Playing"]
    W["web client<br/>Cloudflare Workers"]
    SV["jackioh-server<br/>a Cloudflare container, eastern US"]
    DB["Postgres and Auth<br/>Supabase, us-east-2"]
    W -- "API, WebSocket" --> SV
    SV --> DB
  end
  subgraph gh["GitHub"]
    CI["CI on every pull request"]
    NB["the night bot and Squishy<br/>GitHub Actions"]
    HR["GitHub's runners<br/>the Claude accounts' work"]
    NB -- "work job" --> HR
  end
  subgraph aws["AWS, us-east-2"]
    NV["night box<br/>Codex, agy, Muse"]
    MB["Muse box<br/>Muse"]
    ST["starter Lambda<br/>every 5 minutes"]
    ST -- "starts it when a job waits" --> NV
  end
  NB -- "work job" --> NV
  NB -- "work job" --> MB
  NB -- "bot pull requests" --> CI
```

| Part | Where | What runs there | Read |
|---|---|---|---|
| The web client | Cloudflare Workers: jackioh.com, and staging.jackioh.com for the team (Cloudflare Access) | the Vite and React app, with the engine and the AI as WebAssembly | [`apps/web`](apps/web/README.md), [`docs/deploy-cloudflare.md`](docs/deploy-cloudflare.md) |
| The server | a Cloudflare container in eastern North America, one per site, behind its Worker at the same origin | `jackioh-server`: the HTTP API and one match actor per match. It sleeps when idle; the Worker's daily cron requests `/readyz`, and the deploys poll `/api/catalog` | [`crates/server`](crates/server/README.md), [`apps/edge`](apps/edge/README.md), [`wrangler.jsonc`](wrangler.jsonc) |
| The database and sign-in | Supabase, in `us-east-2` | Postgres and Auth | [`docs/deploy-cloudflare.md`](docs/deploy-cloudflare.md) |
| CI | GitHub's runners | the five required checks on every pull request, and the slow suites once a day | [`CLAUDE.md`](CLAUDE.md), CI |
| The night bot | GitHub Actions | `bot-commands.yml` answers comments and labels within seconds; each `bot-night.yml` run is four jobs: gate, plan, work and deliver. Only the work job runs a model, and it holds no GitHub write token | [`bot/README.md`](bot/README.md) |
| The Claude accounts' work | GitHub's runners | the work jobs of `claude-1` to `claude-8`, logged in from secrets | [`bot/README.md`](bot/README.md), Subscriptions |
| The night box | AWS EC2, `m7i-flex.large`, tagged `jackioh-night-vm` | the work jobs of Codex, agy and one of Muse's lanes, each a Linux user of its own with its own runners, and Muse's in gpt's or agy's lane while that one cannot start work. A Lambda starts it when a job waits, and it powers off after 30 idle minutes | [`bot/machine/README.md`](bot/machine/README.md) |
| The Muse box (the training box) | AWS EC2, `m7i-flex.large`, tagged `jackioh-train-box` | three of Muse's four lanes of its own; it powers off after 30 idle minutes too | [`bot/machine/README.md`](bot/machine/README.md#the-muse-box) |
| Squishy | GitHub Actions and GitHub's runners | `@squishy-squooby`, the same harness on its own Claude account | [`bot/README.md`](bot/README.md#squishy) |
| The gather lane | GitHub's runners | `gather.yml`'s development games for the card statistics, five of the organization's 60 hosted jobs (two from #3740 to 2026-11-26); the other training lanes are retired (#4701) | [`training/README.md`](training/README.md) |

The AWS account is on the Free plan: its credits pay for both boxes, and a Lambda opens an issue
when they fall under $20. [`docs/architecture.md`](docs/architecture.md) covers the code's own
architecture: the crates, the wire and the client.

## The night bot

`@jgoetzmann-bot` builds the issues you hand it, at any hour, on whichever of its subscriptions is
free: eight Claude accounts (Opus and Sonnet), and Muse on the night box (ChatGPT through Codex
and Gemini through agy are switched off since 2026-12-07; `enabled` in `.harness/providers.json`
turns either back on). Label an issue `bot:build`, assign it the bot, or comment
`/harness build` or `@jgoetzmann-bot <what you want>`.

Every item has a difficulty, medium or hard, which decides who may plan, build and approve it. A
medium model plans a medium item first (a strong one for a hard item) and rates an item nobody
rated. One subscription owns it from then on: it builds it and runs the checks, opens the pull
request as a draft, and hands its lane to its own review run on the same subscription, which
reviews the change in a fresh adversarial session, never an approval from its builder's context,
fixing what that finds for up to 3 rounds (10 for a hard item). That reviewer's approval ships it
when it is at the item's tier:
a medium or strong model for a medium item, a strong one (Opus) for a hard item. A medium item
whose rounds run out goes to the lane's final audit, another subscription's when one is free. The
pull request merges itself once CI passes on the approved commit, and Opus spot-checks every 5th
merged change. When nothing is queued, the bot suggests improvements as issues, at
most ten at a time. `/harness status`, `/harness halt` and `/harness start` work in any comment,
and the pinned **Night bot status** issue shows what it is doing.

```mermaid
flowchart LR
  A["Issue labeled bot:build<br/>or @jgoetzmann-bot ..."] --> P["plan<br/>(medium or strong;<br/>strong for hard)"]
  P --> C["lane owner builds<br/>(Opus / medium)"]
  C --> D["repository checks;<br/>draft pull request"]
  D --> E{"its own review run, same lane:<br/>fresh adversarial review"}
  E -- "findings" --> F["same lane<br/>fixes them"] --> E
  E -- "approved at its tier" --> G["pull request ready,<br/>with auto-merge"]
  E -- "rounds out" --> FA["lane final audit, another subscription first<br/>(medium first, Opus for hard)"]
  FA --> G
  G --> H{"CI"}
  H -- "green" --> I["merged into main"]
  H -- "red" --> F
  P -- "queue empty" --> J["up to 10<br/>suggestion issues"]
```

[`bot/README.md`](bot/README.md) has the full picture: commands, labels, subscriptions, safety,
setup and operations.
