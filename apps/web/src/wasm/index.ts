// The wrapper over the WebAssembly module (SURFACE §10.3), the one file in apps/web that touches `./pkg`.
// Every rule the client runs crosses here as JSON strings (SURFACE §10.1); the client keeps the state behind
// its opaque `EngineState` brand and never reads it (rule 7, §10.8).
//
// LOADING. Nothing works until the module's `init()` has run (`EngineGate` awaits it, #778). #3183: the
// module is fetched brotli-compressed with `Content-Encoding: br`, so it compiles while it downloads.
//
// ERRORS. A refused deck or a malformed argument throws the engine's message; `reduce` and `beginGame` answer
// an illegal action with `error`. A panic is printed by the panic hook and the call throws "the engine panicked".

import initWasm, { initSync } from "./pkg/jackioh_wasm.js";
import * as normal from "./pkg/jackioh_wasm.js";

import type {
  Action,
  ActionBody,
  CardDefs,
  EmoteId,
  GameEvent,
  KeywordKind,
  PlayerId,
  PlayerView,
  SetName,
} from "../wire/index.ts";
import type { BgAnswer } from "../wire/generated/BgAnswer.ts";
import type { BgCall } from "../wire/generated/BgCall.ts";
import type { BotAnswer } from "../wire/generated/BotAnswer.ts";
import type { BotCall } from "../wire/generated/BotCall.ts";
import type { Difficulty } from "../wire/generated/Difficulty.ts";
import type { Complexity } from "../wire/generated/Complexity.ts";
import type { CraftPreview } from "../wire/generated/CraftPreview.ts";
import type { CraftRecipe } from "../wire/generated/CraftRecipe.ts";
import type { PendingPromptView } from "../wire/generated/PendingPromptView.ts";
import type { DeckMark } from "../wire/generated/DeckMark.ts";
import type { WinRateTable } from "../wire/generated/WinRateTable.ts";
import type { CombatForecast } from "../wire/generated/CombatForecast.ts";
import type {
  AssaultAction,
  AssaultConstants,
  AssaultContent,
  AssaultDay,
  AssaultFightSetup,
  AssaultFile,
  AssaultRecord,
  AssaultSetup,
  AssaultState,
  RunAction,
  RunConstants,
  RunContent,
  RunFightSetup,
  RunFile,
  RunSetup,
  RunShopPrices,
  RunState,
  RunUnlocks,
} from "@jackioh/run";
import type { DuosAction } from "../wire/generated/DuosAction.ts";
import type { DuosActionBody } from "../wire/generated/DuosActionBody.ts";
import type { DuosEvent } from "../wire/generated/DuosEvent.ts";
import type { DuosSeat } from "../wire/generated/DuosSeat.ts";
import type { DuosTeamRules } from "../wire/generated/DuosTeamRules.ts";
import type { DuosView } from "../wire/generated/DuosView.ts";
import type { GameState } from "../wire/generated/GameState.ts";
import type { JudgeVerdict } from "../wire/generated/JudgeVerdict.ts";
import type { PracticeAnswer } from "../wire/generated/PracticeAnswer.ts";
import type { PracticeCall } from "../wire/generated/PracticeCall.ts";
import type { Puzzle } from "../wire/generated/Puzzle.ts";
import type { PuzzleVerdict } from "../wire/generated/PuzzleVerdict.ts";
import type { ReplayCheckpoints } from "../wire/generated/ReplayCheckpoints.ts";
import type { ReplayOpen } from "../wire/generated/ReplayOpen.ts";
import type { ReplayPage } from "../wire/generated/ReplayPage.ts";
import type { ReplayRecord } from "../wire/generated/ReplayRecord.ts";
import type { Handicap } from "../wire/engineConfig.ts";
import type { Decision, SearchBudget } from "../wire/ai.ts";
import { FetchTimeoutError, fetchWithTimeout } from "../net/fetchWithTimeout.ts";
import { engineHold } from "./bootHold.ts";
import type { FaceAnswer } from "../wire/generated/FaceAnswer.ts";
import type { FaceCall } from "../wire/generated/FaceCall.ts";
import type { LogAnswer } from "../wire/generated/LogAnswer.ts";
import type { LogCall } from "../wire/generated/LogCall.ts";

// loading

/**
 * #3183: the module as `instantiateStreaming` takes it. A server that sends `Content-Encoding: br` with no type
 * (Vite's dev and preview servers) is given the type. A body still compressed (the request missed the Worker)
 * cannot be compiled, and says why.
 */
async function moduleResponse(url: URL, priority: RequestPriority, signal: AbortSignal): Promise<Response> {
  const fetched = await fetchWithTimeout(url, { priority, signal }, ENGINE_DOWNLOAD_TIMEOUT_MS);
  if (!fetched.ok || fetched.body === null) {
    throw new Error(`failed to fetch the engine: ${String(fetched.status)} ${fetched.statusText} fetching '${url.href}'`);
  }
  if (fetched.headers.get("Content-Type") === "application/wasm") return fetched;
  if (fetched.headers.has("Content-Encoding")) {
    return new Response(fetched.body, { headers: { "Content-Type": "application/wasm" } });
  }
  await fetched.body.cancel();
  throw new Error(
    `the engine arrived still compressed from '${url.href}': the site Worker must serve /assets/*.wasm-*.br with Content-Encoding: br (wrangler.jsonc run_worker_first, apps/edge)`,
  );
}

let loaded = false;
let loading: Promise<void> | null = null;
const onLoad: (() => void)[] = [];
let compiled: WebAssembly.Module | null = null;
let loadOnDemand: (() => void) | null = null;

/** #6128: compiled as it arrives, so the page keeps the compiled module. */
function compileFrom(response: Promise<Response>): Promise<WebAssembly.Module> {
  if (typeof WebAssembly.compileStreaming === "function") return WebAssembly.compileStreaming(response);
  return response.then((answer) => answer.arrayBuffer()).then((bytes) => WebAssembly.compile(bytes));
}

function ready(): void {
  if (loaded) return;
  normal.init();
  loaded = true;
  for (const run of onLoad.splice(0)) run();
}

/**
 * Tests only (#9033, `test/setup.ts`): `load`, which must load the module before it returns, runs on the first
 * call that needs it, so a test file that needs none loads none. The page and the worker register nothing.
 */
export function loadWasmOnDemandForTests(load: () => void): void {
  loadOnDemand = load;
}

function loadIfRegistered(): void {
  if (!loaded) loadOnDemand?.();
}

/**
 * Run `run` once the module is loaded: now, if it is. For a module that must not touch the engine while it is
 * being imported (the practice worker) but exports values the engine states (`wire/ai.ts`'s budgets).
 */
export function whenWasmLoaded(run: () => void): void {
  loadIfRegistered();
  if (loaded) run();
  else onLoad.push(run);
}

/** #4714: low, so the route's own chunks, which draw its first screen, come first. */
export const BOOT_MODULE_FETCH_PRIORITY: RequestPriority = "low";

/** #7680: a module download that sends no headers in this long aborts. A failure is not cached. */
export const ENGINE_DOWNLOAD_TIMEOUT_MS = 10_000;

/**
 * R9520000: headers, body and compile together, so a slow steady download finishes and a stalled
 * body still ends. Watching the body through a `clone()` slowed the load, so this leg has no idle wait.
 */
export const ENGINE_LOAD_TIMEOUT_MS = 120_000;

/**
 * Idempotent; a failed fetch is not cached. Only the call that starts the download sets `priority`: a later
 * call waits on that download and never fetches it twice (#4714). It never waits on the boot's hold on `/`
 * (R9647000) but releases it, once `loading` is set, so a reader the release wakes joins this download.
 */
export function loadWasm(priority: RequestPriority = "auto"): Promise<void> {
  loadIfRegistered();
  if (loaded) return Promise.resolve();
  if (loading === null) {
    // Vite emits the literal `new URL(…, import.meta.url)` as an asset, in the page and the worker alike:
    // the .br, and no .wasm (#3183).
    const url = new URL("./pkg/jackioh_wasm_bg.wasm.br", import.meta.url);
    const controller = new AbortController();
    let timer: ReturnType<typeof setTimeout> | undefined;
    // Aborting here cancels the body the compile is reading (`moduleResponse` limits the headers alone).
    const timedOut = new Promise<never>((_resolve, reject) => {
      timer = setTimeout(() => {
        reject(new FetchTimeoutError(url.href, ENGINE_LOAD_TIMEOUT_MS));
        controller.abort();
      }, ENGINE_LOAD_TIMEOUT_MS);
    });
    loading = Promise.race([compileFrom(moduleResponse(url, priority, controller.signal)), timedOut])
      .then(async (module) => {
        await initWasm({ module_or_path: module });
        compiled = module;
        ready();
      })
      .catch((cause: unknown) => {
        loading = null;
        throw cause;
      })
      .finally(() => {
        clearTimeout(timer);
      });
  }
  const download = loading;
  engineHold.release();
  return download;
}

/**
 * #778, #4714: the boot's download (`engineStart.ts`). A priority holds no download back, so a screen that waits on
 * the engine waits on this one download, never a second. A failed download is forgotten.
 */
export function startWasmLoad(priority: RequestPriority = BOOT_MODULE_FETCH_PRIORITY): void {
  void loadWasm(priority).catch(() => undefined);
}

/** #6128: the practice worker's load from the page's compiled module; with none, or one that fails, a download. */
export function loadWasmFrom(module: WebAssembly.Module | null): Promise<void> {
  loadIfRegistered();
  if (loaded) return Promise.resolve();
  if (module === null || loading !== null) return loadWasm();
  loading = initWasm({ module_or_path: module })
    .then(() => {
      compiled = module;
      ready();
    })
    .catch(() => {
      loading = null;
      return loadWasm();
    });
  return loading;
}

/** #6128: the compiled module, for the practice worker; null before the load, or after one from bytes. */
export function compiledWasm(): WebAssembly.Module | null {
  return compiled;
}

/** Instantiate the module from its bytes (jsdom tests, `test/setup.ts`). Idempotent. */
export function loadWasmSync(bytes: BufferSource): void {
  if (loaded) return;
  initSync({ module: bytes });
  ready();
}

export function wasmLoaded(): boolean {
  loadIfRegistered();
  return loaded;
}

/** Every call goes through here: a clear error before loading, and a panic named as one. */
function call<T>(name: string, run: () => T): T {
  loadIfRegistered();
  if (!loaded) {
    throw new Error(`the engine is not loaded: await loadWasm() before calling ${name}`);
  }
  try {
    return run();
  } catch (cause) {
    // Stryker disable next-line ConditionalExpression,StringLiteral: the catch runs only once the module is loaded, so `typeof WebAssembly !== "undefined"` is always true here (and typeof never answers ""); the panic tests in index.test.ts hold the rest.
    if (typeof WebAssembly !== "undefined" && cause instanceof WebAssembly.RuntimeError) {
      throw new Error(`the engine panicked in ${name} (the console has its message): ${cause.message}`, { cause });
    }
    throw cause;
  }
}

function json(value: unknown): string {
  return JSON.stringify(value);
}

const STATE_MARK = "\u00A0";

/**
 * A state as it crosses: `["\u00A0",<the state's JSON>]`, which `crates/wasm`'s `state_of` unwraps.
 * wasm-bindgen's glue copies a string in one character at a time up to its first non-ASCII one, which
 * cost an all-ASCII state 0.18 ms of a 0.24 ms crossing (Node); the mark, third, sends the rest through
 * `TextEncoder.encodeInto`. A mark outside Latin-1, or one added with `+`, cost more than it saved.
 */
function stateJson(state: GameState): string {
  return JSON.stringify([STATE_MARK, state]);
}

function parsed<T>(text: string): T {
  return JSON.parse(text) as T;
}

// the engine (SURFACE §6.1)

/** R417, R508: one card of a seat's last board, as `createGame` takes it and `lastBoardFor` gives it. */
export type LastBoardCard = { defId: string; radiant: boolean };

export type CreateGameArgs = {
  seed: string;
  /** Library order; the engine shuffles them with the match rng. */
  decks: readonly [readonly string[], readonly string[]];
  /** Deal from these definitions instead of the registered catalog (tests). */
  catalog?: CardDefs;
  /** R180: per-seat handicaps; an omitted seat, or one equal to a human's, stores nothing. */
  handicaps?: Partial<Record<PlayerId, Handicap>>;
  /** R433: the seats whose deck was dealt rather than built. */
  dealt?: readonly PlayerId[];
  /** R417: each seat's last board, in seat order. */
  lastBoards?: readonly [readonly LastBoardCard[], readonly LastBoardCard[]];
  /** R678: the boards of two other games a Glitch may put on the field, in seat order. */
  glitchBoards?: readonly [readonly LastBoardCard[], readonly LastBoardCard[]];
  /** R923000: a practice sandbox, whose dev tools (`sandbox` actions) only it accepts. */
  sandbox?: boolean;
  /** R2702000: cards of each seat's list dealt Radiant or Buffed at setup; omitted, none. */
  deckMarks?: Partial<Record<PlayerId, readonly DeckMark[]>>;
  /** R3049000: the win-rate snapshot CN Tech and NA Tech read (`/api/stats/cards`); omitted, the cards fall back. */
  winRates?: WinRateTable;
};

/** `error` is the engine's refusal, and then `state` is the input. */
export type ReduceResult = { state: GameState; events: GameEvent[]; judged?: JudgeVerdict[]; error?: string };

export type FoldInput = CreateGameArgs & { log: readonly Action[] };

/** A finished or unfinished game's record, as a replay and the run's fight report read it. */
export type ReplayInput = FoldInput;

/** `fold`'s answer: the state the log folds to, and every action the engine refused on the way. */
export type FoldResult = { state: GameState; errors: { nonce: string; error: string }[] };

/** Rust skips an absent `error`; the client tests `error !== undefined`, so a `null` never survives. */
function reduceResult(text: string, input: GameState): ReduceResult {
  const result = parsed<{ state: GameState; events: GameEvent[]; error?: string | null }>(text);
  if (result.error === undefined || result.error === null) return { state: result.state, events: result.events };
  // A refusal hands back the caller's own object.
  return { state: input, events: [], error: result.error };
}

export function createGame(args: CreateGameArgs): GameState {
  return call("createGame", () => parsed<GameState>(normal.create_game(json(args))));
}

export function beginGame(state: GameState): ReduceResult {
  return call("beginGame", () => reduceResult(normal.begin_game(stateJson(state)), state));
}

export function reduce(state: GameState, action: Action): ReduceResult {
  return call("reduce", () => reduceResult(normal.reduce(stateJson(state), json(action)), state));
}

/** Everything `player` may legally do now. The client greys out the rest (BUILD M5-T2). */
export function legalActions(state: GameState, player: PlayerId): ActionBody[] {
  return call("legalActions", () => parsed<ActionBody[]>(normal.legal_actions(stateJson(state), player)));
}

/** The only window the client has onto the game (SPEC §10.8). */
export function viewFor(state: GameState, player: PlayerId): PlayerView {
  return call("viewFor", () => parsed<PlayerView>(normal.view_for(stateJson(state), player)));
}

export function seatToAct(state: GameState): PlayerId | null {
  return call("seatToAct", () => {
    const seat = normal.seat_to_act(stateJson(state));
    return seat === "" ? null : (seat as PlayerId);
  });
}

/** SURFACE §5.2's hash: eight hex digits. */
export function hashState(state: GameState): string {
  return call("hashState", () => normal.hash_state(stateJson(state)));
}

/** Fold a recorded log from scratch (SPEC §9.2, §9.3). Throws on a setup `createGame` refuses. */
export function fold(input: FoldInput): FoldResult {
  return call("fold", () => parsed<FoldResult>(normal.fold(json(input))));
}

/** R768: a finished game's replay, its log checked against its catalog version and final hash. */
export function replayOpen(input: FoldInput, record: ReplayRecord): ReplayOpen {
  return call("replayOpen", () => parsed<ReplayOpen>(normal.replay_open(json(input), json(record))));
}

/** R768: steps [from, from + count) as `seat` saw them; continue at `from + steps.length`. */
export function replayPage(checkpoints: ReplayCheckpoints, seat: PlayerId, from: number, count: number): ReplayPage {
  return call("replayPage", () => parsed<ReplayPage>(normal.replay_page(json(checkpoints), seat, from, count)));
}

/** R417, R508: the board `seat` takes away. */
export function lastBoardFor(state: GameState, seat: PlayerId): LastBoardCard[] {
  return call("lastBoardFor", () => parsed<LastBoardCard[]>(normal.last_board_for(stateJson(state), seat)));
}

/** R677: the seat the player who began in `home` plays now. */
export function seatPlayedBy(state: GameState, home: PlayerId): PlayerId {
  return call("seatPlayedBy", () => normal.seat_played_by(stateJson(state), home) as PlayerId);
}

/**
 * R3100000: what each attack `seat` may declare would do, and whether the attackers that may reach the enemy
 * hero finish it. The tutorial's coach names its attacks by it.
 */
export function combatForecast(state: GameState, seat: PlayerId): CombatForecast {
  return call("combatForecast", () => parsed<CombatForecast>(normal.combat_forecast(stateJson(state), seat)));
}

/** R1341: the emote hand `seat` is dealt in the game seeded `seed`, as the server's actor deals it. */
export function dealEmoteHand(seed: string, seat: PlayerId): EmoteId[] {
  return call("dealEmoteHand", () => parsed<EmoteId[]>(normal.deal_emote_hand(seed, seat)));
}

/** R1420: treat `sets` as sets that ship; only a `preview` build can. For the hotseat's E2E injection. */
export function previewSets(sets: readonly SetName[]): void {
  call("previewSets", () => {
    normal.preview_sets(json(sets));
  });
}

let catalogCache: CardDefs | null = null;

/** The registered catalog: the same object on every call. */
export function registeredCatalog(): CardDefs {
  return call("registeredCatalog", () => {
    catalogCache ??= parsed<CardDefs>(normal.catalog());
    return catalogCache;
  });
}

/** R8355000: `CardDefs` for a catalog version: the build's own, a carried version's, or null. */
export function catalogAt(version: string): CardDefs | null {
  return call("catalogAt", () =>
    version === normal.catalog_version() ? registeredCatalog() : parsed<CardDefs | null>(normal.catalog_at(json(version))),
  );
}

/** R8355002: the judge's verdict on a puzzle's log, under the puzzle's catalog version. */
export function puzzleJudge(puzzle: Puzzle, log: readonly Action[]): PuzzleVerdict {
  return call("puzzleJudge", () => parsed<PuzzleVerdict>(normal.puzzle_judge(json(puzzle), json(log))));
}

/** The catalog version compiled into the module (the newest entry of patches.json). */
export function catalogVersion(): string {
  return call("catalogVersion", () => normal.catalog_version());
}

let carriedCache: readonly string[] | null = null;

/**
 * R767000: the older shipped versions the module carries (`BROWSER_CARRIED_FROM` on), oldest first, so a
 * practice game replays under its own cards. The same array on every call.
 */
export function carriedVersions(): readonly string[] {
  return call("carriedVersions", () => {
    carriedCache ??= parsed<string[]>(normal.carried_versions());
    return carriedCache;
  });
}

// The dungeon run (docs/dungeon-run.md DR14 part C)

/** The run or its refusal, never thrown (only malformed JSON throws). */
export type RunResult = { state: RunState } | { error: string };

/**
 * #9462: each content's text, written once: it is about 216 KB, and the store hands the same object to every run
 * call (`contentOf`, `dungeon/store.ts`). No caller may edit a content in place, since it would go on crossing as
 * it was first written: a changed content is a new object.
 */
const contentTexts = new WeakMap<RunContent, string>();

function contentJson(content: RunContent): string {
  let text = contentTexts.get(content);
  if (text === undefined) {
    text = json(content);
    contentTexts.set(content, text);
  }
  return text;
}

/** `RunContent`: `run_catalog_content` over the compiled-in catalog. */
export function runContent(): RunContent {
  return call("runContent", () => parsed<RunContent>(normal.run_content()));
}

/** R3496000: `RunContent` for a catalog version: the build's own, a carried version's, or null. */
export function runContentAt(version: string): RunContent | null {
  return call("runContentAt", () => parsed<RunContent | null>(normal.run_content_at(json(version))));
}

/** Whether the setup may start a run: null, or the reason. */
export function runCheckSetup(setup: RunSetup, unlocks: RunUnlocks, content: RunContent): string | null {
  return call("runCheckSetup", () =>
    parsed<string | null>(normal.run_check_setup(json(setup), json(unlocks), contentJson(content))),
  );
}

/** R5737000: how the starting deck fills the level's slots, each slot's count from the lowest. */
export function runSlotFill(starter: readonly string[], level: number, content: RunContent): number[] {
  return call("runSlotFill", () =>
    parsed<number[]>(normal.run_slot_fill(json(starter), json(level), contentJson(content))),
  );
}

export function runCreate(setup: RunSetup, unlocks: RunUnlocks, content: RunContent): RunResult {
  return call("runCreate", () =>
    parsed<RunResult>(normal.run_create(json(setup), json(unlocks), contentJson(content))),
  );
}

export function runReduce(state: RunState, content: RunContent, action: RunAction): RunResult {
  return call("runReduce", () =>
    parsed<RunResult>(normal.run_reduce(json(state), contentJson(content), json(action))),
  );
}

/** A run file folded from its start, or the first refused step. */
export function runFold(file: RunFile, content: RunContent): RunResult {
  return call("runFold", () => parsed<RunResult>(normal.run_fold(json(file), contentJson(content))));
}

/** The fight being played, or null outside one. */
export function runFightSetup(state: RunState, content: RunContent): RunFightSetup | null {
  return call("runFightSetup", () =>
    parsed<RunFightSetup | null>(normal.run_fight_setup(json(state), contentJson(content))),
  );
}

export function runScore(state: RunState, content: RunContent): number {
  return call("runScore", () => parsed<number>(normal.run_score(json(state), contentJson(content))));
}

/** The Embers a score pays. */
export function runEmbers(score: number): number {
  return call("runEmbers", () => parsed<number>(normal.run_embers(json(score))));
}

/** The run's max HP, before no fight and after every artifact and blessing. */
export function runMaxHp(state: RunState, content: RunContent): number {
  return call("runMaxHp", () => parsed<number>(normal.run_max_hp(json(state), contentJson(content))));
}

/**
 * What a shop's services cost this run: the remove price after the shop discount, the Radiant and buff
 * Tickets, each held relic's next level (null at its top) and each stock item's Coins after the discount.
 */
export function runShopPrices(state: RunState, content: RunContent): RunShopPrices {
  return call("runShopPrices", () => parsed<RunShopPrices>(normal.run_shop_prices(json(state), contentJson(content))));
}

/** The Embers that raise the starting deck from `level` to the next, or null at the ladder's top. */
export function runLevelCost(level: number): number | null {
  return call("runLevelCost", () => parsed<number | null>(normal.run_level_cost(json(level))));
}

/** The run's numbers the screens show, so the client states none (rule 9). */
export function runConstants(): RunConstants {
  return call("runConstants", () => parsed<RunConstants>(normal.run_constants()));
}

/** A seed of capital letters drawn from any text. */
export function runSeed(source: string): string {
  return call("runSeed", () => parsed<string>(normal.run_seed(json(source))));
}

/** The daily run's seed: the date's and the day's run number. */
export function runDailySeed(date: string, n: number): string {
  return call("runDailySeed", () => parsed<string>(normal.run_daily_seed(json(date), json(n))));
}

// The Infinite Assault (docs/infinite-assault.md IA1, IA5, IA9)

/** The state or its refusal, never thrown (only malformed JSON throws). */
export type AssaultResult = { state: AssaultState } | { error: string };

/** "2026-11-23" -> "assault-2026-11-23", or throws if invalid date. */
export function assaultDaySeed(date: string): string {
  return call("assaultDaySeed", () => parsed<string>(normal.assault_day_seed(json(date))));
}

/** R9498000: the Monday of the week `date` is in, the date the mode deals today; throws if invalid. */
export function assaultWeekStart(date: string): string {
  return call("assaultWeekStart", () => parsed<string>(normal.assault_week_start(json(date))));
}

/** The set's cards by tag + assault.json. */
export function assaultCatalogContent(catalog: CardDefs): AssaultContent {
  return call("assaultCatalogContent", () =>
    parsed<AssaultContent>(normal.assault_catalog_content(json(catalog))),
  );
}

/** Shipped stand-ins until the release. */
export function assaultPlaceholderContent(catalog: CardDefs): AssaultContent {
  return call("assaultPlaceholderContent", () =>
    parsed<AssaultContent>(normal.assault_placeholder_content(json(catalog))),
  );
}

/** R4597000: the Assault's content for the browser: `assault_catalog_content`, since the release. */
export function assaultContent(): AssaultContent {
  return call("assaultContent", () => parsed<AssaultContent>(normal.assault_content()));
}

/** R3496000: `AssaultContent` for a catalog version: the build's own, a carried version's, or null. */
export function assaultContentAt(version: string): AssaultContent | null {
  return call("assaultContentAt", () =>
    parsed<AssaultContent | null>(normal.assault_content_at(json(version))),
  );
}

/** The day's deal: 20 levels and their escalations. */
export function assaultDay(date: string, content: AssaultContent): AssaultDay {
  return call("assaultDay", () =>
    parsed<AssaultDay>(normal.assault_day(json(date), json(content))),
  );
}

export function assaultCreate(
  setup: AssaultSetup,
  record: AssaultRecord,
  day: AssaultDay,
): AssaultResult {
  return call("assaultCreate", () =>
    parsed<AssaultResult>(normal.assault_create(json(setup), json(record), json(day))),
  );
}

export function assaultReduce(
  state: AssaultState,
  day: AssaultDay,
  action: AssaultAction,
): AssaultResult {
  return call("assaultReduce", () =>
    parsed<AssaultResult>(normal.assault_reduce(json(state), json(day), json(action))),
  );
}

/** The fight being played, or null outside one. */
export function assaultFightSetup(
  state: AssaultState,
  day: AssaultDay,
): AssaultFightSetup | null {
  return call("assaultFightSetup", () =>
    parsed<AssaultFightSetup | null>(normal.assault_fight_setup(json(state), json(day))),
  );
}

/** The `FightOver` a finished fight sends, or why the game reports none. */
export function assaultFightReport(
  game: ReplayInput,
  human: PlayerId,
): { action: AssaultAction } | { error: string } {
  return call("assaultFightReport", () =>
    parsed<{ action: AssaultAction } | { error: string }>(
      normal.assault_fight_report(json(game), json(human)),
    ),
  );
}

/** The day's record folded with the attempt's progress. */
export function assaultRecord(
  record: AssaultRecord,
  state: AssaultState,
): AssaultRecord {
  return call("assaultRecord", () =>
    parsed<AssaultRecord>(normal.assault_record(json(record), json(state))),
  );
}

/** An attempt file folded from its start, or the first refused step. */
export function assaultFold(
  file: AssaultFile,
  day: AssaultDay,
): AssaultResult {
  return call("assaultFold", () =>
    parsed<AssaultResult>(normal.assault_fold(json(file), json(day))),
  );
}

/** The Assault's numbers the screens show, so the client states none (rule 9). */
export function assaultConstants(): AssaultConstants {
  return call("assaultConstants", () =>
    parsed<AssaultConstants>(normal.assault_constants()),
  );
}

/** The day's Assault deck: practice's fresh random deck for a human, seeded `{day seed}-deck`. */
export function assaultDayDeck(date: string): string[] {
  return call("assaultDayDeck", () =>
    parsed<string[]>(normal.assault_day_deck(json(date))),
  );
}

// Duos co-op (#936 S4, S8): the wrapper over two duels, for `/dev/duos`'s four-seat hotseat

declare const duosStateBrand: unique symbol;

/** The engine's `DuosState`, opaque: it holds all four hands and libraries, so the client never reads it (rule 7). */
export type DuosState = { readonly [duosStateBrand]: never };

export type DuosCreateArgs = {
  seed: string;
  decks: { a1: readonly string[]; a2: readonly string[]; b1: readonly string[]; b2: readonly string[] };
  catalog?: CardDefs;
  /** Each team's rules; absent, DUOS_HUMAN_TEAM for both. */
  teams?: { a: DuosTeamRules; b: DuosTeamRules };
  /** §9.9's per-seat handicaps; an absent seat is a human's. */
  handicaps?: Partial<Record<DuosSeat, Handicap>>;
  dealt?: readonly DuosSeat[];
};

export type DuosReduceResult = { state: DuosState; events: DuosEvent[]; judged?: JudgeVerdict[]; error?: string };

function duosStateJson(state: DuosState): string {
  return JSON.stringify([STATE_MARK, state]);
}

/** As `reduceResult`: a refusal hands back the caller's own state object and no events. */
function duosReduceResult(text: string, input: DuosState): DuosReduceResult {
  const result = parsed<{ state: DuosState; events: DuosEvent[]; error?: string | null }>(text);
  if (result.error === undefined || result.error === null) return { state: result.state, events: result.events };
  return { state: input, events: [], error: result.error };
}

// The Duos bindings are in the module only in the dev server's build (`crates/wasm`'s `duos` feature).

/** A begun-able Duos game: two duels, seeded `<seed>:duel0` and `<seed>:duel1`. Throws on a deck it refuses. */
export function duosCreate(args: DuosCreateArgs): DuosState {
  return call("duosCreate", () => parsed<DuosState>(normal.duos_create(json(args))));
}

/** Both duels' setups, all four mulligans open at once (B1, B2). */
export function duosBegin(state: DuosState): DuosReduceResult {
  return call("duosBegin", () => duosReduceResult(normal.duos_begin(duosStateJson(state)), state));
}

/** One seat's action; an illegal one is refused in `error`, never thrown. */
export function duosReduce(state: DuosState, action: DuosAction): DuosReduceResult {
  return call("duosReduce", () => duosReduceResult(normal.duos_reduce(duosStateJson(state), json(action)), state));
}

/** Everything `seat` may do now: its duel's moves wrapped as `duel`, its passes, its concede. */
export function duosLegalActions(state: DuosState, seat: DuosSeat): DuosActionBody[] {
  return call("duosLegalActions", () => parsed<DuosActionBody[]>(normal.duos_legal_actions(duosStateJson(state), seat)));
}

/** The seat's `DuosView`: its own duel, its teammate's from the teammate's seat, both teams' life (B23). */
export function duosViewFor(state: DuosState, seat: DuosSeat): DuosView {
  return call("duosViewFor", () => parsed<DuosView>(normal.duos_view_for(duosStateJson(state), seat)));
}

// the practice session (#3099)

/**
 * One call of the practice session (`jackioh-shared`'s machine, the host contract): the caller holds the
 * `PracticeHost` as JSON and hands it back on every call. A refused start or resume is the returned `refused`;
 * only a call that does not parse throws.
 */
export function practiceCall(practice: PracticeCall): PracticeAnswer {
  return call("host", () => parsed<PracticeAnswer>(normal.host(json({ call: "practice", ...practice }))));
}

/** The practice session's numbers (`crates/shared/src/config.rs`, #3099). */
export type PracticeConstants = {
  PRACTICE_AI_CLOCK_MS: number;
  PRACTICE_LETHAL_HINT_CLOCK_MS: number;
  PRACTICE_REPLAYS_KEPT: number;
  /** R645: the page reads only how long a player's turn runs before `playerTurnLong` rolls. */
  AI_EMOTE: { longTurnMs: number };
};

let practiceConstantsCache: PracticeConstants | null = null;

export function practiceConstants(): PracticeConstants {
  return call("constants", () => {
    practiceConstantsCache ??= parsed<PracticeConstants>(normal.constants());
    return practiceConstantsCache;
  });
}

/** Daily games' numbers (`crates/shared/src/config.rs`, #3727). */
export type DailyConstants = {
  MS_PER_HOUR: number;
  MS_PER_DAY: number;
  /** In days, shortest first. */
  DAILY_TIME_PER_MOVE_DAYS: readonly number[];
  DAILY_CHALLENGE_TTL_DAYS: number;
  DAILY_SEEK_TTL_DAYS: number;
  DAILY_MAX_ACTIVE_GAMES: number;
  DAILY_REMINDER_HOURS: number;
  DAILY_EMAIL_MIN_GAP_HOURS: number;
  /** Under this many hours left, a move's time shows in the urgent color. */
  DAILY_URGENT_HOURS: number;
  DAILY_RECENT_FINISHED: number;
};

let dailyConstantsCache: DailyConstants | null = null;

export function dailyConstants(): DailyConstants {
  return call("constants", () => {
    dailyConstantsCache ??= parsed<DailyConstants>(normal.constants());
    return dailyConstantsCache;
  });
}

let keywordLineOrderCache: readonly KeywordKind[] | null = null;

/** §6.1 R4747000: the keyword line's one display order (`KEYWORD_LINE_ORDER`), first to last. */
export function keywordLineOrder(): readonly KeywordKind[] {
  return call("constants", () => {
    keywordLineOrderCache ??= parsed<{ KEYWORD_LINE_ORDER: readonly KeywordKind[] }>(normal.constants()).KEYWORD_LINE_ORDER;
    return keywordLineOrderCache;
  });
}

// the AI (SURFACE §9)

export function aiToAct(state: GameState, seat: PlayerId): boolean {
  return call("aiToAct", () => normal.ai_to_act(stateJson(state), seat));
}

export type StreamAt = { rngSeed: string; rngCursor: number };

/** `difficulty`: in Jlore Jlards, the strength to play at, whose budget it is (R10374003). */
export type DecideRequest = StreamAt & { budget?: SearchBudget; difficulty?: Difficulty };

export type DecideResult = { decision: Decision | null; rngCursor: number };

/**
 * One AI decision. `deadlineMs` is a `Date.now()` time after which the search answers with its best
 * so far; 0 or less is no clock, so the decision depends only on the state, the stream and the budget.
 */
export function decide(state: GameState, seat: PlayerId, request: DecideRequest, deadlineMs: number): DecideResult {
  return call("decide", () => parsed<DecideResult>(normal.ai_decide(stateJson(state), seat, json(request), deadlineMs)));
}

/**
 * R2102000: whether `seat` has a sure win this turn by what it can see (`jackioh_ai::lethal_hint`).
 * `deadlineMs` is a `Date.now()` time, as `decide`'s is: a check still running past it says no; 0, no clock.
 */
export function lethalHint(state: GameState, seat: PlayerId, deadlineMs: number): boolean {
  return call("lethalHint", () => normal.lethal_hint(stateJson(state), seat, deadlineMs));
}

/** `buildAiDeck`'s options as they cross (`AiDeckOptions` plus the stream and the size). */
export type AiDeckRequest = StreamAt & {
  size: number;
  /** Default the shadow ban; [] for a human's random deck. */
  banned?: readonly string[];
  /** The seat's handicap manaCap; default MAX_MANA. */
  manaCap?: number;
  /** A tag to lean on; absent = roll one, null = none. */
  theme?: string | null;
  /** Ids forced in (the sweep). */
  include?: readonly string[];
  /** R390: these ids' weights multiplied by `by`. */
  boost?: { ids: readonly string[]; by: number };
  /** R1370: a set at least `AI_DECK.leanMinShare` of the deck comes from; absent, none. */
  leanSet?: SetName;
  /** R1390: the sets the draw never deals from; default the AI's soft gate, [] for a human's random deck. */
  gatedSets?: readonly SetName[];
  /** R9288000: a player's random deck, primed by its first cards. */
  primed?: boolean;
};

export function buildAiDeck(request: AiDeckRequest): { deck: string[]; rngCursor: number } {
  return call("buildAiDeck", () => parsed<{ deck: string[]; rngCursor: number }>(normal.build_ai_deck(json(request))));
}

/** §10.7's random policy (`subsystems.chooseAction`), drawing from `(rngSeed, rngCursor)`. */
export function chooseAction(state: GameState, seat: PlayerId, stream: StreamAt): { action: ActionBody | null; rngCursor: number } {
  return call("chooseAction", () =>
    parsed<{ action: ActionBody | null; rngCursor: number }>(normal.choose_action(stateJson(state), seat, stream.rngSeed, stream.rngCursor)),
  );
}

/** ME-CRAFT (Meditative #17, R880): the engine's verdict on a recipe, so the client decides nothing (rule 7). */
export function craftPreview(
  recipe: CraftRecipe,
  cost: number,
  prompt: Pick<PendingPromptView, "craftMode" | "craftOffer"> = {},
): CraftPreview {
  // R1563007: the open prompt's mode and offer, so the verdict is the one its answer gets.
  const slice = { craftMode: prompt.craftMode, craftOffer: prompt.craftOffer };
  return call("craftPreview", () => parsed<CraftPreview>(normal.craft_preview(json(recipe), cost, json(slice))));
}

/** R6823000: the shadow-ban sweep's verdict on a card (`jackioh_ai::SweepStanding`), worst last. */
export type SweepStanding = "clear" | "watched" | "lifted" | "banned";

/**
 * R6823000: a card's AI competence (`jackioh_ai::AiCompetence`, SPEC §9.11): `percent` out of 100, less
 * `levelPenalty` for its complexity `level` and `sweepPenalty` for the sweep's verdict.
 */
export type AiCompetence = {
  percent: number;
  level: Complexity;
  levelPenalty: number;
  sweep: SweepStanding;
  sweepPenalty: number;
};

/** R6823000: `cardId`'s AI competence as the AI crate reads it, or null for a definition with no figure. */
export function aiCompetence(cardId: string): AiCompetence | null {
  return call("aiCompetence", () => parsed<AiCompetence | null>(normal.ai_competence(cardId)));
}

/** The deck builder's numbers (`AI_DECK`, §9.9, R1370). */
export type AiDeckConstants = {
  curve: Record<"0-1" | "2" | "3" | "4+", number>;
  curveShiftPerMana: number;
  curveTolerance: number;
  minUnitShare: number;
  themeChance: number;
  minThemeSize: number;
  themeBoost: number;
  themeMinShare: number;
  curveBoost: number;
  curveOverflow: number;
  unitBoost: number;
  uncastable: number;
  costSlack: number;
  minPool: number;
  /** R1370: a deck that leans on a set holds at least ceil(size × leanMinShare) of its cards. */
  leanMinShare: number;
  /** R1370: weight for a card of the leaned set while the deck is short of it. */
  leanBoost: number;
  /** R817000: a random deck holds at most this many Quickdraw cards. */
  maxQuickdraw: number;
  /** R9288000: a primed deck's primers, with no lean and beside one. */
  primers: number;
  primersLeaning: number;
  /** R9288000: a primed family is likelier until the deck holds this many of its cards. */
  primedCards: number;
  /** R9288000: how many sets' worth of weight it has until then. */
  primedBoost: number;
};

export type AiConstants = {
  AI_BUDGET: SearchBudget;
  AI_GATE_BUDGET: SearchBudget;
  SHADOW_BAN_IDS: readonly string[];
  /** #1113: SHADOW_BAN_IDS as it stood when the fixtures were dealt. */
  FIXTURE_BANNED_IDS: readonly string[];
  /** R5678004: the sets the frozen fixture pool never deals from, whatever the live gate. */
  FIXTURE_GATED_SETS: readonly SetName[];
  AI_DECK: AiDeckConstants;
};

let constantsCache: AiConstants | null = null;

/** The AI's budgets, its shadow-ban ids and its deck builder's numbers, as the Rust AI states them. */
export function aiConstants(): AiConstants {
  return call("constants", () => {
    constantsCache ??= parsed<AiConstants>(normal.constants());
    return constantsCache;
  });
}

/** The engine's tables the web's tests read through `subsystems`. */
export type EngineTables = {
  chaosEffects: readonly { label: string }[];
  chaosPlusEffects: readonly { label: string }[];
  chaosMedEffects: readonly { label: string }[];
  heroPowerNames: readonly string[];
  heroPowers: readonly {
    name: string;
    x: number;
    title: string;
    radiantTitle: string;
    label: string;
    radiantLabel: string;
  }[];
};

let tablesCache: EngineTables | null = null;

export function engineTables(): EngineTables {
  return call("engineTables", () => {
    tablesCache ??= parsed<EngineTables>(normal.engine_tables());
    return tablesCache;
  });
}

// the validator (SPEC §9.4: one module, client and server)

export type ValidatorCall =
  | "validateDeck"
  | "validateTrio"
  | "validateLoadout"
  | "checkDeckDraft"
  | "checkTrioDraft"
  | "checkImportRoom"
  | "trioConflicts"
  | "normalizeName";

/** One validator call: the TypeScript function's argument in, its result out (`wire/validator.ts`). */
export function validator<T>(name: ValidatorCall, input: unknown): T {
  return call(name, () => parsed<T>(normal.validator(name, json(input))));
}

// the ladder bots' decisions, and the practice AI's persona (#3103, R5269000: `jackioh-shared`'s bots)

/** `jackioh-shared`'s bot boundary: `BotCall` in, `BotAnswer` out. The practice page rolls its AI's persona through it (R5269000). */
export function bots(request: BotCall): BotAnswer {
  return call("bots", () => parsed<BotAnswer>(normal.bots(json(request))));
}

// Battlegrounds (docs/battlegrounds.md BG16)

/**
 * One call of the mode (`crates/run/src/battlegrounds/call.rs`), a refusal an answer like any other. One function
 * for all of them keeps this module, which every page loads, small.
 */
export function battlegrounds(request: BgCall): BgAnswer {
  return call("battlegrounds", () => parsed<BgAnswer>(normal.battlegrounds(json(request))));
}

// what a card face prints (#3106: `jackioh-shared`'s face model, in the reader's words)

/**
 * R9596000: gives the module a language that is not compiled in, now or as it arrives, before its first face. One the
 * module refuses (its data is from another build) leaves that language's cards in English.
 */
export function loadLanguage(language: string): void {
  whenWasmLoaded(() => {
    try {
      normal.load_language(language);
    } catch (cause) {
      console.error("the engine refused a language's card words", cause);
    }
  });
}

/**
 * One call of the face model (`crates/shared/src/face`): the locale is an argument, so the answer is final text
 * for the reader's language. It runs on the normal module whichever the engine calls use: a face holds no custom card.
 */
export function face(request: FaceCall): FaceAnswer {
  return call("face", () => parsed<FaceAnswer>(normal.face(json(request))));
}

// the game log's lines (#3108: `jackioh-shared`'s log, in the reader's words)

/** One call of the game log (`crates/shared/src/log`): each line is final text as spans for the reader's language. */
export function gameLog(request: LogCall): LogAnswer {
  return call("gameLog", () => parsed<LogAnswer>(normal.game_log(json(request))));
}
