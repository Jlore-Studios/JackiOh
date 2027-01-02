// Play hub (SPEC §9.5; R253, R257, R258, R259, R264, R330, R505, R612, R661, R765, R1372, R640002, R3207000,
// R3207003, R3729000, R3729001, R3792000). Verdicts are UX only (CLAUDE.md rule 7); the server owns validation and
// matchmaking. Rank never exposes its hidden rating. R1578000, R3729000: /play is the hub every play mode starts
// from, its cards in three groups (`PlayHub.tsx`, the words `playModes.ts`'s); an Online card opens one panel
// (`QueuePanel.tsx`) with the deck or trio and Find a match, and the Private lobby card the private lobby's panels
// (`lobby/LobbyPanel.tsx`, R3730000). R3729001: while queued, the search shows in the shell's banner.

import { useCallback, useEffect, useEffectEvent, useLayoutEffect, useRef, useState, type ReactElement } from "react";

import {
  validateDeck,
  validateTrio,
  type CatalogSnapshot,
  type Collection,
  type LoadoutDeck,
  type LoadoutResult,
} from "@jackioh/validator";

import { QUEUE_POPULATION_POLL_SECONDS } from "@jackioh/server-config";
import {
  ApiRequestError,
  dequeue,
  enqueue,
  getCollection,
  getDecks,
  getMe,
  getOwnRank,
  ladderOfMode,
  type Ladder,
  type MeResponse,
  type ModeChoice,
  getPopulation,
  isQueueMode,
  type OwnRankResponse,
  type PopulationResponse,
  type QueueChoice,
  type QueueMode,
  type SavedDeck,
  type SavedTrio,
} from "../net/api.ts";
import { onWalletAnnounced } from "../economy/wallet.ts";
import { Dialog } from "../game/Dialog.tsx";
import { currentCatalog } from "../game/currentCatalog.ts";
import { collectionFrom } from "../game/deckbuilder/loadout.ts";
import { readPlayLean, writePlayLean } from "../game/LeanNewest.tsx";
import { readPlayFormat, writePlayFormat } from "../game/playFormat.ts";
import { useScreenAwake } from "../game/screenAwake.ts";
import {
  LOBBY_UNREACHABLE_AFTER_READS,
  MATCH_FOUND_STATUS,
  MODE_LABEL,
  forgetQueued,
  isUnreachableRead,
  markLeaveTooLate,
  readLeaveMark,
  liveGameOf,
  readQueued,
  readQueuedFormat,
  rememberQueued,
  settleLeaveMark,
  useQueueTicketWait,
  useLeaveTooLate,
  useQueued,
  type QueueTicketRead,
} from "../net/liveGame.ts";
export { LOBBY_UNREACHABLE_AFTER_READS };
import { FORMAT_ALL, FORMAT_RANDOM, type FormatPick } from "@jackioh/shared";
import { FormatBadge } from "../game/FormatPicker.tsx";
import { ModeArt } from "../modes/ModeArt.tsx";
import { WaitingLine } from "../modes/WaitingLine.tsx";
import { announceAccountChange, isFreshAccount, isUnauthorized, readFailureOf, type ReadFailure } from "../net/gate.ts";
import { useBattlegroundsOpen } from "../net/battlegroundsOpen.ts";
import { matchIdOf, navigate, paths, wardrobePath } from "../net/navigate.ts";
import { noteCasualGame } from "../net/casualGame.ts";
import { useGuestPlay, useGuestPlayAnswer } from "../net/guestPlay.ts";
import { agreedToCurrentTerms, isDeviceKey, readGuest } from "../net/guest.ts";
import { askBattlegroundsOpen } from "../net/battlegrounds.ts";
import { askJlardsOpen } from "../net/jlards.ts";
import { useJlardsOpen } from "../net/jlardsOpen.ts";
import { offeredMode, useOfferedModes } from "../net/queueModes.ts";
import { guestDecks, useGuestModes } from "../lobby/guest.tsx";
import { useFoundNavigation } from "../net/useFoundNavigation.ts";
import { LobbyPanel } from "../lobby/LobbyPanel.tsx";
import { useMenuShell } from "../shell/context.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { BackLink, followInApp } from "./nav.tsx";
import { ArrowIcon } from "./ArrowIcon.tsx";
import { OpponentLine } from "./GameBanner.tsx";
import { PlayAbout, PlayArt, PlayDetailSheet, useWideHub } from "./PlayDetail.tsx";
import { PlayHub } from "./PlayHub.tsx";
import { playCards, type PlayCard, type PlayCardId } from "./playModes.ts";
import { QueuePanel, Verdict, type QueuePicks } from "./QueuePanel.tsx";
import { playTestid, playWaitTestid } from "./playTestids.ts";
import { t, useLocale } from "../i18n/i18n.ts";
import { recentGamesWord } from "../game/countWords.ts";
import { attempt, messageOf } from "../net/errors.ts";
import { queueUnreachableWords, waitWords } from "../net/queueReadout.ts";
import { readStoredJson, setStored } from "../net/storage.ts";
import { useSocialReads } from "../together/socialPoll.ts";
import { choiceOf, pickDeck, pickTrio } from "../together/challengeChoice.ts";
import "../auth/tavern.css";
import "./lobby.css";
import "./play-hub.css";

/** Unit conversion, not configuration. */
const MS_PER_SECOND = 1000;

/** Browser-test contract (`playTestids.ts`, which has no imports); `e2e/support/testids.ts` mirrors these strings. */
export { playTestid, playWaitTestid };

const MODE_TESTID: Readonly<Record<QueueMode, string>> = {
  bo1: playTestid.modeBo1,
  bo3: playTestid.modeBo3,
  random: playTestid.modeRandom,
  jlards: playTestid.modeJlards,
};

export function playModeTestid(mode: QueueMode): string {
  return MODE_TESTID[mode];
}

/** `net/queueReadout.ts` words the expected wait, for the shell's banner too (R3729001); kept here for this file's importers. */
export { waitWords };

/** R640002: the games that ended in the last hour, bot games among them. */
export function recentGamesWords(games: number): string {
  return recentGamesWord(games);
}

/** `net/liveGame.ts` names the modes, for the shell's queue banner too (R3728002); kept here for this file's importers. */
export { MODE_LABEL };

export const PLAY_CHOICE_KEY = "jackioh.play.choice";

/** `crates/server/src/api/http.rs`'s code for a choice the validator refused (R253). */
const LOADOUT_INVALID = "loadout_invalid";

// Remembered choice

type StoredChoice = { mode?: QueueMode; deckId?: string; trioId?: string };

function readStoredChoice(): StoredChoice {
  return readStoredJson<StoredChoice>(
    PLAY_CHOICE_KEY,
    ({ mode, deckId, trioId }) => ({
      ...(isQueueMode(mode) ? { mode } : {}),
      ...(typeof deckId === "string" ? { deckId } : {}),
      ...(typeof trioId === "string" ? { trioId } : {}),
    }),
    () => ({}),
  );
}

function writeStoredChoice(choice: StoredChoice): void {
  // Remembering the choice is a convenience; a refusal costs nothing.
  setStored(PLAY_CHOICE_KEY, JSON.stringify(choice));
}

// Lobby reads

export type LobbyData = {
  decks: readonly SavedDeck[];
  trios: readonly SavedTrio[];
  /** A missing catalog skips the verdict. */
  catalog: CatalogSnapshot | null;
  /** A missing collection skips the verdict (L5). */
  collection: Collection | null;
};

type LobbyLoad = { kind: "loading" } | { kind: "ready"; data: LobbyData } | { kind: "failed"; failure: ReadFailure };

/**
 * A collection failure skips only the client verdict; the catalog is the one the client ships (game/currentCatalog.ts).
 * No token, a guest's (R10420003), reads nothing: a guest has neither decks nor a collection.
 */
export function useLobbyData(token: string | null): [LobbyLoad, () => void] {
  const [load, setLoad] = useState<LobbyLoad>({ kind: "loading" });
  const [round, setRound] = useState(0);
  useEffect(() => {
    if (token === null) return undefined;
    let canceled = false;
    Promise.all([
      attempt(() => getDecks(token)),
      attempt(() => getCollection(token))
        .then((collection): Collection | null => collectionFrom(collection.entries))
        .catch(() => null),
    ]).then(
      ([decks, collection]) => {
        if (canceled) return;
        setLoad({ kind: "ready", data: { decks: decks.decks, trios: decks.trios, catalog: currentCatalog(), collection } });
      },
      (cause: unknown) => {
        // R7364000, R192: the failure's kind and any stated wait go to the failed state.
        if (!canceled) setLoad({ kind: "failed", failure: readFailureOf(cause) });
      },
    );
    return () => {
      canceled = true;
    };
  }, [token, round]);
  const retry = useCallback((): void => {
    setLoad({ kind: "loading" });
    setRound((before) => before + 1);
  }, []);
  return [load, retry];
}

/** R253 client-only verdict; missing input has no verdict. */
export function verdictFor(
  mode: QueueMode,
  deck: SavedDeck | null,
  trio: SavedTrio | null,
  data: LobbyData,
): LoadoutResult | null {
  const { catalog, collection } = data;
  if (catalog === null || collection === null) return null;
  if (mode === "bo1") {
    if (deck === null) return null;
    return validateDeck({ deck: { name: deck.name, cards: deck.cards }, catalog, collection });
  }
  if (mode === "bo3") {
    if (trio === null) return null;
    // Missing trio slots are omitted (L1, R253).
    const decks: LoadoutDeck[] = [];
    for (const id of trio.deckIds) {
      const deck = id === null ? undefined : data.decks.find((saved) => saved.id === id);
      if (deck !== undefined) decks.push({ name: deck.name, cards: deck.cards });
    }
    return validateTrio({ decks, catalog, collection });
  }
  return null;
}

// Refusals

type LobbyError = {
  message: string;
  issues: readonly string[];
  seriesId: string | null;
  /** R1566000: the live co-op match an `already_in_match` refusal names (R1065000). */
  duosMatchId: string | null;
};

/** Keeps validator sentences verbatim. */
export function issueMessagesOf(details: unknown): string[] {
  if (!Array.isArray(details)) return [];
  const messages: string[] = [];
  for (const entry of details as unknown[]) {
    if (typeof entry !== "object" || entry === null) return [];
    const message = (entry as { message?: unknown }).message;
    if (typeof message !== "string") return [];
    messages.push(message);
  }
  return messages;
}

/** The id a refusal's `details` names under `key` (R264's series, R1065000's co-op match), or null. */
function detailIdOfError(cause: unknown, key: "seriesId" | "duosMatchId"): string | null {
  if (!(cause instanceof ApiRequestError)) return null;
  const details = cause.details;
  if (typeof details !== "object" || details === null) return null;
  const id = (details as Record<string, unknown>)[key];
  return typeof id === "string" && id.length > 0 ? id : null;
}

function errorOf(cause: unknown): LobbyError {
  return {
    message: messageOf(cause),
    issues:
      cause instanceof ApiRequestError && cause.code === LOADOUT_INVALID ? issueMessagesOf(cause.details) : [],
    seriesId: detailIdOfError(cause, "seriesId"),
    duosMatchId: detailIdOfError(cause, "duosMatchId"),
  };
}

// The status line

/** The line under the header, worded at render so a language switch rewords it. */
type Status =
  | { kind: "queued"; mode: QueueMode }
  | { kind: "queueEnded" }
  | { kind: "found" }
  | { kind: "left" };

// Pairing watch

/** `liveGameOf`, as the rest of the client. R1566000: a co-op game is no pairing; the refusal links it. */
export function pairTargetOf(me: {
  currentMatchId: string | null;
  currentSeriesId?: string | null;
}): string | null {
  return liveGameOf(me)?.path ?? null;
}

export { MATCH_FOUND_STATUS, Verdict };

/**
 * R897000: explicit `false` only (`undefined` never ends a wait), and only of a wait this tab remembers (R765)
 * or one its Leave is waiting on (R9565000), which must end even where storage is blocked.
 */
function isTicketGone(queued: boolean | undefined, queueWait: boolean): boolean {
  return queued === false && (queueWait || readLeaveMark() !== null);
}

/**
 * Polls while waiting and reports a pairing once before navigating. R897000: a queue ticket the
 * server calls gone `QUEUE_ENDED_AFTER_READS` reads in a row ends the wait once instead. R3207003:
 * `known` is the account the gate read for this screen, which the first run takes as its mount read
 * when it is fresh and names no game. R3792000: returns whether the wait's reads have failed unreachable (a transport failure, a timeout or a 5xx answer)
 * `LOBBY_UNREACHABLE_AFTER_READS` times in a row; the first read the server answered clears it.
 */
function useLobbyWatch(
  token: string,
  waiting: boolean,
  onPair: (target: string) => void,
  onQueueEnded: () => void,
  queueWait: boolean,
  known: MeResponse | undefined,
): boolean {
  // Prevents a slow response from navigating twice after a re-render.
  const navigated = useRef(false);
  // R897000: like `navigated`, but for the queue ending under the wait.
  const ended = useRef(false);
  /** R3207003: spent by the first tick, so a later tick (the wait starting or ending) reads for itself. */
  const gateMe = useRef(known);
  const paired = useRef(onPair);
  const queueEnded = useRef(onQueueEnded);
  useLayoutEffect(() => {
    paired.current = onPair;
    queueEnded.current = onQueueEnded;
  }, [onPair, onQueueEnded]);
  /** R3792000: consecutive reads that could not reach the server. */
  const failedReads = useRef(0);
  const [unreachable, setUnreachable] = useState(false);
  // Idle again: a later wait shows no unreachable notice until its own reads fail.
  const [wasWaiting, setWasWaiting] = useState(waiting);
  if (waiting !== wasWaiting) {
    setWasWaiting(waiting);
    if (!waiting) setUnreachable(false);
  }

  useEffect(() => {
    if (!waiting) {
      // Idle again: a later wait judges its own reads from nothing.
      ended.current = false;
      failedReads.current = 0;
    }
  }, [waiting]);

  /** Whether this mount began waiting: then the shared wait's own first tick reads. */
  const beganWaiting = useRef(waiting);

  // Check every mount so a reload after pairing cannot strand the player: a mount that began idle
  // reads once for a pairing (never counting an ended wait), while a mount that began waiting
  // leaves the read to the shared wait's first tick.
  useEffect(() => {
    if (beganWaiting.current) return;
    // R3207003: the first run starts from the account the gate read for this screen, when that
    // answer is fresh (inside READ_CACHE_FRESH_MS) and names no game. A kept answer the gate opened
    // on may be of any age, and one that names a game may have ended since (it must not send the
    // player back into it): both are read again.
    const handed = gateMe.current;
    gateMe.current = undefined;
    if (handed !== undefined && pairTargetOf(handed) === null && isFreshAccount(handed)) return;
    let canceled = false;
    attempt(() => getMe(token)).then(
      (answer) => {
        if (canceled || navigated.current || ended.current) return;
        const target = pairTargetOf(answer);
        if (target === null) return;
        navigated.current = true;
        paired.current(target);
      },
      () => undefined,
    );
    return () => {
      canceled = true;
    };
    // A new token reads again, as the watch's runs did; a wait starting later reads through the
    // shared wait instead, and gateMe is long spent by then.
  }, [token]);

  // R3205000: this wait keeps reading in a hidden tab, unlike the polls on `pollWhileVisible`: a queue
  // wait's reads keep its ticket alive (R897000). The pace, the hidden-tab reads and the
  // `QUEUE_ENDED_AFTER_READS` counting are the shared ticket wait's (`liveGame.ts`); the read, the
  // R3207003 gate skip, the unreachable counting, the pairing and the panel states stay this screen's.
  useQueueTicketWait(
    waiting,
    (isCurrent) => {
      // R3207003: the first tick starts from the account the gate read for this screen, when that
      // answer is fresh (inside READ_CACHE_FRESH_MS) and names no game. A kept answer the gate opened
      // on may be of any age, and one that names a game may have ended since (it must not send the
      // player back into it): both are read again. Check every mount so a reload after pairing cannot
      // strand the player.
      const handed = gateMe.current;
      gateMe.current = undefined;
      if (handed !== undefined && pairTargetOf(handed) === null && isFreshAccount(handed)) {
        return Promise.resolve<QueueTicketRead>(isTicketGone(handed.queued, queueWait) ? "gone" : "live");
      }
      const mark = readLeaveMark();
      return attempt(() => getMe(token)).then(
        (me) => {
          if (!isCurrent()) return "ignore" as QueueTicketRead;
          // R3792000: an answer of any kind proves the server was reached.
          failedReads.current = 0;
          setUnreachable(false);
          if (navigated.current || ended.current) return "ignore" as QueueTicketRead;
          const target = pairTargetOf(me);
          if (target !== null) {
            navigated.current = true;
            paired.current(target);
            return "ignore" as QueueTicketRead;
          }
          if (!waiting) return "ignore" as QueueTicketRead;
          settleLeaveMark(mark, me.queued);
          return (isTicketGone(me.queued, queueWait) ? "gone" : "live") as QueueTicketRead;
        },
        (cause: unknown) => {
          if (!isCurrent() || !waiting) return "ignore" as QueueTicketRead;
          // A guest's account that is gone ends the wait at the gate, which asks again (R10420000).
          if (isDeviceKey(token) && isUnauthorized(cause)) announceAccountChange();
          if (isUnreachableRead(cause)) {
            failedReads.current += 1;
            if (failedReads.current >= LOBBY_UNREACHABLE_AFTER_READS) setUnreachable(true);
          } else {
            // The server answered (a refusal: 4xx): reached, so the count starts again.
            failedReads.current = 0;
            setUnreachable(false);
          }
          return "ignore" as QueueTicketRead;
        },
      );
    },
    () => {
      ended.current = true;
      queueEnded.current();
    },
  );
  return waiting && unreachable;
}

// UI pieces

function Searching({ mode }: { mode: QueueMode }): ReactElement {
  return (
    <div className="play-search" data-testid={playTestid.searching} data-mode={mode}>
      <span className="play-search__beacon" aria-hidden="true">
        <span className="play-search__ring" />
        <span className="play-search__ring play-search__ring--late" />
      </span>
      <span className="play-search__text">
        {t("Looking for a {mode} opponent…", { mode: t(MODE_LABEL[mode]) })}
      </span>
    </div>
  );
}

// Route

/** R1578000: `null` is a visitor with no account, who reads nothing and is offered sign-in. */
export type PlayRouteProps = {
  token: string | null;
  /** R3207003: the account the gate read for this screen, so the lobby opens without reading it again. */
  me?: MeResponse;
  /** R10420000: draws its children for this device's guest, asking first where it must (`main.tsx`'s `GuestGate`). */
  asGuest?: AsGuest;
};

export type AsGuest = (gate: {
  key: GuestStart;
  ask: boolean;
  onSignIn: () => void;
  children: (account: { token: string; me: MeResponse }) => ReactElement;
}) => ReactElement;

/** Without a gate (a test of the hub alone) there is nobody to play as. */
const nobody: AsGuest = () => <Skeleton variant="panel" label={t("Loading…")} />;

/** R505 queue status carries no count. */
export function queuedStatus(): string {
  return t("We'll take you to your game from any screen.");
}

function statusWords(status: Status): string {
  switch (status.kind) {
    case "queued":
      return queuedStatus();
    case "queueEnded":
      return t("Your queue expired. Find a match to queue again.");
    case "found":
      return t(MATCH_FOUND_STATUS);
    case "left":
      return t("Left the queue.");
  }
}

/** A guest's Best of 1 names a ready-made deck where an account's names a saved one (R10418000). */
function withReadyDeck(choice: ModeChoice, guest: boolean): ModeChoice | { mode: "bo1"; readyDeck: string } {
  return guest && choice.mode === "bo1" ? { mode: "bo1", readyDeck: choice.deckId } : choice;
}

/** The ladders whose ranks the hub's cards show (R2778000): Jlore Jlards' is on its door. */
const LADDERS: readonly Ladder[] = ["constructed", "random"];

const NO_RANKS: Readonly<Record<Ladder, OwnRankResponse | null>> = { constructed: null, random: null, jlards: null };

/** A refusal, in the server's words, with the way to the series or the co-op game it names. */
function Refusal({ error }: { error: LobbyError }): ReactElement {
  return (
    <div className="notice" data-testid={playTestid.error} role="alert">
      {error.issues.length === 0 ? (
        <p>{t(error.message)}</p>
      ) : (
        <ul className="lobby-issues">
          {error.issues.map((issue, index) => (
            <li key={`${String(index)}-${issue}`}>{t(issue)}</li>
          ))}
        </ul>
      )}
      {error.seriesId === null ? null : (
        <a
          href={paths.series(error.seriesId)}
          data-testid={playTestid.seriesLink}
          onClick={followInApp(paths.series(error.seriesId))}
        >
          {t("Go to your series")}
          <ArrowIcon direction="forward" />
        </a>
      )}
      {error.duosMatchId === null ? null : (
        <a
          href={paths.duos(error.duosMatchId)}
          data-testid={playTestid.duosLink}
          onClick={followInApp(paths.duos(error.duosMatchId))}
        >
          {t("Go to your co-op game")}
          <ArrowIcon direction="forward" />
        </a>
      )}
    </div>
  );
}

/** R10420005: the head of a guest's hub: Play now, which needs no account, and Sign in beside it. */
function PlayNow({ disabled, onPlay }: { disabled: boolean; onPlay: () => void }): ReactElement {
  return (
    <section className="play-online play-online--signed-out" data-testid={playTestid.online} aria-labelledby="play-online-heading">
      <h2 id="play-online-heading" className="play-online__heading">
        {t("Play online")}
      </h2>
      <p>{t("Play someone right now, with no account. Both of you get a random deck, and no rank is at stake.")}</p>
      <div className="play-online__ways">
        <button type="button" className="button-primary play-cta" data-testid={playTestid.playNow} disabled={disabled} onClick={onPlay}>
          {t("Play now")}
        </button>
        <a className="button-secondary play-cta" href={paths.login} data-testid={playTestid.signIn} onClick={followInApp(paths.login)}>
          {t("Sign in")}
        </a>
      </div>
    </section>
  );
}

/** What a visitor pressed on the way in as a guest; `look` is one the device already knows, who pressed nothing yet. */
export type GuestStart = "look" | "now" | "casual" | "lobby";

function SignedOutPlay({ asGuest }: { asGuest: AsGuest }): ReactElement {
  useLocale();
  const [details, setDetails] = useState<PlayCard | null>(null);
  const answer = useGuestPlayAnswer(true);
  const guests = answer === true;
  const [start, setStart] = useState<GuestStart | null>(() => {
    const guest = readGuest();
    return guest !== null && agreedToCurrentTerms(guest) ? "look" : null;
  });
  const battlegrounds = useBattlegroundsOpen() === true;
  const jlards = useJlardsOpen() === true;
  // A guest's hub shows what an account opens, and no account read says whether these two are.
  useEffect(() => {
    if (!guests) return;
    askBattlegroundsOpen().catch(() => undefined);
    askJlardsOpen().catch(() => undefined);
  }, [guests]);
  if (start !== null) {
    return asGuest({
      key: start,
      ask: start !== "look",
      // A look finds the device's guest gone, or guest play off: the page stands as any visitor sees it.
      onSignIn: () => {
        if (start === "look") setStart(null);
        else navigate(paths.login);
      },
      children: ({ token, me }) => <OnlinePlay token={token} me={me} start={start} />,
    });
  }
  if (guests) {
    return (
      <div className="app-shell tavern lobby play-screen play-hub" data-testid={playTestid.screen}>
        <BackLink title={t("Play")} />
        <div className="play-body">
          <PlayNow
            disabled={false}
            onPlay={() => {
              setStart("now");
            }}
          />
          <PlayHub
            cards={playCards({ signedIn: false, guests, dailyWaiting: 0, battlegrounds, jlards })}
            lastMode={null}
            ranks={NO_RANKS}
            expectedWait={undefined}
            dailyWaiting={0}
            locked={false}
            onPick={() => undefined}
            onLobby={() => {
              setStart("lobby");
            }}
            onCasual={() => {
              setStart("casual");
            }}
            onDetails={setDetails}
          />
        </div>
        <PlayDetailSheet
          card={details}
          onClose={() => {
            setDetails(null);
          }}
        />
      </div>
    );
  }
  return (
    <div className="app-shell tavern lobby play-screen play-hub" data-testid={playTestid.screen}>
      <BackLink title={t("Play")} />
      <div className="play-body">
        <section
          className="play-online play-online--signed-out"
          data-testid={playTestid.online}
          aria-labelledby="play-online-heading"
        >
          <h2 id="play-online-heading" className="play-online__heading">
            {t("Play online")}
          </h2>
          {/* R10420004: not said before the server has answered; its line is held, so nothing below it moves. */}
          <p>{answer === null ? "\u00a0" : t("Sign in or create an account to play online.")}</p>
          <a
            className="button-primary play-cta"
            href={paths.login}
            data-testid={playTestid.signIn}
            onClick={followInApp(paths.login)}
          >
            {t("Sign in")}
          </a>
        </section>
        <PlayHub
          cards={playCards({ signedIn: false, dailyWaiting: 0 })}
          lastMode={null}
          ranks={NO_RANKS}
          expectedWait={undefined}
          dailyWaiting={0}
          locked={false}
          onPick={() => undefined}
          onLobby={() => undefined}
          onCasual={() => undefined}
          onDetails={setDetails}
        />
      </div>
      <PlayDetailSheet
        card={details}
        onClose={() => {
          setDetails(null);
        }}
      />
    </div>
  );
}

export default function PlayRoute({ token, me, asGuest = nobody }: PlayRouteProps): ReactElement {
  return token === null ? <SignedOutPlay asGuest={asGuest} /> : <OnlinePlay token={token} me={me} />;
}

/** R9987000: `mode`'s words and facts, as the hub's panel says them; the rank is the dialog's own line. */
function AboutMode({ cards, mode, wait }: { cards: readonly PlayCard[]; mode: QueueMode; wait: number | null }): ReactElement | null {
  const card = cards.find(({ action }) => action.kind === "queue" && action.mode === mode);
  return card === undefined ? null : <PlayAbout card={{ ...card, needs: null }} standing={{ mode, rank: null, wait }} />;
}

/** R3729000: what the hub has open over it: an Online card's panel (by mode), the Private lobby's, or nothing. */
type Panel = QueueMode | "casual" | "lobby" | null;

/** `start`: a guest's way in, done as the screen opens (R10420005); null for an account. */
function OnlinePlay({ token, me, start = null }: { token: string; me: MeResponse | undefined; start?: GuestStart | null }): ReactElement {
  useLocale();
  const guest = isDeviceKey(token);
  /** R3729001: inside the menus' shell the banner shows the search, so this screen draws none of its own while the tab remembers the queue. */
  const shell = useMenuShell();
  /** R765 resumes a queue left from another screen. */
  const [rejoined] = useState(readQueued);
  const [stored] = useState(readStoredChoice);
  // Queue state takes precedence over the saved choice.
  const [mode, setMode] = useState<QueueMode>(rejoined ?? stored.mode ?? "bo1");
  /** R3729000: the card marked "Last used": the mode the player queued or picked last, none for a player with no choice kept. */
  const [lastMode, setLastMode] = useState<QueueMode | null>(rejoined ?? stored.mode ?? null);
  const [panel, setPanel] = useState<Panel>(start === "casual" || start === "lobby" ? start : null);
  /** R9987000: the link card whose details a tap opened, on a window with no panel for them. */
  const [details, setDetails] = useState<PlayCard | null>(null);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState<Status | null>(() =>
    rejoined === null ? null : { kind: "queued", mode: rejoined },
  );
  const [error, setError] = useState<LobbyError | null>(null);
  const [waiting, setWaiting] = useState(rejoined !== null);
  /** R9562000: the tab could not remember this wait (blocked storage), so the app's own wake lock misses it. */
  const [unremembered, setUnremembered] = useState(false);
  const [population, setPopulation] = useState<PopulationResponse | null>(null);
  const [ranks, setRanks] = useState<Readonly<Record<Ladder, OwnRankResponse | null>>>(NO_RANKS);
  // #3727: the social read's count of the daily games waiting on the player (none signed out).
  const { dailyWaiting } = useSocialReads();
  const battlegroundsOpen = useBattlegroundsOpen() === true;
  const modes = useOfferedModes();
  const guests = useGuestPlay(false);
  const cards = playCards({ signedIn: !guest, guests: guests || guest, dailyWaiting, battlegrounds: battlegroundsOpen, jlards: modes.includes("jlards") });
  const guestModes = useGuestModes();
  const casualModes = guest ? guestModes : modes;
  // Casual keeps a mode of its own, so a game there moves neither the ranked pick nor its mark.
  const [casualPick, setCasualMode] = useState<QueueMode>("random");
  const casual = panel === "casual";
  const panelMode = casual ? casualPick : mode;
  // R9987000: with no panel beside the cards, the queue's dialog says what the mode is.
  const wide = useWideHub();

  const [deckId, setDeckId] = useState<string | null>(stored.deckId ?? null);
  const [trioId, setTrioId] = useState<string | null>(stored.trioId ?? null);
  const [lean, setLean] = useState(readPlayLean);
  const [format, setFormat] = useState(readPlayFormat);
  // R6371000: the pick the ticket was made with (the server names none), for the found line's badge.
  const [ticketFormat, setTicketFormat] = useState<FormatPick>(readQueuedFormat);

  const [lobby, retryLobby] = useLobbyData(guest ? null : token);
  const data = lobby.kind === "ready" ? lobby.data : null;
  // R10418000: a guest brings one of the ready-made decks, which are legal as they stand.
  const readyMade = guest ? guestDecks().decks.map((each) => ({ ...each, name: t(each.name) })) : null;
  const decks = readyMade ?? data?.decks ?? null;
  const deck = decks === null ? null : pickDeck(decks, deckId);
  const trio = data === null ? null : pickTrio(data.trios, trioId);
  const picked = choiceOf(panelMode, deck?.id ?? null, trio?.id ?? null, lean, format);
  const choice: QueueChoice | null = picked === null || !casual ? picked : { ...withReadyDeck(picked, guest), ranked: false };
  const verdict = data === null ? null : verdictFor(panelMode, deck, trio, data);

  // The readout is informational, never a blocker.
  const refreshPopulation = useCallback((): void => {
    // R10420005: the server answers a guest neither this nor a rank.
    if (isDeviceKey(token)) return;
    attempt(() => getPopulation(token)).then(setPopulation, () => undefined);
  }, [token]);
  // Keep setup locked during the found-status beat to avoid racing navigation.
  const [foundPath, setFoundPath] = useState<string | null>(null);
  const found = foundPath !== null;
  const foundTarget = useRef<string | null>(null);
  // Delay navigation so status paints; watcher and response share one target.
  useFoundNavigation(foundPath);
  /** R3729001: set by the code that forgets the queue itself, so the wait it ends is not taken for one ended elsewhere. */
  const ownForget = useRef(false);
  const goFound = useCallback((target: string): void => {
    if (foundTarget.current !== null) return;
    foundTarget.current = target;
    ownForget.current = true;
    forgetQueued();
    const matchId = matchIdOf(target);
    if (isDeviceKey(token) && matchId !== null) noteCasualGame(matchId);
    setPanel(null);
    setFoundPath(target);
    setStatus({ kind: "found" });
  }, [token]);
  // R897000: Find-a-match is the way back into a queue the server no longer holds. Only a wait this
  // tab remembers (R765) can end.
  const queued = useQueued();
  const queueWait = queued !== null;
  /** The banner draws from the tab's memory of the queue: with storage blocked it never shows, and this screen leaves the queue itself. */
  const ownSearch = shell === null || !queueWait;
  const onQueueEnded = useCallback((): void => {
    // R9565000: a wait that ends after a pressed Leave was left, not expired. Read before `forgetQueued` clears it.
    const pressedLeave = readLeaveMark() !== null;
    ownForget.current = true;
    forgetQueued();
    setWaiting(false);
    setStatus({ kind: pressedLeave ? "left" : "queueEnded" });
  }, []);
  const leaveTooLate = useLeaveTooLate();
  const unreachable = useLobbyWatch(token, waiting, goFound, onQueueEnded, queueWait, me);
  // R3729001: Cancel on the shell's banner forgets the queue from outside this screen, which ends the wait here
  // too. A wait this tab never remembered (blocked storage) has no banner to cancel, so it is never taken for one.
  const sawQueued = useRef(rejoined !== null);
  useEffect(() => {
    if (queued !== null) {
      sawQueued.current = true;
      return;
    }
    if (!sawQueued.current) return;
    sawQueued.current = false;
    if (ownForget.current) {
      ownForget.current = false;
      return;
    }
    if (!waiting || foundTarget.current !== null) return;
    setWaiting(false);
    setStatus({ kind: "left" });
  }, [queued, waiting]);
  useEffect(() => {
    refreshPopulation();
  }, [refreshPopulation]);
  // R3207000: while waiting, the readout is read again at its own pace; the read above is the mount's.
  // The wait's account read keeps SERIES_POLL_SECONDS (R897000), and this one holds no ticket.
  useEffect(() => {
    if (!waiting) return;
    const handle = setInterval(refreshPopulation, QUEUE_POPULATION_POLL_SECONDS * MS_PER_SECOND);
    return () => {
      clearInterval(handle);
    };
  }, [refreshPopulation, waiting]);

  // R5489000: a game that paid while the player was on the menus, announced on the wallet event.
  const [paidRound, setPaidRound] = useState(0);
  useEffect(() => onWalletAnnounced(() => setPaidRound((round) => round + 1)), []);

  // R2778000, R3729000: both ladders' ranks, read at mount, for the cards and the panel.
  // R5489000: read again once a game has paid (`paidRound`), since a rated game moves the rating.
  useEffect(() => {
    if (guest) return undefined;
    let canceled = false;
    for (const ladder of LADDERS) {
      attempt(() => getOwnRank(token, ladder)).then(
        (next) => {
          if (!canceled) setRanks((before) => ({ ...before, [ladder]: next }));
        },
        () => undefined,
      );
    }
    return () => {
      canceled = true;
    };
  }, [guest, token, paidRound]);

  // Persist the displayed IDs so stale saved choices are replaced.
  const deckShown = deck?.id;
  const trioShown = trio?.id;
  useEffect(() => {
    if (data === null) return;
    writeStoredChoice({
      mode,
      ...(deckShown === undefined ? {} : { deckId: deckShown }),
      ...(trioShown === undefined ? {} : { trioId: trioShown }),
    });
  }, [data, mode, deckShown, trioShown]);

  function run(work: () => Promise<void>): void {
    if (busy) return;
    setBusy(true);
    setError(null);
    work()
      .catch((cause: unknown) => {
        // A guest whose account is gone is asked again (R10420000), by the gate that let them in.
        if (guest && isUnauthorized(cause)) announceAccountChange();
        else setError(errorOf(cause));
      })
      .finally(() => {
        setBusy(false);
      });
  }

  function follow(answer: { matchId: string | null; seriesId: string | null }): boolean {
    if (typeof answer.matchId === "string" && answer.matchId.length > 0) {
      goFound(paths.match(answer.matchId));
      return true;
    }
    if (typeof answer.seriesId === "string" && answer.seriesId.length > 0) {
      goFound(paths.series(answer.seriesId));
      return true;
    }
    return false;
  }

  function onPick(picked: QueueMode): void {
    setMode(picked);
    setLastMode(picked);
    setError(null);
    setPanel(picked);
  }

  function enqueueWith(chosen: QueueChoice): void {
    run(async () => {
      const result = await enqueue(token, chosen);
      setTicketFormat(chosen.mode === "random" ? (chosen.format ?? FORMAT_ALL) : FORMAT_ALL);
      // The panel's work is done once the server took the ticket: the search shows in the banner (R3729001).
      setPanel(null);
      if (follow(result)) return;
      ownForget.current = false;
      setWaiting(true);
      rememberQueued(chosen.mode, Date.now(), chosen.mode === "random" ? (chosen.format ?? FORMAT_ALL) : FORMAT_ALL);
      setUnremembered(readQueued() === null);
      refreshPopulation();
      // R505, R640002: the status names the queue, never its readout.
      setStatus({ kind: "queued", mode: chosen.mode });
    });
  }

  function onEnqueue(): void {
    if (choice !== null) enqueueWith(choice);
  }

  /** R10420005: the shortest way into a game: Casual, All random, nothing to pick. */
  function onPlayNow(): void {
    setError(null);
    enqueueWith({ mode: "random", ranked: false });
  }
  const playNow = useEffectEvent(onPlayNow);
  const started = useRef(false);
  useEffect(() => {
    // The screen's own watch takes a guest with a game under way back to it, and a search under way goes on.
    if (start !== "now" || started.current || rejoined !== null || (me !== undefined && pairTargetOf(me) !== null)) return;
    started.current = true;
    playNow();
  }, [start, rejoined, me]);

  function onLeaveQueue(): void {
    run(async () => {
      const answer = await dequeue(token);
      if (!answer.cancelled) {
        // R9565000: nothing was canceled, maybe because a pairing came first (R167). The wait goes on: it finds
        // the game, or ends as left. It may have found it already, so no status or wait changes here.
        markLeaveTooLate();
        return;
      }
      ownForget.current = true;
      forgetQueued();
      setWaiting(false);
      setStatus({ kind: "left" });
    });
  }

  const noChoice = choice === null;
  const locked = waiting || found;
  const searching = waiting && !found;
  // R9562000: a remembered wait is the app's to keep lit, on every screen (`main.tsx`).
  useScreenAwake(unremembered && searching);
  const expectedWait = population?.expectedWaitSeconds;
  const games = population?.gamesLastHour ?? 0;
  const picks: QueuePicks = readyMade !== null
    ? { kind: "ready", decks: readyMade, trios: [], deck, trio: null }
    : lobby.kind === "ready" && data !== null
      ? { kind: "ready", decks: data.decks, trios: data.trios, deck, trio }
      : lobby.kind === "failed"
        ? {
            kind: "failed",
            failure: lobby.failure,
            retry: retryLobby,
          }
        : { kind: "loading" };
  const closePanel = (): void => {
    setPanel(null);
  };
  const artOf = (id: PlayCardId): ReactElement | null => {
    const card = cards.find((each) => each.id === id);
    return card === undefined ? null : <PlayArt card={card} />;
  };
  const refusal = error === null ? null : <Refusal error={error} />;
  const foundMatch = foundPath === null ? null : matchIdOf(foundPath);

  const waitingMode = status?.kind === "queued" ? status.mode : null;
  const statusLine =
    status === null ? null : (
      <p
        className={status.kind === "found" ? "notice play-status--found" : "notice"}
        data-testid={playTestid.status}
        role="status"
      >
        {statusWords(status)}
        {status.kind === "found" && foundMatch !== null ? (
          <>
            {" "}
            <OpponentLine matchId={foundMatch} />
          </>
        ) : null}
        {/* R6371000: a Random pick's draw is on the board; here only a format this player picked. */}
        {status.kind === "found" && ticketFormat !== FORMAT_ALL && ticketFormat !== FORMAT_RANDOM ? (
          <>
            {" "}
            <FormatBadge format={ticketFormat} testid={playTestid.foundFormat} />
          </>
        ) : null}
      </p>
    );

  return (
    <div
      className="app-shell tavern lobby play-screen play-hub"
      data-testid={playTestid.screen}
      data-waiting={locked ? "true" : "false"}
    >
      <BackLink title={t("Play")} />

      {/* One place for the status through the wait and the pairing, so a screen reader hears it change (R10049001). */}
      {statusLine === null ? null : (
        <div className="play-wait" data-testid={playTestid.wait} data-mode={waitingMode ?? undefined}>
          {waitingMode === null ? null : <ModeArt mode={waitingMode} />}
          <div className="play-wait__words">
            {waitingMode === null ? null : <WaitingLine mode={waitingMode} />}
            {statusLine}
          </div>
        </div>
      )}
      {unreachable ? (
        <p className="notice" data-testid={playTestid.unreachable} role="status">
          {queueUnreachableWords()}
        </p>
      ) : null}
      {panel === null ? refusal : null}
      <div className="play-body">
        {searching && ownSearch ? (
          <section className="play-searching" aria-label={t("Find a match")}>
            <Searching mode={waitingMode ?? mode} />
            <button
              type="button"
              className="link-button play-leave"
              data-testid={playTestid.leaveQueue}
              disabled={busy || found || leaveTooLate}
              aria-busy={leaveTooLate ? true : undefined}
              onClick={onLeaveQueue}
            >
              {t("Leave the queue")}
            </button>
          </section>
        ) : null}
        {games === 0 ? null : (
          <p className="lobby-note play-recent" data-testid={playTestid.recentGames}>
            {recentGamesWords(games)}
          </p>
        )}
        {guest ? <PlayNow disabled={locked || busy} onPlay={onPlayNow} /> : null}
        <PlayHub
          cards={cards}
          lastMode={guest ? null : lastMode}
          ranks={ranks}
          expectedWait={expectedWait}
          dailyWaiting={dailyWaiting}
          locked={locked}
          onPick={onPick}
          onLobby={() => {
            setError(null);
            setPanel("lobby");
          }}
          onCasual={() => {
            setError(null);
            setPanel("casual");
          }}
          onDetails={setDetails}
        />
        {guest ? null : <a className="play-wardrobe" href={wardrobePath("portrait")} data-testid={playTestid.wardrobe} onClick={followInApp(wardrobePath("portrait"))}>
          {t("Change what you wear")}
        </a>}
      </div>
      <PlayDetailSheet
        card={details}
        onClose={() => {
          setDetails(null);
        }}
      />

      {panel === "lobby" ? (
        <Dialog
          role="dialog"
          sheet
          title={t("Private lobby")}
          testid={playTestid.lobbyDialog}
          className="play-lobby-dialog"
          header={artOf("lobby")}
          onClose={closePanel}
          actions={[]}
        >
          <LobbyPanel format="duel" mode={guest ? "bo1" : offeredMode(mode, modes)} />
          <LobbyPanel format="coop" />
        </Dialog>
      ) : null}
      {panel !== null && panel !== "lobby" ? (
        <QueuePanel
          mode={panelMode}
          casual={
            casual
              ? {
                  modes: casualModes,
                  onMode: (next) => {
                    setCasualMode(next);
                    setError(null);
                  },
                }
              : null
          }
          ladder={ladderOfMode(panelMode)}
          rank={ranks[ladderOfMode(panelMode)]}
          picks={picks}
          lean={lean}
          format={format}
          verdict={verdict}
          locked={locked}
          busy={busy}
          noChoice={noChoice}
          notice={refusal}
          art={artOf(panel)}
          about={wide || casual ? null : <AboutMode cards={cards} mode={panelMode} wait={expectedWait?.[panelMode] ?? null} />}
          onDeck={(id) => {
            setDeckId(id);
            setError(null);
          }}
          onTrio={(id) => {
            setTrioId(id);
            setError(null);
          }}
          onLean={(pick) => {
            setLean(pick);
            writePlayLean(pick);
            setError(null);
          }}
          onFormat={(pick) => {
            setFormat(pick);
            writePlayFormat(pick);
            setError(null);
          }}
          onFind={onEnqueue}
          onClose={closePanel}
        />
      ) : null}
    </div>
  );
}
