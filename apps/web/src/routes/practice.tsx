// `/practice`: a game against the AI, with no account and no server (SPEC §9.9, R187). The engine
// and the AI run in a Web Worker (`practice/host.ts`); this route holds only what the worker answers
// (CLAUDE.md rule 7), and the setup previews decks from the page's own catalog (#6060). The tutorial lives here too (SPEC §9.10): a lesson is a practice game whose
// config names it (`tutorial/start.ts`), at `/tutorial` (R8375000).
//
// The route is NOT gated. It asks for the account only to offer an active player's saved decks, to
// keep its tutorial progress on the account (R320, R321) and to earn with a free game; an anonymous
// visitor makes no request at all.
//
// URL params, all optional and dropped when invalid: `?seed=`, `?seat=`, `?difficulty=`, `?deck=`, `?lesson=`
// (on its own seed and seat, which `?seed=` and `?seat=` never override) and, outside a production build
// only, `?pace=fast` and `?aipool=fixture` (#1113, e2e).
//
// With no param that starts a game, a free game left in progress picks up where it was (R668); R765:
// one left with Save and leave waits on the setup's banner instead.
// Earning (SPEC §14.8, R1303000): an active account's free game from the setup or Play again plays
// on a server seed, with the last board the server kept (R1303003). Lessons, `?seed=` and
// the other URL games never ask. Nor does today's deal (R2882000), on its UTC day's own seed and seat.

import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactElement,
  type ReactNode,
} from "react";

import { FIXTURE_BANNED_IDS } from "@jackioh/ai";
import { DIFFICULTIES, JLARDS_COMPLEXITY_DEFAULT, type Difficulty } from "@jackioh/engine/config";
import { ECONOMY_LIVE } from "@jackioh/server-config";
import { FORMAT_ALL, LEAN_NEWEST, formatField, isFormatPick, isLeanPick } from "@jackioh/shared";
import type { ActionBody, CardDefs, FormatPick, LeanPick, PlayerId, PortraitId, SandboxOp } from "@jackioh/shared";

import { FullArtAllowed } from "../cards/fullArt.ts";
import { announceWallet } from "../economy/wallet.ts";
import { parseGameEconomy } from "../economy/xp.ts";
import Game from "../game/Game.tsx";
import { reducedMotionNow } from "../game/animations.ts";
import { getFxSettings } from "../fx/settings.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import { CatalogContext, lookupFromDefs } from "../game/catalog.ts";
import { ApiRequestError, ApiUnreachableError, getDecks, getMe, type DecksResponse, type MeResponse } from "../net/api.ts";
import { BackLayer } from "../net/backLayers.ts";
import { PRACTICE_EARNING_API, type PracticeEarningApi } from "../net/practice.ts";
import { useAccount, type Account } from "../net/gate.ts";
import { useLiveGame } from "../net/liveGame.ts";
import { useJlardsOpen } from "../net/jlardsOpen.ts";
import { navigate, paths, playSoloPath } from "../net/navigate.ts";
import { useMenuShell } from "../shell/context.ts";
import { GameBanner, LiveGameBanner, gameBannerTestid } from "./GameBanner.tsx";
import { BackLink } from "./nav.tsx";
import { PageTitle } from "./PageTitle.tsx";
import {
  PRACTICE_DEFAULT_DIFFICULTY,
  PRACTICE_PACING,
  PRACTICE_PACING_FAST,
  PRACTICE_PACING_REDUCED,
  PRACTICE_SEED_BYTES,
  PRACTICE_SEED_MAX_LENGTH,
  PRACTICE_SETUP_KEY,
  type PracticePacing,
} from "../practice/config.ts";
import { useBoardAnimating, useControllerState, usePacedTable } from "../practice/aiTable.ts";
import { createPracticeController, type PracticeController } from "../practice/controller.ts";
import { usePracticeDevHandle } from "../practice/devHandle.ts";
import { deckChoiceFromValue, deckChoiceValue, isAutostartDeckValue, isDeckValue } from "../practice/decks.ts";
import { earningText, seedRequestOf, type PracticeEarning } from "../practice/earning.ts";
import { createPracticeHost, type PracticeHost } from "../practice/host.ts";
import { registeredCatalog } from "../wasm/index.ts";
import { emoteHandField, pickedEmoteHand } from "../emotes/picked.ts";
import { practicePortraits, usePracticeEmotes } from "../practice/emotes.ts";
import { useFavoritePortrait } from "../emotes/favorite.ts";
import { randomDeckLean, type PracticeStartConfig } from "../practice/protocol.ts";
import { clearPracticeResume, readPracticeResumeState, writePracticeResume } from "../practice/resume.ts";
import { ModifierList } from "../game/ModifierList.tsx";
import { SANDBOX_HOLD, sandboxAction } from "../practice/sandbox.ts";
import { SandboxPanel } from "../practice/SandboxPanel.tsx";
import { PracticeLeave, type PracticeLeaveTo } from "../practice/PracticeLeave.tsx";
import { PracticeResult, outcomeOf } from "../practice/PracticeResult.tsx";
import ReplayPlayer from "../replay/ReplayPlayer.tsx";
import { complexityField, complexityOfText } from "../jlards/complexity.ts";
import { JlardsSetup } from "../jlards/JlardsSetup.tsx";
import { PracticeSetup, type PracticeSetupChoice } from "../practice/PracticeSetup.tsx";
import { useSavedDecks } from "../practice/savedDecks.ts";
import { practiceTestid } from "../practice/testids.ts";
import { ThinkIndicator } from "../practice/ThinkIndicator.tsx";
import { dailyDealConfig } from "../practice/todaysDeal.ts";
import { DIFFICULTY_LABEL } from "../practice/Tier.tsx";
import { talliesPractice } from "../practice/tally.ts";
import "../auth/tavern.css";
import "../practice/practice.css";
import { useSettingsAccountSync } from "../settings/accountSync.ts";
import { useSetting } from "../settings/store.ts";
import { useTutorialAccountSync, type TutorialAccountApi } from "../tutorial/accountSync.ts";
import { Coach } from "../tutorial/Coach.tsx";
import { missedOf, type LessonScript } from "../tutorial/coach.ts";
import { useTutorialDevHandle } from "../tutorial/devHandle.ts";
import { lessonById, nextLessonOf, type TutorialLesson } from "../tutorial/lessons.ts";
import { fieldGuideOf, lessonStatus, markFound, markLessonComplete, readTutorialProgress } from "../tutorial/progress.ts";
import { scriptFor } from "../tutorial/scripts/index.ts";
import { lessonStartConfig } from "../tutorial/start.ts";
import { createCoachTracker, silentScript, type CoachTracker } from "../tutorial/tracker.ts";
import { TutorialHud } from "../tutorial/TutorialHud.tsx";
import { TutorialPath } from "../tutorial/TutorialPath.tsx";
import { TutorialResult } from "../tutorial/TutorialResult.tsx";
import { readStoredJson, setStored } from "../net/storage.ts";
import { reloadPage } from "../net/update.ts";

/** The dev handle exists only outside a production build, like `window.__jackioh`. */
const DEV_ONLY = import.meta.env.MODE !== "production";

// URL params

type PracticeParams = {
  seed?: string;
  difficulty?: Difficulty;
  deck?: string;
  seat?: PlayerId;
  /** A tutorial lesson's id (`tutorial/lessons.ts`). */
  lesson?: string;
  /** R10807001: a level of Jlore Jlards, for its page alone. */
  complexity?: number;
  pace?: "fast";
  /** Issue #1113, e2e only: the seeded fixtures' pool. Dropped in a production build. */
  aipool?: "fixture";
};

function isDifficulty(value: unknown): value is Difficulty {
  return typeof value === "string" && (DIFFICULTIES as readonly string[]).includes(value);
}

/** Invalid values dropped. */
export function readPracticeParams(search: string): PracticeParams {
  const params = new URLSearchParams(search);
  const out: PracticeParams = {};

  const seed = params.get("seed");
  if (seed !== null && seed.length > 0 && seed.length <= PRACTICE_SEED_MAX_LENGTH) out.seed = seed;

  const difficulty = params.get("difficulty");
  if (isDifficulty(difficulty)) out.difficulty = difficulty;

  const deck = params.get("deck");
  if (deck !== null && isDeckValue(deck)) out.deck = deck;

  const seat = params.get("seat");
  if (seat === "p1" || seat === "p2") out.seat = seat;

  const lesson = params.get("lesson");
  if (lesson !== null && lessonById(lesson) !== undefined) out.lesson = lesson;

  const complexity = complexityOfText(params.get("complexity"));
  if (complexity !== null) out.complexity = complexity;

  if (params.get("pace") === "fast") out.pace = "fast";

  // Read at call time, not DEV_ONLY, so a test can stub MODE to production and watch it drop.
  if (import.meta.env.MODE !== "production" && params.get("aipool") === "fixture") out.aipool = "fixture";

  return out;
}

// seeds, seats, pacing and the remembered setup

function randomBytes(count: number): Uint8Array {
  return crypto.getRandomValues(new Uint8Array(count));
}

function randomPracticeSeed(): string {
  return [...randomBytes(PRACTICE_SEED_BYTES)].map((byte) => byte.toString(16).padStart(2, "0")).join("");
}

function randomSeat(): PlayerId {
  const [byte = 0] = randomBytes(1);
  return (byte & 1) === 0 ? "p1" : "p2";
}

function pacingFor(params: PracticeParams): PracticePacing {
  if (DEV_ONLY && params.pace === "fast") return PRACTICE_PACING_FAST;
  // The media query or either reduce setting: nothing animates, so there is nothing to wait for.
  return reducedMotionNow() ? PRACTICE_PACING_REDUCED : PRACTICE_PACING;
}

/**
 * `leanSet` is the "More cards from" pick (R1373, R924000), kept whichever deck was picked. A setup
 * kept before the picker holds R1373's `leanNewest`, read as "newest" when on. R6372000: `format` is the Format
 * pick, practice's own (R2031000, apart from the online pick), absent for All sets and for a setup kept before it.
 * R9143000: `deck` is random or a preset; a saved deck is `deckId`, and a place kept before that is ignored.
 */
type StoredSetup = { difficulty?: Difficulty; deck?: string; deckId?: string; leanSet?: LeanPick; format?: FormatPick };

function readStoredSetup(): StoredSetup {
  // A private window, blocked site data or malformed JSON: nothing is remembered.
  return readStoredJson<StoredSetup>(
    PRACTICE_SETUP_KEY,
    ({ difficulty, deck, deckId, leanSet, leanNewest, format }) => {
      const lean = isLeanPick(leanSet) ? leanSet : leanNewest === true ? LEAN_NEWEST : undefined;
      return {
        ...(isDifficulty(difficulty) ? { difficulty } : {}),
        ...(typeof deck === "string" && isAutostartDeckValue(deck) ? { deck } : {}),
        ...(typeof deckId === "string" && deckId !== "" ? { deckId } : {}),
        ...(lean === undefined ? {} : { leanSet: lean }),
        ...(isFormatPick(format) ? { format } : {}),
      };
    },
    () => ({}),
  );
}

/** R9143000: what the setup remembers of the deck: a saved one by its id, never its place in the list. */
function rememberedDeck(choice: PracticeSetupChoice): { deck: string } | { deckId: string } {
  return choice.deckId === undefined ? { deck: deckChoiceValue(choice.deck) } : { deckId: choice.deckId };
}

function writeStoredSetup(choice: PracticeSetupChoice): void {
  const lean = choice.leanSet ?? null;
  // Remembering the setup is a convenience; a refusal costs nothing.
  setStored(
    PRACTICE_SETUP_KEY,
    // R1373, R924000: the pick only when there is one; a setup without it reads as none.
    JSON.stringify({
      difficulty: choice.difficulty,
      ...rememberedDeck(choice),
      ...(lean === null ? {} : { leanSet: lean }),
      // R6372000: All sets is left off, as the wire leaves it.
      ...formatField(choice.format ?? FORMAT_ALL),
    }),
  );
}

function configFor(choice: PracticeSetupChoice, params: PracticeParams, favorite: PortraitId | null): PracticeStartConfig {
  // R2882000: today's deal is the UTC day's seed and seat on a random deck, whatever the URL or the deck picked;
  // never a sandbox or the fixture pool.
  const config: PracticeStartConfig =
    choice.dailyDeal === true
      ? dailyDealConfig(Date.now(), choice.difficulty, choice.leanSet ?? null)
      : {
          seed: params.seed ?? randomPracticeSeed(),
          difficulty: choice.difficulty,
          humanSeat: params.seat ?? randomSeat(),
          deck: choice.deck,
          // R6372000: the Format pick rides only with a Random deck; the machine resolves and deals it.
          ...(choice.deck.kind === "random" ? formatField(choice.format ?? FORMAT_ALL) : {}),
          // `EngineGate` (main.tsx) holds this screen until the module is loaded, so the binding is set.
          ...(params.aipool === "fixture" ? { aiBanned: [...FIXTURE_BANNED_IDS] } : {}),
          // R923000: a sandbox game.
          ...(choice.sandbox === true ? { sandbox: true } : {}),
        };
  // R642, R3976000: the portraits are dealt with the config, so the board draws them, the kept game's
  // summary holds them for its replay and a resume keeps them. R10041000: as it keeps the picked hand of emotes.
  return { ...config, portraits: practicePortraits(config, undefined, favorite), ...emoteHandField(pickedEmoteHand()) };
}

function lessonAutostartConfig(params: PracticeParams): PracticeStartConfig | null {
  const lesson = params.lesson === undefined ? undefined : lessonById(params.lesson);
  return lesson === undefined ? null : lessonStartConfig(lesson);
}

/** R8375000: `/practice?lesson=` goes to `/tutorial`, params kept. */
export function practiceLessonRedirect(search: string): string | null {
  return readPracticeParams(search).lesson === undefined ? null : `${paths.tutorial}${search}`;
}

/** `?difficulty=` with a `random` or `preset:` `?deck=` starts a game with no click. */
function autostartConfig(params: PracticeParams, favorite: PortraitId | null): PracticeStartConfig | null {
  if (params.difficulty === undefined || params.deck === undefined) return null;
  if (!isAutostartDeckValue(params.deck)) return null;
  const deck = deckChoiceFromValue(params.deck, null);
  if (deck === null) return null;
  return configFor({ difficulty: params.difficulty, deck }, params, favorite);
}

/** #10376: `?difficulty=` picks a strength, and with `?seed=` starts that very game with no click,
 * at `?complexity=`'s level or the whole mode, whatever this device picked last. */
function jlardsAutostartConfig(params: PracticeParams, favorite: PortraitId | null): PracticeStartConfig | null {
  if (params.difficulty === undefined || params.seed === undefined) return null;
  return configFor({ difficulty: params.difficulty, deck: { kind: "jlards", ...complexityField(params.complexity ?? JLARDS_COMPLEXITY_DEFAULT) } }, params, favorite);
}

// hooks

/**
 * The card data the setup previews decks with (#6060): the page's own catalog, which `EngineGate`
 * (`main.tsx`) has loaded before this route renders, so no worker boots for it; a started game
 * brings the same catalog, which wins once it has. A read that throws leaves the deck unpreviewed
 * and offers Try again (#1691).
 */
function useLobbyCatalog(
  wanted: boolean,
  known: CardDefs | null,
  read: () => CardDefs,
): { defs: CardDefs | null; failed: boolean; retry: () => void } {
  const [, setAttempt] = useState(0);
  let defs = known;
  let failed = false;
  if (defs === null && wanted) {
    try {
      defs = read();
    } catch {
      failed = true;
    }
  }

  /** #1691: Try again, which reads the catalog once more. */
  const retry = useCallback((): void => {
    setAttempt((before) => before + 1);
  }, []);

  return { defs, failed, retry };
}

// the route

/** #10376: `jlards` is a game of Jlore Jlards against the AI, at `/jlards/practice` (`jlards/JlardsRoutes.tsx`). */
export type PracticePage = "practice" | "tutorial" | "jlards";

/** The page whose game `config` is: the one that picks it up again as it arrives. */
function pageOf(config: PracticeStartConfig): PracticePage {
  return config.deck.kind === "jlards" ? "jlards" : "practice";
}

function pageTitleOf(page: PracticePage): string {
  switch (page) {
    case "tutorial":
      return t("Tutorial");
    case "jlards":
      return t("Jlore Jlards");
    case "practice":
      return t("Practice");
  }
}

export type PracticeRouteProps = {
  page?: PracticePage;
  /** default createPracticeHost */
  hostFactory?: () => PracticeHost;
  /** default by ?pace / reduced motion */
  pacing?: PracticePacing;
  /** default useAccount() */
  account?: Account;
  /** default getDecks */
  loadDecks?: (token: string) => Promise<DecksResponse>;
  /** default `GET`/`PUT /api/tutorial` (R320, R321) */
  tutorialAccount?: TutorialAccountApi;
  /** default the lessons' own coach scripts (`tutorial/scripts`) */
  coachScript?: (lessonId: string) => LessonScript | undefined;
  /** default `GET /api/auth/me`: R765's re-read of the player's live online game, for its banner */
  loadMe?: (token: string) => Promise<MeResponse>;
  /** R1303000: the seed and claim calls; default `PRACTICE_EARNING_API` while `ECONOMY_LIVE`, else none (null) */
  practiceEarning?: PracticeEarningApi | null;
  /** #6060: the catalog the setup previews decks with; default the page's own `registeredCatalog` */
  readCatalog?: () => CardDefs;
};

type ScreenProps = Omit<PracticeRouteProps, "account"> & { account: Account };

/** R7326001: inside the shell, whose status row has the live game. */
const NO_ACCOUNT: Account = { kind: "anonymous" };

function defaultHostFactory(): PracticeHost {
  return createPracticeHost();
}

/** The lobby screens are a centered column in the tavern, like `/play`; the game is the full-width board. */
function Shell({ variant, children }: { variant: "lobby" | "game"; children: ReactNode }): ReactElement {
  const shell = variant === "game" ? "app-shell app-shell--wide" : "app-shell tavern one-screen";
  return <div className={`${shell} practice practice--${variant}`}>{children}</div>;
}

/** The deal on its way: a game starting in the worker, or (R1303000) its seed being asked for. */
function LoadingScreen({ onBack, heading }: { onBack: () => void; heading: string }): ReactElement {
  return (
    <Shell variant="lobby">
      {/* A worker that never answers must not trap the page: back to the setup, which has its own
          way out (integration: every screen has a way back). */}
      <BackLink onPress={onBack} title={heading} />
      <div className="practice-stage">
        <div className="practice-shuffle" aria-hidden="true">
          <span />
          <span />
          <span />
        </div>
        <p className="practice-stage__status" data-testid={practiceTestid.loading} role="status">
          {t("Shuffling the decks…")}
        </p>
      </div>
    </Shell>
  );
}

function PracticeScreen({
  page = "practice",
  account,
  hostFactory,
  pacing,
  loadDecks,
  tutorialAccount,
  coachScript,
  loadMe,
  practiceEarning,
  readCatalog,
}: ScreenProps): ReactElement {
  const params = useMemo(() => readPracticeParams(window.location.search), []);
  const saved = useSavedDecks(account, loadDecks ?? getDecks);
  const activeToken = account.kind === "ready" && account.me.profile.status === "active" ? account.token : null;
  // R1303000: the seed and claim calls, read when they are made, so a prop change mid-game changes nothing.
  const earningApiNow = practiceEarning === undefined ? (ECONOMY_LIVE ? PRACTICE_EARNING_API : null) : practiceEarning;
  const earningApi = useRef<PracticeEarningApi | null>(earningApiNow);
  const earningToken = useRef(activeToken);
  useLayoutEffect(() => {
    earningApi.current = earningApiNow;
    earningToken.current = activeToken;
  }, [earningApiNow, activeToken]);
  // R321: an active account's tutorial progress is merged with this device's and kept level with it.
  useTutorialAccountSync(account, tutorialAccount);
  // R634: and so are its game settings.
  useSettingsAccountSync(account);

  // R10040000: brought by a deck with no hero of its own, and by a random one.
  const favorite = useFavoritePortrait();

  const resolveInitial = useCallback(
    (ignoreUrl: boolean) => {
      const stored = readStoredSetup();
      const urlDeck = ignoreUrl ? undefined : params.deck;
      return {
        difficulty: (ignoreUrl ? undefined : params.difficulty) ?? stored.difficulty ?? PRACTICE_DEFAULT_DIFFICULTY,
        deck: urlDeck ?? stored.deck ?? "random",
        // R9143000: the URL's deck wins, so the remembered id stays behind.
        ...(urlDeck === undefined && stored.deckId !== undefined ? { deckId: stored.deckId } : {}),
        leanSet: stored.leanSet ?? null,
        format: stored.format ?? FORMAT_ALL,
      };
    },
    [params],
  );
  const [initial, setInitial] = useState(() => resolveInitial(false));

  /**
   * R668: the free game this device left in progress, read once; a URL that starts a game wins. R8375000: none on
   * /tutorial, and R10376000: nor one of another mode than the page's, which its banner offers instead.
   */
  const [arrival] = useState(() => {
    const autostart =
      page === "tutorial"
        ? lessonAutostartConfig(params)
        : page === "jlards"
          ? jlardsAutostartConfig(params, favorite)
          : autostartConfig(params, favorite);
    const read = autostart === null ? readPracticeResumeState() : null;
    const kept = read !== null && pageOf(read.config) !== page ? { ...read, saved: true } : read;
    return { autostart, kept };
  });
  /** The game being picked up again (R668, R765); compared by identity with `game`. */
  const resumeFrom = useRef<PracticeStartConfig | null>(
    arrival.kept !== null && !arrival.kept.saved ? arrival.kept.config : null,
  );
  /** The game to play, fixed (seed and seat included) when it is chosen; null shows the setup. */
  const [game, setGame] = useState<PracticeStartConfig | null>(
    () => arrival.autostart ?? (arrival.kept !== null && !arrival.kept.saved ? arrival.kept.config : null),
  );
  /** R765: the game kept with Save and leave, which the setup's banner offers back; null when none. */
  const [savedGame, setSavedGame] = useState<PracticeStartConfig | null>(() =>
    arrival.kept !== null && arrival.kept.saved ? arrival.kept.config : null,
  );
  /** R765: the banner's Resume found nothing to fold, and the setup says so. */
  const [resumeLost, setResumeLost] = useState(false);
  /** R8807000: a pickup failed without refusing the game, which the banner still offers. */
  const [resumeUnopened, setResumeUnopened] = useState(false);
  /**
   * #7620: Try again on the failure screen, keyed by game so a stale retry never forces a
   * later game's branch. Bumping it re-runs the per-game effect on the identical config.
   */
  const [retry, setRetry] = useState<{ game: PracticeStartConfig | null; count: number }>({ game: null, count: 0 });
  /**
   * R6915000: a Save and leave (or Back from loading) the device could not keep, which the setup
   * says so Resume lasts only until reload. In memory only, like `resumeLost`: it needs no storage.
   */
  const [saveUnkept, setSaveUnkept] = useState(false);
  /** R7047000: the game whose start the device could not remember; held by its game, so no other inherits it. */
  const [unkeptStart, setUnkeptStart] = useState<PracticeStartConfig | null>(null);
  /** The live online game, for the banner beside the practice one (R765); the shell's status row has it (R3728002). */
  const inShell = useMenuShell() !== null;
  const liveGame = useLiveGame(inShell ? NO_ACCOUNT : account, loadMe ?? getMe);
  /** R7326001: the setup's dock for Start game. */
  const [startDock, setStartDock] = useState<HTMLDivElement | null>(null);
  const [controller, setController] = useState<PracticeController | null>(null);
  /** A lesson's coach, fed by the controller from its first snapshot on; null for a practice game. */
  const [tracker, setTracker] = useState<CoachTracker | null>(null);

  // Read when a game starts, so a prop change mid-game does not tear the game down.
  const factory = useRef(hostFactory ?? defaultHostFactory);
  const scripts = useRef(coachScript ?? scriptFor);
  /**
   * #6217: the setup boots one host while the player picks a deck and an opponent, so the
   * worker's boot and the engine's instantiation overlap the picking. Only when the setup
   * shows at mount: an autostarted or resumed game never shows it, and a return to the setup
   * after a game boots none (the mount effect runs once).
   */
  const [prebootAtMount] = useState(() => game === null);
  const prebooted = useRef<PracticeHost | null>(null);

  /** The last catalog a game brought, so the next setup screen previews decks without asking. */
  const [gameDefs, setGameDefs] = useState<CardDefs | null>(null);
  const lobbyCatalog = useLobbyCatalog(game === null, gameDefs, readCatalog ?? registeredCatalog);
  const pace = useRef(pacing ?? pacingFor(params));
  useLayoutEffect(() => {
    factory.current = hostFactory ?? defaultHostFactory;
    scripts.current = coachScript ?? scriptFor;
    pace.current = pacing ?? pacingFor(params);
  }, [hostFactory, coachScript, pacing, params]);

  // #6217: after the layout effect above, so the first host is made with the latest factory.
  useEffect(() => {
    if (!prebootAtMount) return undefined;
    const host = factory.current();
    prebooted.current = host;
    return () => {
      // Leaving the setup without starting gives the waiting host up; a claimed game nulled
      // the ref when it took the host, so this is a no-op once the game owns it.
      const pending = prebooted.current;
      prebooted.current = null;
      pending?.dispose();
    };
  }, [prebootAtMount]);

  useEffect(() => {
    if (game === null) return;
    // #6217: take the host the setup booted while it is still waiting; otherwise boot one now.
    const owned = prebooted.current;
    prebooted.current = null;
    const next = createPracticeController({ host: owned ?? factory.current(), pacing: pace.current });
    // Subscribed before `start` is sent, so the coach reads every snapshot (tutorial/tracker.ts).
    const lessonId = game.lesson;
    const coach =
      lessonId === undefined
        ? null
        : createCoachTracker(next, scripts.current(lessonId) ?? silentScript(lessonId), {
            known: fieldGuideOf(readTutorialProgress()),
            onFound: markFound,
          });
    setController(next);
    setTracker(coach);
    let current = true;
    // #7620: a retry restarts the identical config, never resuming: the kept save may be what failed.
    const retried = retry.game === game && retry.count > 0;
    if (!retried && resumeFrom.current === game) {
      // R7047000: a resume whose write lands clears the notice an earlier refused one raised.
      void next.resume(game).then((kept) => {
        if (current && kept && next.getState().phase !== "failed") setUnkeptStart(null);
      });
    } else {
      // R7047000: a start the device could not remember says so while the game plays on.
      void next.start(game).then((kept) => {
        if (current && !kept) setUnkeptStart(game);
      });
    }
    return () => {
      current = false;
      coach?.dispose();
      next.dispose();
      setController((current) => (current === next ? null : current));
      setTracker((current) => (current === coach ? null : current));
    };
  }, [game, retry]);

  const state = useControllerState(controller);
  // R668: a save the worker will not fold is no game to show a failure for: the player lands on the
  // setup. A failure once a resumed board is shown is reported like any other.
  const failedUnshown = state.phase === "failed" && state.snapshot === null && game !== null;
  /** R765: whether the resume in flight was asked for by the banner's Resume, which then says it failed. */
  const resumeAsked = useRef(false);
  /** R765: a resume given up with no board shown: kept as saved, the setup's banner offering it back. */
  const keepAsSaved = useCallback((resumed: PracticeStartConfig) => {
    resumeFrom.current = null;
    resumeAsked.current = false;
    // R6915000: as in Save and leave, the setup says when the device could not keep the game.
    const kept = writePracticeResume(resumed, { saved: true });
    setSaveUnkept(!kept);
    // R7047000: as in Save and leave, this write settles the start notice.
    setUnkeptStart(kept ? null : resumed);
    setSavedGame(resumed);
    setGame(null);
  }, []);
  const refused = state.refused;
  useEffect(() => {
    const resumed = resumeFrom.current;
    if (!failedUnshown || resumed === null || resumed !== game) return;
    // R8807000: only a refusal drops the game.
    if (!refused) {
      keepAsSaved(resumed);
      setResumeUnopened(true);
      return;
    }
    resumeFrom.current = null;
    setResumeLost(resumeAsked.current);
    resumeAsked.current = false;
    setGame(null);
  }, [failedUnshown, game, refused, keepAsSaved]);
  const startedDefs = state.defs;
  if (startedDefs !== null && startedDefs !== gameDefs) setGameDefs(startedDefs);
  // A callback ref held in state, so the watch starts when the board first renders, not before.
  const [boardRoot, setBoardRoot] = useState<HTMLDivElement | null>(null);
  // `?pace=fast` is e2e pacing: holding the AI for every voice line would only slow the spec.
  const held = DEV_ONLY && params.pace === "fast" ? null : controller;
  usePacedTable(boardRoot, controller, held);

  usePracticeDevHandle(controller);
  // The tutorial's handle for the e2e lesson spec, under the same rule.
  useTutorialDevHandle(tracker, game?.lesson ?? null);

  /** R2379000: the seed on its way back to the server, which the next seed request waits for. */
  const releasing = useRef<Promise<unknown>>(Promise.resolve());
  /** An earning game given up unclaimed gives its seed back; one that fails lapses after `PRACTICE_SEED_TTL_SECONDS`. */
  const releaseSeedOf = useCallback((left: PracticeStartConfig | null) => {
    const api = earningApi.current;
    const token = earningToken.current;
    if (left === null || left.earning !== true || api === null || token === null) return;
    releasing.current = api.release(token, left.seed).catch(() => undefined);
  }, []);

  /** R765: starting any game from here ends the one kept with Save and leave. */
  const dropSavedGame = useCallback(() => {
    releaseSeedOf(savedGame);
    clearPracticeResume();
    setSavedGame(null);
    setResumeLost(false);
    setResumeUnopened(false);
    setSaveUnkept(false);
  }, [savedGame, releaseSeedOf]);

  /** R1303000: what a game's claim earned, held by its game, so a Play again shows nothing of the last's. */
  const [earning, setEarning] = useState<{ game: PracticeStartConfig; earning: PracticeEarning } | null>(null);
  /** R1303000: the setup awaiting its server seed. Asks are numbered, so one given up or redone never starts. */
  const [seeding, setSeeding] = useState<PracticeStartConfig | null>(null);
  const seedAsks = useRef(0);
  /**
   * On a server seed when the account may earn (`seedRequestOf`) and the URL fixes no seed. A seed
   * the server will not issue, or that never comes, leaves the game to play as before, earning nothing.
   */
  const launch = useCallback(
    (config: PracticeStartConfig) => {
      seedAsks.current += 1;
      const api = earningApi.current;
      const token = earningToken.current;
      const request = params.seed === undefined ? seedRequestOf(config) : null;
      if (api === null || token === null || request === null) {
        setSeeding(null);
        setGame(config);
        return;
      }
      const ask = seedAsks.current;
      setSeeding(config);
      // R2379000: after any seed on its way back, so the place it frees counts for this one.
      releasing.current
        .then(() => api.requestSeed(token, request))
        .then(
          (issued) => {
            if (seedAsks.current !== ask) return;
            setSeeding(null);
            setGame({
              ...config,
              seed: issued.seed,
              earning: true,
              // R1303003: the board the server kept from the last paid game, which the claim folds with.
              ...(issued.lastBoard.length === 0 ? {} : { lastBoard: issued.lastBoard }),
            });
          },
          (error: unknown) => {
            if (seedAsks.current !== ask) return;
            setSeeding(null);
            setGame(config);
            // R2379000: the game says from its start that it earns nothing, in the server's words.
            const reason = error instanceof ApiRequestError || error instanceof ApiUnreachableError ? error.message : null;
            setEarning({ game: config, earning: { kind: "unearned", reason } });
          },
        );
    },
    [params],
  );
  /** Back while a seed is asked for gives the ask up. */
  const onBackFromSeeding = useCallback(() => {
    seedAsks.current += 1;
    setSeeding(null);
    setGame(null);
  }, []);

  const onStart = useCallback(
    (choice: PracticeSetupChoice) => {
      writeStoredSetup(choice);
      // The stored setup's mirror: the next setup screen mounts from this, and `onStart`
      // is its only writer, so after a Start the stored setup wins over the URL.
      setInitial({
        difficulty: choice.difficulty,
        deck: "random",
        ...rememberedDeck(choice),
        leanSet: choice.leanSet ?? null,
        format: choice.format ?? FORMAT_ALL,
      });
      dropSavedGame();
      launch(configFor(choice, params, favorite));
    },
    [params, favorite, dropSavedGame, launch],
  );

  /** #10376: only the strength is remembered (the level by its own key, R10807001), practice's own deck and format left as they were. */
  const onStartJlards = useCallback(
    (difficulty: Difficulty, complexity: number) => {
      setStored(PRACTICE_SETUP_KEY, JSON.stringify({ ...readStoredSetup(), difficulty }));
      setInitial((before) => ({ ...before, difficulty }));
      dropSavedGame();
      launch(configFor({ difficulty, deck: { kind: "jlards", ...complexityField(complexity) } }, params, favorite));
    },
    [params, favorite, dropSavedGame, launch],
  );

  /** A lesson always plays on its own seed and seat, from the path, the URL or its result dialog. */
  const onStartLesson = useCallback(
    (lesson: TutorialLesson) => {
      dropSavedGame();
      setGame(lessonStartConfig(lesson));
    },
    [dropSavedGame],
  );

  /** R765: the banner's Resume: the saved game picked up as a reload would pick it up (R668). */
  const onResume = useCallback(() => {
    if (savedGame === null) return;
    resumeFrom.current = savedGame;
    resumeAsked.current = true;
    // #7620: a later banner Resume resumes, even when this same game object was retried before.
    setRetry({ game: null, count: 0 });
    setSavedGame(null);
    setResumeLost(false);
    setResumeUnopened(false);
    setSaveUnkept(false);
    setGame(savedGame);
  }, [savedGame]);

  /** "New game" or "Main menu" mid-game asks first; the question belongs to its game, so no other inherits it. */
  const [leaveAskedFor, setLeaveAskedFor] = useState<{ game: PracticeStartConfig; to: PracticeLeaveTo } | null>(null);
  const onAskNewGame = useCallback(() => {
    if (game !== null) setLeaveAskedFor({ game, to: "setup" });
  }, [game]);
  const onAskMenu = useCallback(() => {
    if (game !== null) setLeaveAskedFor({ game, to: "menu" });
  }, [game]);
  const onStay = useCallback(() => {
    setLeaveAskedFor(null);
  }, []);

  // Leaving a game without saving it gives it up (R668, R765): no reload and no banner brings it back.
  const onNewGame = useCallback(() => {
    setLeaveAskedFor(null);
    clearPracticeResume();
    setGame(null);
  }, []);

  /**
   * #7620: Try again restarts the identical `game` on a fresh host and controller. The config
   * is reused as-is, so earning games keep their issued seed and request no new one, and lessons
   * retry the same lesson; the effect always `start()`s this branch, never `resume()`s.
   */
  const onRetry = useCallback(() => {
    if (game === null) return;
    resumeFrom.current = null;
    resumeAsked.current = false;
    setRetry((prev) => ({ game, count: prev.game === game ? prev.count + 1 : 1 }));
  }, [game]);

  /** #10378: a game of Jlore Jlards goes back to the mode's door, where the server has one. */
  const jlardsDoor = useJlardsOpen() === true && page === "jlards";
  /** #4742, R4742000: the main menu is the Play hub's Solo group, where Practice and the Tutorial are; every exit to it ends here. */
  const onMenu = useCallback(() => {
    setLeaveAskedFor(null);
    clearPracticeResume();
    navigate(jlardsDoor ? paths.jlards : playSoloPath());
  }, [jlardsDoor]);

  /**
   * R765: Save and leave keeps the game (the worker's save is already its last answer) and marks it
   * left on purpose, so the next `/practice` shows the setup with its banner instead of picking it up.
   */
  const onSaveAndLeave = useCallback(() => {
    if (leaveAskedFor === null) return;
    const { game: left, to } = leaveAskedFor;
    setLeaveAskedFor(null);
    // R6915000: when the device could not keep the game, stay on the setup so the notice is seen;
    // the in-memory banner still resumes it on this page.
    const kept = writePracticeResume(left, { saved: true });
    setSaveUnkept(!kept);
    // R7047000: a later write that lands clears the start notice; one the device refuses raises it.
    setUnkeptStart(kept ? null : left);
    if (to === "menu" && kept) {
      navigate(playSoloPath());
      return;
    }
    setSavedGame(left);
    setGame(null);
  }, [leaveAskedFor]);

  /** R2379000: Leave without saving gives the game up, and with it the seed it would have claimed on. */
  const onLeaveWithoutSaving = useCallback(() => {
    if (leaveAskedFor === null) return;
    releaseSeedOf(leaveAskedFor.game);
    if (leaveAskedFor.to === "menu") onMenu();
    else onNewGame();
  }, [leaveAskedFor, releaseSeedOf, onMenu, onNewGame]);

  /** Back from loading gives a start up; a resume is not the player's to lose (R765), so it is kept as saved. */
  const onBackFromLoading = useCallback(() => {
    if (game === null || resumeFrom.current !== game) {
      onNewGame();
      return;
    }
    keepAsSaved(game);
  }, [game, onNewGame, keepAsSaved]);

  /** "Leave tutorial" in the middle of a lesson asks first, as "New game" does. */
  const onAskExitLesson = useCallback(() => {
    if (game !== null) setLeaveAskedFor({ game, to: "lessons" });
  }, [game]);

  const onPlayPractice = useCallback(() => {
    setLeaveAskedFor(null);
    clearPracticeResume();
    navigate(paths.practice);
  }, []);

  // A free game comes back after a reload (R668), but a lesson does not (its coach reads the game
  // from the deal on), so leaving the page mid-lesson makes the browser ask first.
  const inProgress = game?.lesson !== undefined && state.phase === "playing";
  useEffect(() => {
    if (!inProgress) return;
    const onBeforeUnload = (event: BeforeUnloadEvent): void => {
      event.preventDefault();
      // Older engines show the prompt only when returnValue is set.
      event.returnValue = "";
    };
    window.addEventListener("beforeunload", onBeforeUnload);
    return () => {
      window.removeEventListener("beforeunload", onBeforeUnload);
    };
  }, [inProgress]);

  /** The same difficulty and deck again, with a fresh seed and seat (unless the URL fixes them); R2882000: today's deal deals today's again. */
  const onPlayAgain = useCallback(() => {
    if (game === null) return;
    const deck = game.deck;
    launch(
      configFor(
        {
          difficulty: game.difficulty,
          deck,
          // R2882000: today's deal again, the day's at the click, so past UTC midnight the new day's, on the same pick.
          ...(game.dailyDeal !== undefined && deck.kind === "random" ? { dailyDeal: true as const, leanSet: randomDeckLean(deck) } : {}),
          ...(game.sandbox === true ? { sandbox: true } : {}),
          // R6372000: the same format again; a Random format is drawn afresh on the new seed.
          ...(game.format === undefined ? {} : { format: game.format }),
        },
        params,
        favorite,
      ),
    );
  }, [game, params, favorite, launch]);

  /** The game whose result dialog the player closed to read the final board; null shows it. */
  const [resultClosedFor, setResultClosedFor] = useState<PracticeStartConfig | null>(null);
  /** R2379000's "won't earn" toast, acked per game; the toast is the board's notice until dismissed. */
  const [unearnedAckedFor, setUnearnedAckedFor] = useState<PracticeStartConfig | null>(null);
  /**
   * The game whose result dialog may open: it waits out the board's own game-over sequence rather
   * than cover it, and with no effects to watch (reduced motion, effects off, e2e pacing) opens at once.
   */
  const [resultReadyFor, setResultReadyFor] = useState<PracticeStartConfig | null>(null);
  // This game's own end: a Play again renders once with the old controller's finished state.
  const finished = state.config === game && state.snapshot?.view.result != null;
  const boardAnimating = useBoardAnimating(boardRoot);
  const lethalHintOn = useSetting("lethalHint");
  useEffect(() => {
    // The dialog opens once the board has settled, then `delay` more for Victory or Defeat.
    if (!finished || game === null || boardAnimating) return;
    const effectsOff = reducedMotionNow() || getFxSettings().intensity === "off";
    const delay = effectsOff ? 0 : (pace.current.resultDelayMs ?? 0);
    // Never open on this render's word alone: the board's queue starts in Game's layout effect, after
    // this one, so the timer checks the board itself (a mark found re-runs this via `boardAnimating`).
    const timer = setTimeout(() => {
      if (boardRoot?.querySelector("[data-animating]") != null) return;
      setResultReadyFor(game);
    }, delay);
    return () => {
      clearTimeout(timer);
    };
  }, [finished, game, boardAnimating, boardRoot]);
  /** R1303000: sends the game's claim and settles the dialog's earning line to what the server answers. */
  const sendClaim = useCallback((claimed: PracticeStartConfig, claiming: PracticeController, retried: boolean): void => {
    const settleTo = (next: PracticeEarning): void => {
      setEarning((current) => (current?.game === claimed ? { game: claimed, earning: next } : current));
    };
    setEarning({ game: claimed, earning: { kind: "pending" } });
    const api = earningApi.current;
    const token = earningToken.current;
    if (api === null || token === null) {
      settleTo({ kind: "unreachable" });
      return;
    }
    // Any failure is "unreachable": the dialog stays whole either way.
    claiming
      .claim()
      .then((claim) => api.claim(token, claim))
      .then(
        (answer) => {
          if (!answer.paid) {
            settleTo({ kind: "refused", reason: answer.reason, ...(retried ? { retried: true as const } : {}) });
            return;
          }
          // #1664: the game's Jlore is in the wallet now, and its tracks and quests are for the dialog to play.
          announceWallet();
          const economy = parseGameEconomy(answer);
          settleTo({
            kind: "paid",
            jlore: answer.jlore,
            xp: answer.xp,
            jloreCapped: answer.jloreCapped,
            ...(economy === null ? {} : { tracks: economy.tracks, quests: economy.quests }),
          });
        },
        () => {
          settleTo({ kind: "unreachable" });
        },
      );
  }, []);
  /** The game whose end was claimed, so each game is claimed once. */
  const claimedFor = useRef<PracticeStartConfig | null>(null);
  useEffect(() => {
    if (!finished || game === null || game.earning !== true || controller === null || claimedFor.current === game) return;
    claimedFor.current = game;
    sendClaim(game, controller, false);
  }, [finished, game, controller, sendClaim]);
  /** R1303000: the player's own Try again after an unreachable claim; the automatic claim above stays once per game. */
  const onRetryEarning = useCallback((): void => {
    if (game !== null && controller !== null) sendClaim(game, controller, true);
  }, [game, controller, sendClaim]);
  const onViewBoard = useCallback(() => {
    setResultClosedFor(game);
  }, [game]);
  const onShowResult = useCallback(() => {
    setResultClosedFor(null);
    setResultReadyFor(game);
  }, [game]);

  /** R768000: the replay watched from the result dialog (`share` opens it at the last turn's GIF). */
  const [watching, setWatching] = useState<{ game: PracticeStartConfig; share: boolean } | null>(null);
  const kept = state.config === game ? state.snapshot?.replay : undefined;
  const keptGame = kept?.game;
  const keptSteps = kept?.steps;
  // R3976000: the portraits the game was dealt with, the ones its board drew; the config's own object, so stable.
  const keptPortraits = game?.portraits;
  const replaySource = useMemo(
    () =>
      controller === null || keptGame === undefined || keptSteps === undefined
        ? null
        : controller.replaySource({ game: keptGame, steps: keptSteps, portraits: keptPortraits ?? null }),
    [controller, keptGame, keptSteps, keptPortraits],
  );
  const onWatchReplay = useCallback(() => {
    if (game !== null) setWatching({ game, share: false });
  }, [game]);
  const onShareLastTurn = useCallback(() => {
    if (game !== null) setWatching({ game, share: true });
  }, [game]);
  const onLeaveReplay = useCallback(() => {
    setWatching(null);
  }, []);

  const onAction = useCallback(
    (body: ActionBody) => {
      controller?.act(body);
    },
    [controller],
  );

  // R923000: a sandbox game's "Hold the AI's turn", released with the game.
  // Held for one game: a new controller or game config releases it.
  const sandboxConfig = state.config;
  const [heldFor, setHeldFor] = useState<{ controller: PracticeController; config: typeof sandboxConfig } | null>(null);
  const sandboxHeld = heldFor !== null && heldFor.controller === controller && heldFor.config === sandboxConfig;
  const onSandboxHold = useCallback(
    (held: boolean) => {
      setHeldFor(held && controller !== null ? { controller, config: sandboxConfig } : null);
      controller?.setHold(SANDBOX_HOLD, held);
    },
    [controller, sandboxConfig],
  );
  useEffect(() => {
    controller?.setHold(SANDBOX_HOLD, false);
  }, [controller, sandboxConfig]);
  const onSandboxTool = useCallback(
    (op: SandboxOp) => {
      controller?.act(sandboxAction(op));
    },
    [controller],
  );

  // R642–R645: the dealt portraits, the AI's persona and its replies; with no game it deals nothing.
  const emotes = usePracticeEmotes(state.config, state.snapshot, state.aiSeat, controller);

  const defs = state.defs;
  const lookup = useMemo(() => (defs === null ? null : lookupFromDefs(defs)), [defs]);

  // A lesson won is completed on this device (R294) the moment the view says so, whether or not its
  // result dialog is ever seen.
  const lesson = game?.lesson === undefined ? undefined : lessonById(game.lesson);
  const lessonResult = lesson !== undefined && state.config === game ? (state.snapshot?.view ?? null) : null;
  const wonLesson =
    lesson !== undefined && lessonResult?.result != null && lessonResult.result.winner === lessonResult.viewer
      ? lesson.id
      : null;
  useEffect(() => {
    if (wonLesson !== null) markLessonComplete(wonLesson);
  }, [wonLesson]);
  /** The path as it stood when this game started, so the result can say what the win opened. */
  const progressAtStart = useMemo(() => (game === null ? null : readTutorialProgress()), [game]);

  const pageTitle = pageTitleOf(page);
  if (seeding !== null) return <LoadingScreen onBack={onBackFromSeeding} heading={pageTitle} />;

  if (game === null) {
    return (
      <Shell variant="lobby">
        <BackLink to={jlardsDoor ? paths.jlards : paths.play} title={pageTitle} />
        <div className="one-screen__body one-screen__stack">
          {savedGame === null && liveGame === null && !resumeLost && !resumeUnopened && !saveUnkept ? null : (
            <div className="practice-banners">
              {savedGame === null ? null : (
                <GameBanner
                  testId={gameBannerTestid.practice}
                  title="Game in progress"
                  action={{ label: "Resume", testId: gameBannerTestid.practiceResume, onPress: onResume }}
                  data={{ difficulty: savedGame.difficulty }}
                >
                  {t("Your {difficulty} game against the AI is saved where you left it. Starting a new game ends it.", {
                    difficulty: t(DIFFICULTY_LABEL[savedGame.difficulty]),
                  })}
                </GameBanner>
              )}
              {saveUnkept ? (
                <p className="notice" data-testid={practiceTestid.resumeUnkept} role="status">
                  {t("This device couldn't keep the saved game, so Resume lasts only until you reload.")}
                </p>
              ) : null}
              {resumeLost ? (
                <p className="notice" data-testid={practiceTestid.resumeLost} role="status">
                  {t("Your saved game couldn't be picked up again, so it has been dropped.")}
                </p>
              ) : null}
              {resumeUnopened ? (
                <p className="notice" data-testid={practiceTestid.resumeUnopened} role="status">
                  {t("Your saved game couldn't be opened just now. Try Resume again.")}
                </p>
              ) : null}
              <LiveGameBanner game={liveGame} />
            </div>
          )}
          {page === "tutorial" ? (
            <TutorialPath onStart={onStartLesson} />
          ) : page === "jlards" ? (
            <JlardsSetup initial={initial.difficulty} complexity={params.complexity} onStart={onStartJlards} dock={startDock} />
          ) : (
            <>
              <PracticeSetup
                saved={saved}
                initial={initial}
                defs={lobbyCatalog.defs}
                defsFailed={lobbyCatalog.failed}
                onRetryDefs={lobbyCatalog.retry}
                onStart={onStart}
                dock={startDock}
              />
            </>
          )}
        </div>
        {/* R7326001: under the scrolling region, so it never covers the setup */}
        {page === "tutorial" ? null : <div className="practice-dock" ref={setStartDock} />}
      </Shell>
    );
  }

  if (state.phase === "failed") {
    return (
      <Shell variant="lobby">
        <div className="practice-stage">
          <PageTitle>{t("The practice game stopped")}</PageTitle>
          <p className="notice" data-testid={practiceTestid.error} role="alert">
            {t(state.failure ?? "Something went wrong while the game was running.")}
          </p>
          <button
            type="button"
            className="practice-play button-primary"
            data-testid={practiceTestid.retry}
            onClick={onRetry}
          >
            {t("Try again")}
          </button>
          {/* R9589000 */}
          <button
            type="button"
            className="practice-play button-primary"
            data-testid={practiceTestid.reload}
            onClick={() => reloadPage()}
          >
            {t("Reload")}
          </button>
          <button
            type="button"
            className="practice-play button-primary"
            data-testid={practiceTestid.newGame}
            onClick={onNewGame}
          >
            {t("New game")}
          </button>
        </div>
      </Shell>
    );
  }

  const snapshot = state.snapshot;
  const config = state.config;
  if (controller === null || snapshot === null || config === null || state.phase === "idle" || state.phase === "starting") {
    return <LoadingScreen onBack={onBackFromLoading} heading={pageTitle} />;
  }

  // The enemy hero's seat names the AI and the difficulty, composed from translated words
  // alone so no new dictionary entry is needed (R711000: every t() key needs a zh-CN entry).
  const enemyLabel =
    config.sandbox === true
      ? `${t("AI")} · ${t("Sandbox")}`
      : `${t("AI")} · ${t(DIFFICULTY_LABEL[config.difficulty])}`;

  if (watching !== null && watching.game === game && replaySource !== null) {
    const player = (
      <ReplayPlayer
        key={watching.share ? "share" : "watch"}
        source={replaySource}
        start={watching.share ? "last" : "first"}
        shareOnOpen={watching.share}
        onLeave={onLeaveReplay}
        // #3698: the live board's label, none for a lesson, which draws none live.
        {...(config.lesson === undefined ? { opponentLabel: enemyLabel } : {})}
      />
    );
    return (
      <Shell variant="game">
        {/* R4619000: Back means the replay's corner arrow; first, so what the replay opens is a layer above it. */}
        <BackLayer onClose={onLeaveReplay} />
        {lookup === null ? player : <CatalogContext.Provider value={lookup}>{player}</CatalogContext.Provider>}
      </Shell>
    );
  }

  const result = snapshot.view.result;
  const outcome = result === null ? null : outcomeOf(result, snapshot.view.viewer);
  // A game in progress is one tap from gone, so leaving it asks first; a finished one does not.
  const menuButtons = (
    <>
      <button
        type="button"
        className="control control-practice-new"
        data-testid={practiceTestid.newGame}
        aria-haspopup={result === null ? "dialog" : undefined}
        onClick={result === null ? onAskNewGame : onNewGame}
      >
        {t("New game")}
      </button>
      <button
        type="button"
        className="control control-practice-menu"
        data-testid={practiceTestid.menu}
        aria-haspopup={result === null ? "dialog" : undefined}
        aria-label={t("Main menu")}
        title={t("Main menu")}
        onClick={result === null ? onAskMenu : onMenu}
      >
        {t("Main menu")}
      </button>
    </>
  );
  const modifierCount = (snapshot.view.you.modifiers?.length ?? 0) + (snapshot.view.opponent.modifiers?.length ?? 0);
  // R7329000: "The AI is thinking…" is the turn plate's, so the status line is the modifiers' alone.
  const showStatus = modifierCount > 0;
  const unearned =
    earning !== null && earning.game === game && earning.earning.kind === "unearned" && unearnedAckedFor !== game
      ? earning.earning
      : null;
  // R7047000: only while the game is undecided; a finished game has nothing left to lose on a reload.
  const startUnkept = unkeptStart === game && result === null;
  const board = (
    // The result panel is practice's own dialog (PracticeResult), so the board keeps to its chip.
    // R345: a lesson keeps R82's automatic turn end on, since its coach is written around it, and its
    // mulligan picker the engine's instruction, which the lesson teaches.
    // R1108000: and no card on a lesson's board prints full art, whatever the Full-art cards setting.
    <FullArtAllowed allowed={config.lesson === undefined}>
      <Game
        view={snapshot.view}
        legal={snapshot.legal}
        onAction={onAction}
        error={snapshot.error}
        // R3477000: a lesson draws no attack outcome, so its trades stay the player's to find; its coach
        // reads the snapshot's forecast itself.
        forecast={config.lesson === undefined ? snapshot.forecast : undefined}
        resultForm="chip"
        emotes={emotes}
        // R639: a practice game is logged; a lesson is not, nor (R923000) a sandbox game, nor
        // (R2777003) one against Medium or Hard.
        trackStats={talliesPractice(config)}
        wearCosmetics
        // R1297000: a saved deck brings its own playmat, backdrop and card back.
        deckCosmetics={config.deck.kind === "saved" ? (config.deck.cosmetics ?? null) : null}
        {...(config.lesson === undefined ? {} : { autoEndTurn: true, lesson: true })}
        // R2291000: in every game against the AI (R2102000), unless the Lethal hint setting is off.
        lethalHint={lethalHintOn && snapshot.lethal === true}
        enemyLabel={config.lesson === undefined ? enemyLabel : undefined}
        controlExtras={config.lesson === undefined ? menuButtons : undefined}
        // #7906: a game's status and note come and go; the board keeps their lines (null), so neither's arrival resizes it.
        matchStatus={config.lesson !== undefined ? undefined : showStatus ? <ModifierList view={snapshot.view} opponentLabel={t("AI")} /> : null}
        turnNote={config.lesson !== undefined ? undefined : state.thinking ? <ThinkIndicator thinking /> : null}
        boardNotice={
          config.lesson === undefined && (unearned !== null || startUnkept) ? (
            <>
              {startUnkept ? (
                <p className="notice" data-testid={practiceTestid.startUnkept} role="status">
                  {t("This device couldn't keep this game, so a reload will lose it.")}
                </p>
              ) : null}
              {unearned === null ? null : (
                <p className="notice practice-unearned" data-testid={practiceTestid.unearned} role="status">
                  <span>{earningText(unearned)}</span>
                  <button type="button" aria-label={t("Dismiss")} onClick={() => setUnearnedAckedFor(game)}>
                    {t("Dismiss")}
                  </button>
                </p>
              )}
            </>
          ) : undefined
        }
        onOpenResult={config.lesson === undefined ? onShowResult : undefined}
        openResultTestId={practiceTestid.outcome}
        // §9.9, R188: the AI declines every draw offer at once, so a practice game draws no Offer draw.
        showOfferDraw={false}
      />
    </FullArtAllowed>
  );
  // The controller's config, so a screen that just asked for the next lesson labels the one it shows.
  const playing = config.lesson === undefined ? undefined : lessonById(config.lesson);
  const coached = playing !== undefined && tracker !== null ? { lesson: playing, tracker } : null;
  const nextLesson = coached === null ? undefined : nextLessonOf(coached.lesson.id);

  return (
    <Shell variant="game">
      {/* The board has no heading of its own; this names the screen for a screen reader's heading
          list, and draws nothing. */}
      <h1 className="tutorial-sr-only">
        {playing === undefined
          ? config.deck.kind === "jlards"
            ? t("Jlore Jlards")
            : t("Practice game")
          : t("Lesson {number}: {title}", { number: formatNumber(playing.number), title: t(playing.title) })}
      </h1>
      {coached !== null ? (
        <TutorialHud
          lesson={coached.lesson}
          tracker={coached.tracker}
          view={snapshot.view}
          humanSeat={config.humanSeat}
          aiSeat={state.aiSeat}
          thinking={state.thinking}
          outcome={outcome}
          onShowResult={onShowResult}
          onExit={result === null ? onAskExitLesson : onNewGame}
        />
      ) : null}
      {/* A lesson's coach is drawn over the board (a phone's panel under the HUD, tutorial/Coach.tsx; elsewhere a bubble):
          this is where the keyboard and a screen reader meet it. */}
      {coached === null ? null : <Coach tracker={coached.tracker} boardRoot={boardRoot} />}
      {/* `practice-table` holds the board and hands it the screen's height (practice.css, "the game
          screen"); the wrapper is also the root `useBoardBusy` watches. */}
      <div
        className="practice-board practice-table"
        ref={setBoardRoot}
        data-difficulty={config.difficulty}
        data-thinking={state.thinking ? "true" : "false"}
      >
        {lookup === null ? board : <CatalogContext.Provider value={lookup}>{board}</CatalogContext.Provider>}
      </div>
      {/* R923000: a sandbox game's dev tools, over the board's edge; while the game runs only. */}
      {config.sandbox === true && result === null ? (
        <SandboxPanel view={snapshot.view} defs={defs} held={sandboxHeld} onHold={onSandboxHold} onTool={onSandboxTool} />
      ) : null}
      {leaveAskedFor !== null && leaveAskedFor.game === game && result === null ? (
        <PracticeLeave
          to={leaveAskedFor.to}
          onStay={onStay}
          onLeave={onLeaveWithoutSaving}
          // R765: a free game may be kept; a lesson is never kept (R668), so it keeps its own flow.
          {...(leaveAskedFor.to === "lessons" ? {} : { onSaveAndLeave })}
        />
      ) : null}
      {result === null || resultClosedFor === game || resultReadyFor !== game ? null : coached !== null ? (
        <TutorialResult
          result={result}
          viewer={snapshot.view.viewer}
          lesson={coached.lesson}
          next={nextLesson}
          unlockedNow={
            nextLesson !== undefined && progressAtStart !== null && lessonStatus(progressAtStart, nextLesson) === "locked"
          }
          missed={missedOf(coached.tracker.script, coached.tracker.getState().coach)}
          onNext={() => {
            if (nextLesson !== undefined) onStartLesson(nextLesson);
          }}
          onRetry={() => {
            onStartLesson(coached.lesson);
          }}
          onBack={onNewGame}
          onPlayPractice={onPlayPractice}
          onMenu={onMenu}
          onViewBoard={onViewBoard}
        />
      ) : (
        <PracticeResult
          result={result}
          viewer={snapshot.view.viewer}
          difficulty={config.difficulty}
          title={pageTitleOf(pageOf(config))}
          onPlayAgain={onPlayAgain}
          onChangeSetup={onNewGame}
          onMenu={onMenu}
          onViewBoard={onViewBoard}
          {...(replaySource === null ? {} : { onWatchReplay, onShareLastTurn })}
          {...(earning === null || earning.game !== game ? {} : { earning: earning.earning })}
          onRetryEarning={onRetryEarning}
        />
      )}
    </Shell>
  );
}

function PracticeWithAccount(props: Omit<PracticeRouteProps, "account">): ReactElement {
  const account = useAccount();
  return <PracticeScreen {...props} account={account} />;
}

function LessonRedirect({ to }: { to: string }): null {
  useEffect(() => {
    navigate(to, { replace: true });
  }, [to]);
  return null;
}

export default function PracticeRoute(props: PracticeRouteProps): ReactElement {
  const [lessonRedirect] = useState(() =>
    props.page === "tutorial" ? null : practiceLessonRedirect(window.location.search),
  );
  if (lessonRedirect !== null) return <LessonRedirect to={lessonRedirect} />;
  // A component per source rather than a conditional hook: an injected account never touches the
  // session or the network.
  if (props.account !== undefined) return <PracticeScreen {...props} account={props.account} />;
  return <PracticeWithAccount {...props} />;
}
