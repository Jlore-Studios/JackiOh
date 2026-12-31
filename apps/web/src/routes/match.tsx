// `/match/<id>` — the networked board (BUILD M6-T4, SPEC §9.5): open the socket (`game/net.ts`),
// render whatever `PlayerView` came back through the hotseat's `Game.tsx`, and send clicks straight
// back out. CLAUDE.md rule 7: no rule is decided here, and nothing on screen comes from anywhere but
// the view.
//
// WHERE LEGALITY COMES FROM. The client never computes legality (BUILD M5-T2): the actor sends
// `legalActions` for this socket's own seat on the `view` frame (`ViewMessage` in
// `crates/server/src/actor/protocol.rs`). When it has never arrived (`net.ts` reports it) this file
// shows a loud notice, since prompts would still work and nothing else would: a silently dead board.
//
// THE CATALOG. A `CardView` carries no name (§10.8), and the specs find cards by name, so the board's
// `CatalogContext` is the catalog the client ships (`game/currentCatalog.ts`, §9.4, #1378), which asks
// the server nothing. A card the catalog lacks shows its `defId`, never a guessed name.

import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactElement } from "react";

import type { ActionBody, PlayerId, PlayerView } from "@jackioh/shared";

import Clock, { holdsSeat, turnKeyOf, useFrameFor, useSeatFrame } from "../game/Clock.tsx";
import ConfirmLeaveMatch from "../game/ConfirmLeaveMatch.tsx";
import ConnectionLine, { type ConnectionLineTestids } from "../game/ConnectionLine.tsx";
import { useScreenAwake } from "../game/screenAwake.ts";
import { connectionWords, watchersWords } from "../game/connectionWords.ts";
import Game from "../game/Game.tsx";
import { MainMenuButton } from "../game/MainMenuButton.tsx";
import { ModifierList } from "../game/ModifierList.tsx";
import { FormatBadge } from "../game/FormatPicker.tsx";
import { OnceRevealed, resultSaysOpponentLeft } from "../game/Result.tsx";
import { getAudioEngine } from "../audio/index.ts";
import { announceGamePaid } from "../economy/wallet.ts";
import XpReveal from "../economy/XpReveal.tsx";
import { useEmotes } from "../emotes/useEmotes.ts";
import { useSetting } from "../settings/index.ts";
import { useSideline } from "../sideline/useSideline.ts";
import { CatalogContext } from "../game/catalog.ts";
import { currentCatalogLookup } from "../game/currentCatalog.ts";
import {
  installDevHandle,
  awaitsYou,
  remainingMs,
  useMatch,
  viewDerivedState,
  type SocketFactory,
} from "../game/net.ts";
import { Loading, SITE_NAME, ShellPanel, documentTitleFor } from "../main.tsx";
import { t, useLocale } from "../i18n/i18n.ts";
import Username from "../auth/Username.tsx";
import { AutomatedSeatsLine } from "../bots/AutomatedBadge.tsx";
import { ReportBot, useReportBot } from "../bots/ReportBot.tsx";
import { getMatchRanks, type MatchRanksResponse } from "../net/api.ts";
import { BackLayer } from "../net/backLayers.ts";
import { saysWhatAnAccountKeeps } from "../net/casualGame.ts";
import { isDeviceKey } from "../net/guest.ts";
import { registerTitleOverride } from "../net/head.ts";
import { navigate, paths, useLeaveGuard } from "../net/navigate.ts";
import OpenedReplay from "../replay/OpenedReplay.tsx";
import { openOnlineMatchReplay } from "../replay/sources.ts";
import { rankCaption, rankShortWords } from "../rank/rank.ts";
import { MATCH_RANKS_READ_ATTEMPTS, MATCH_RANKS_RETRY_MS } from "../game/config.ts";
import RankCrest from "../rank/RankCrest.tsx";
import { ProfileFace } from "../profile/ProfileFace.tsx";
import { ResultSeats, rankMovesTestid } from "../rank/RankMoves.tsx";
import StreakFlame from "../rank/StreakFlame.tsx";
import { ShareWithFriend } from "../together/ShareReplay.tsx";
import { BackLink, followInApp } from "./nav.tsx";
import RematchButtons, { RematchWatcher } from "./Rematch.tsx";
import { SeriesBanner, SeriesContinue, useMatchSeries } from "./SeriesBanner.tsx";

const DEV_ONLY = import.meta.env.MODE !== "production";

/** R79: the seat an open prompt waits on, as the view says it (`PlayerView.pending`), or null. */
export function promptHolderOf(pending: PlayerView["pending"], viewer: PlayerId): PlayerId | null {
  if (pending === null) return null;
  return pending.forYou ? viewer : pending.pendingFor;
}

/** Chrome this route invented. None of it is in `e2e/support/testids.ts`; see the hand-off report. */
export const matchTestid = {
  /** The connection line in a player's words; the raw state rides on its `data-connection`. */
  status: "match-status",
  missingLegal: "missing-legal-frame",
  /** The panel shown before the first `view` frame lands. */
  connecting: "match-connecting",
  refused: "match-refused",
  /** #1599, #1899: the sentence that stands in for a socket closed for good (a voided match). */
  gone: "match-gone",
  /** The button that retries at once while the connection line says Reconnecting…. */
  reconnect: "match-reconnect",
  /** R3767000: the sentence for a game another tab or device took the seat of, before any view. */
  elsewhere: "match-elsewhere",
  /** R3767000: the button that takes the seat back, there and in the connection line. */
  playHere: "match-play-here",
  /** Both seats' visible ranks and whether this game moves them (R604, R612). */
  ranks: "match-ranks",
  /** R6371000: the format the game's random decks were dealt in, a badge on the board's rail (none for All sets). */
  format: "match-format",
  /** R6371000: the same badge in the result panel. */
  resultFormat: "match-result-format",
  /** R2388000: one seat's rank before → after in a ranked match's result panel (`data-seat`). */
  rankMove: rankMovesTestid.move,
  /** R10420006 */
  accountKeeps: "match-account-keeps",
  /** R768000: in a finished match's result panel, its replay from step 0. */
  watchReplay: "match-watch-replay",
  /** R768000: in a finished match's result panel, its last turn's GIF. */
  shareLastTurn: "match-share-last-turn",
  /** #936 B51: how many friends watch this match (`data-count`), shown while any do. */
  watchers: "match-watchers",
} as const;

/** The test ids the shared connection line carries on this route. */
const CONNECTION_TESTIDS: ConnectionLineTestids = {
  status: matchTestid.status,
  reconnect: matchTestid.reconnect,
  playHere: matchTestid.playHere,
};

export type MatchRouteProps = {
  matchId: string;
  /** The bearer token the gate already resolved; its replay's pages read the session's own (R194). */
  token: string;
  /** Test seam, passed straight to `net.ts`. Unused in the app. */
  socketFactory?: SocketFactory;
};

/**
 * The socket URL with its query stripped, for display only, so no credential an address carries
 * reaches the screen (the token travels as a subprotocol, R1379000). Returns the input unchanged if
 * it will not parse: a status line must not be the thing that throws.
 */
export function withoutToken(raw: string): string {
  try {
    const url = new URL(raw);
    url.search = "";
    return url.toString();
  } catch {
    return raw;
  }
}

/** A `GET /api/matches/:id/ranks` body, or null when the answer is not one. */
function asMatchRanks(value: unknown): MatchRanksResponse | null {
  if (typeof value !== "object" || value === null) return null;
  const { ranked, seats } = value as { ranked?: unknown; seats?: unknown };
  if (typeof ranked !== "boolean" || typeof seats !== "object" || seats === null) return null;
  for (const side of ["p1", "p2"] as const) {
    const seat = (seats as Record<string, unknown>)[side];
    if (typeof seat !== "object" || seat === null) return null;
    const { profileId, username, rank, rankBefore, rankAfter } = seat as {
      profileId?: unknown;
      username?: unknown;
      rank?: unknown;
      rankBefore?: unknown;
      rankAfter?: unknown;
    };
    if (typeof profileId !== "string" || typeof username !== "string") return null;
    if (typeof rank !== "object" || rank === null) return null;
    if (typeof (rank as { tier?: unknown }).tier !== "string") return null;
    for (const moved of [rankBefore, rankAfter]) {
      if (moved === undefined) continue;
      if (typeof moved !== "object" || moved === null || typeof (moved as { tier?: unknown }).tier !== "string") return null;
    }
  }
  return value as MatchRanksResponse;
}

/** R2388000: whether the read carries the rated record's move (written for both seats at once). */
function recorded(ranks: MatchRanksResponse): boolean {
  return ranks.seats.p1.rankAfter !== undefined || ranks.seats.p2.rankAfter !== undefined;
}

/**
 * Both seats' ranks and win streaks for the match bar (R604, R612, R2101000), by username, never profile id (R1436).
 * Read when the match opens, so a promotion mid-match shows on the next one, and again once its result has come while a
 * ranked read carries no move (R2388000). An answer that is not a ranks body leaves no banner rather than breaking the board.
 * No token, a guest's (R10420003), reads nothing. `spent`: those reads after this match's result have run out, so no move is still on its way.
 */
function useMatchRanks(token: string | null, matchId: string, gameOver: boolean): { ranks: MatchRanksResponse | null; spent: boolean } {
  const [ranks, setRanks] = useState<MatchRanksResponse | null>(null);
  // Which match's reads ran out, not whether some did: a rematch keeps this route mounted.
  const [spentFor, setSpentFor] = useState<string | null>(null);
  useEffect(() => {
    if (token === null) return undefined;
    const account = token;
    let canceled = false;
    let retry: ReturnType<typeof setTimeout> | undefined;
    function scheduleRetry(reads: number): void {
      if (canceled || !gameOver) return;
      if (reads >= MATCH_RANKS_READ_ATTEMPTS) {
        setSpentFor(matchId);
        return;
      }
      retry = setTimeout(() => {
        read(reads + 1);
      }, MATCH_RANKS_RETRY_MS);
    }
    function read(reads: number): void {
      if (canceled) return;
      getMatchRanks(account, matchId).then(
        (answer) => {
          if (canceled) return;
          const body = asMatchRanks(answer);
          if (body === null) {
            // Not a ranks body: before the result this leaves no banner; once the game is
            // over the last good ranks stay on screen while the bounded retry runs (R2388000).
            if (!gameOver) setRanks(null);
            else scheduleRetry(reads);
            return;
          }
          setRanks(body);
          if (body.ranked && !recorded(body)) scheduleRetry(reads);
        },
        () => {
          // A failed read after game over retries within the same budget (R2388000); the
          // initial load and a spent budget settle silently, sending nothing further.
          if (!canceled) scheduleRetry(reads);
        },
      );
    }
    read(1);
    return () => {
      canceled = true;
      if (retry !== undefined) clearTimeout(retry);
    };
  }, [token, matchId, gameOver]);
  return { ranks, spent: spentFor === matchId };
}

export default function MatchRoute({ matchId, token, socketFactory }: MatchRouteProps): ReactElement {
  const locale = useLocale();
  const match = useMatch({
    matchId,
    token,
    ...(socketFactory === undefined ? {} : { socketFactory }),
  });
  // R10420003: a guest has no rank, series or kept replay, and the server refuses them the reads.
  const guest = isDeviceKey(token);
  const accountToken = guest ? null : token;
  const { ranks, spent: rankReadsSpent } = useMatchRanks(accountToken, matchId, match.view?.result != null);
  // R336: a Conquest game shows its series' score and won decks, and once it is over the way to the next game.
  const series = useMatchSeries(accountToken, matchId, match.view?.result != null, match.series);
  // #8768: held here, above the result panel, which unmounts its actions when folded or behind the replay.
  const botReport = useReportBot(token, matchId);
  const lookup = currentCatalogLookup();
  /** R768000: the finished match's replay (`share` opens it at the last turn's GIF); null shows the board. */
  const [watching, setWatching] = useState<{ share: boolean } | null>(null);

  // BUILD M5-T3: `window.__jackioh` outside production builds, installed once and reading through a
  // ref, so a spec that re-reads `handle.state` sees the current view.
  const latest = useRef(match);
  useLayoutEffect(() => {
    latest.current = match;
  }, [match]);
  useEffect(
    () =>
      installDevHandle({
        get state() {
          const view = latest.current.view;
          return view === null ? null : viewDerivedState(view);
        },
        get seed() {
          // The server mints the match seed and never sends it: with the seed and the log a client
          // could reconstruct the library order (§9.1, §9.3). See `viewDerivedState`.
          return "";
        },
        get seat() {
          return latest.current.view?.viewer ?? null;
        },
        dispatch: (action) => {
          // `playerId` is dropped: the actor stamps the authenticated seat.
          const { playerId: _seat, ...body } = action;
          latest.current.send(body as ActionBody);
        },
      }),
    [],
  );

  const view = match.view;

  // #1664: the result's write paid this account (the Jlore, and maybe a level's or a quest's), so the
  // pill reads the wallet again, once however many views carry the answer. R4977000: the same write counted the
  // seat's plays (R3013000), so the page loads the account's card proficiency again too. R5489000: both go
  // through `announceGamePaid`, so a game finished on the board then found gone from the menu announces once.
  const paid = match.economy !== null;
  useEffect(() => {
    if (paid) {
      announceGamePaid(matchId);
    }
  }, [paid, matchId]);

  // R643–R644: the opponent's relays land through `match.emote`, whose `seq` bumps on every frame so
  // the same emote twice still notifies. R1342: this account's dealt hand follows the seat it plays.
  const globalMuteEmotes = useSetting("muteOpponentEmotes");
  const ownHand = match.emoteHand;
  const seatNow = view?.viewer;
  const hands = useMemo(
    () => (ownHand === null || seatNow === undefined ? null : { [seatNow]: ownHand }),
    [ownHand, seatNow],
  );
  const emotes = useEmotes({
    portraits: match.portraits,
    hands,
    emit: match.sendEmote,
    // R7097000: the socket's drop of an emote while it is down is deliberate (R643), so no pick plays locally then.
    canSend: match.connection === "open",
    // R5633000: sound comes from the board's audio scope (Game); null shows silently.
    engine: null,
    globalMute: globalMuteEmotes,
    you: view?.viewer ?? "p1",
  });
  const relayed = match.emote;
  const lastRelaySeq = useRef(0);
  useEffect(() => {
    if (relayed === null || relayed.seq === lastRelaySeq.current) return;
    lastRelaySeq.current = relayed.seq;
    emotes.receive(relayed.from, relayed.emote);
  }, [relayed, emotes]);
  // R2990000, R2990004: the watchers' emotes land in the sideline strip the same way, by `seq`.
  const sideline = useSideline({ engine: getAudioEngine(), globalMute: useSetting("muteSpectatorEmotes") });
  const watcherEmote = match.spectatorEmote;
  const lastWatcherSeq = useRef(0);
  useEffect(() => {
    if (watcherEmote === null || watcherEmote.seq === lastWatcherSeq.current) return;
    lastWatcherSeq.current = watcherEmote.seq;
    sideline.receive(watcherEmote.watcher, watcherEmote.emote);
  }, [watcherEmote, sideline]);

  // R738: aims both ways. This seat's go out through the socket; the opponent's relay is drawn,
  // and only ever the opponent's — a relay is never about the viewer's own seat.
  const relayedAim = match.aim;
  const viewer = view?.viewer;
  const aim = useMemo(
    () => ({
      emit: match.sendAim,
      opponent: relayedAim !== null && relayedAim.from !== viewer ? relayedAim.aim : null,
    }),
    [match.sendAim, relayedAim, viewer],
  );
  // R2739001: card-picker hovers go both ways too, and only the opponent's relay is outlined.
  const relayedHover = match.choiceHover;
  const choiceHover = useMemo(
    () => ({
      emit: match.sendChoiceHover,
      opponent: relayedHover !== null && relayedHover.from !== viewer ? relayedHover.index : null,
    }),
    [match.sendChoiceHover, relayedHover, viewer],
  );

  // R1834004: the viewer's side wears the deck slots its seat froze at the start (R1834002); the
  // account's choice until the first `loadouts` frame.
  const loadouts = match.loadouts;
  const ownSeat = viewer === undefined || loadouts === null ? null : loadouts[viewer].seat;
  const deckCosmetics = useMemo(
    () => (ownSeat === null ? null : { table: ownSeat.table, field: ownSeat.field, cardBack: ownSeat.cardBack }),
    [ownSeat],
  );

  // The clock frame of the view's turn: a view on the next turn never reads the last turn's deadline.
  // R8492000: a tab that does not hold the seat (another device took it, the server refused or called off the match)
  // has no running clock to read: it draws none, beats none and says no "Your turn".
  const held = holdsSeat(match.connection);
  const seatClock = useSeatFrame(match.clock, held);
  const clock = useFrameFor(seatClock, turnKeyOf(view));
  // After Play here the old frame is still the socket's until the fresh one lands: nothing of it is drawn or beaten.
  const awaitingClock = held && match.clock !== null && seatClock === null;

  // What the server said when it refused the socket is for a debugger, not the player (below).
  const refusedWith = match.connection === "refused" ? (match.error ?? "no reason given") : null;
  useEffect(() => {
    if (refusedWith === null) return;
    console.error(`The server refused the socket for match ${matchId}: ${refusedWith}`);
  }, [refusedWith, matchId]);

  // No frame has carried `legalActions` (WHERE LEGALITY COMES FROM): the console gets why.
  const readOnly = view !== null && match.legalSource === "none";
  useEffect(() => {
    if (!readOnly) return;
    // Worded without the build plan's task ids or repository paths, which ship in the bundle.
    console.error(
      "This board is read-only: nothing this socket has received carries the `legalActions` array, " +
        "so only prompts can be answered. The match server sends it as a `legal` field on the " +
        "`view` frame; a `legal` frame of its own would do as well.",
    );
  }, [readOnly]);

  // #1792: the tab says when the game waits on the player, so a match in a background tab can be found.
  const yourMove = held && view !== null && awaitsYou(view);
  useEffect(() => {
    const title = (): string => `${t("Your turn")} · ${SITE_NAME}`;
    if (!yourMove) {
      document.title = documentTitleFor(paths.match(matchId));
      return undefined;
    }
    document.title = title();
    // #6765: the shell rewrites the title on a language switch after this effect ran; it reads this one then.
    return registerTitleOverride(title);
  }, [yourMove, matchId, locale]);

  // R2479000: while the match is live, every way off the board (its Back, the browser's Back, any
  // in-app move but a forced one) asks first and names the disconnect grace (§9.5). A finished,
  // voided or refused match has nothing to come back to, so it is left at once.
  const atStake =
    view !== null && view.result === null && match.connection !== "closed" && match.connection !== "refused";
  const [leaving, setLeaving] = useLeaveGuard(atStake);
  // R9562000: the phone stays lit while this tab plays the live match; a tab another device took the seat
  // from gets no more views, so no result would ever let it sleep.
  useScreenAwake(atStake && held);

  if (view === null) {
    if (match.connection === "refused") {
      return (
        <ShellPanel testId={matchTestid.connecting}>
          <p className="notice" data-testid={matchTestid.refused} role="alert">
            {t("This match isn't available. It may have ended, or it may not be yours to join.")}
          </p>
          <div className="row">
            <a className="button-primary" href={paths.play} onClick={followInApp(paths.play)}>
              {t("Back to Play")}
            </a>
          </div>
        </ShellPanel>
      );
    }
    // #1599: a socket closed for good before any view (a voided match) has nothing left to wait for.
    if (match.connection === "closed") {
      return (
        <ShellPanel testId={matchTestid.connecting}>
          <p className="notice" data-testid={matchTestid.gone} role="alert">
            {t("This match is no longer available. It closed before the board could load.")}
          </p>
          <div className="row">
            <a className="button-primary" href={paths.play} onClick={followInApp(paths.play)}>
              {t("Back to Play")}
            </a>
          </div>
        </ShellPanel>
      );
    }
    // R3767000: another tab or device took the seat before the first view; nothing is loading, and a press
    // takes the seat back.
    if (match.connection === "elsewhere") {
      return (
        <ShellPanel testId={matchTestid.connecting}>
          <p className="notice" data-testid={matchTestid.elsewhere} role="alert">
            {t("This game is open in another tab or on another device.")}
          </p>
          <div className="row">
            <button type="button" className="button-primary" data-testid={matchTestid.playHere} onClick={match.connect}>
              {t("Play here")}
            </button>
          </div>
        </ShellPanel>
      );
    }
    // A server that has slept takes a while to start again (apps/edge), which `slow` says once it has.
    return (
      <Loading what="Joining the match…" slow skeleton="panel" testId={matchTestid.connecting}>
        <p className="auth-hint">
          <ConnectionLine state={match.connection} full={match.full} onReconnect={match.connect} testids={CONNECTION_TESTIDS} />
          {DEV_ONLY ? (
            <>
              {" "}
              · {t("match")} <code>{matchId}</code> · <code>{withoutToken(match.url)}</code>
            </>
          ) : null}
        </p>
      </Loading>
    );
  }

  // R3694000: a finished match whose socket closed for good (its window over, or a void, R679) keeps its
  // result, offers no rematch and reads its status once.
  const over = match.connection === "closed" && view.result !== null;
  // R7243000: a screen another device took the seat from follows no rematch into a new game (its poll would
  // open a socket and take the new game's seat); Play here brings the follow back.
  // R8804000: a game with a player's bot in either seat offers none (the server answers 409 `automated_seat`).
  const hasBotSeat = match.automated !== null && (match.automated.p1 || match.automated.p2);
  const followsRematch = series === null && !hasBotSeat && match.connection !== "elsewhere";

  // #3698, R3933000: the live board's opponent hero and the replay name the other side as the ranks read does,
  // when it has come and holds a name.
  const opponentSeat = ranks === null ? undefined : [ranks.seats.p1, ranks.seats.p2].find((seat) => !seat.you);
  const opponentName = opponentSeat === undefined || opponentSeat.username === "" ? undefined : opponentSeat.username;
  const youRanked = ranks === null ? undefined : [ranks.seats.p1, ranks.seats.p2].find((seat) => seat.you);

  if (watching !== null && view.result !== null) {
    return (
      <CatalogContext.Provider value={lookup}>
        {/* R4619000: Back means the replay's corner arrow; first, so what the replay opens is a layer above it. */}
        <BackLayer
          onClose={() => {
            setWatching(null);
          }}
        />
        <OpenedReplay
          key={watching.share ? "share" : "watch"}
          load={() => openOnlineMatchReplay(matchId)}
          start={watching.share ? "last" : "first"}
          shareOnOpen={watching.share}
          {...(opponentName === undefined ? {} : { opponentLabel: opponentName })}
          // #936 B59: the finished match's replay, shared with a friend.
          actions={<ShareWithFriend matchId={matchId} />}
          onLeave={() => {
            setWatching(null);
          }}
        />
        {/*
          The rematch navigation that survives the replay, as the board rail's survives "View the
          board" (below): the result panel's buttons unmount with the board, so without this a seat
          that offered and opened the replay would never be taken to the game the offers created.
          Same gate as the buttons: a series game and a game with a player's bot offer no rematch.
        */}
        {followsRematch ? <RematchWatcher token={token} matchId={matchId} pushed={match.rematch} over={over} /> : null}
      </CatalogContext.Provider>
    );
  }

  const activeIsYou = view.active === view.viewer;
  // R79's turn clock belongs to the ACTIVE player. `clock` frames beat `PlayerView.clockMs`: they
  // carry the server's `now`, which makes a countdown immune to this tab's wall-clock skew.
  const turnMs = clock === null ? view.clockMs : remainingMs(clock.clocks.turnDeadline, clock);
  // R265, R268: while both mulligans are open one deadline (the prompt deadline) runs for both seats,
  // so both sides show it, the seat that has already answered included.
  const inMulligan = view.mulligan !== undefined;
  const mulliganMs = clock === null ? view.clockMs : remainingMs(clock.clocks.promptDeadline, clock);
  // The clock the viewer's open prompt is under (R79): on their own turn the turn clock, which runs on while
  // they answer, else the prompt's own. Moved from the server's clock to this tab's monotonic one. None in
  // the mulligan (R268 keeps its own countdown).
  const promptDeadline = clock?.clocks.promptDeadline ?? (activeIsYou ? clock?.clocks.turnDeadline : null) ?? null;
  const promptEndsAt =
    inMulligan || clock === null || promptDeadline === null ? null : clock.receivedAt + (promptDeadline - clock.now);
  const opponent: PlayerId = view.opponent.player;
  const graceMs = {
    you: clock === null ? null : remainingMs(clock.clocks.graceDeadline[view.viewer], clock),
    opponent: clock === null ? null : remainingMs(clock.clocks.graceDeadline[opponent], clock),
  };
  // R679: the server keeps no record of a voided match, so its result offers no replay to watch or share.
  const voided = view.result?.reason === "voided";
  // #1899: a socket closed for good once the board is up (a voided match; `close()` runs only as this
  // route unmounts) has nothing to reconnect to. R3694000: a finished match closed past its rematch
  // window keeps its result, so it says nothing of the kind.
  const gone = match.connection === "closed" && (view.result === null || voided);

  // R2388000: a ranked result keeps the moves' room while their record may still land, so the buttons stay
  // put when it does. A series carries a move on its last game alone, so one between games keeps none.
  const awaitingMoves =
    !voided && ranks !== null && ranks.ranked && !recorded(ranks) && !rankReadsSpent && series?.status !== "picking";

  const board = (
    <Game
      view={view}
      legal={match.legal}
      onAction={match.send}
      // R7363001
      heading={t("Online match")}
      drainWhenHidden
      // R3477000: the forecast the seat's own view frame carried; a watcher's carries none.
      forecast={match.forecast ?? undefined}
      emotes={emotes}
      sideline={sideline}
      aim={aim}
      choiceHover={choiceHover}
      trackStats
      statsGameId={matchId}
      wearCosmetics
      {...(opponentName === undefined ? {} : { enemyLabel: opponentName })}
      deckCosmetics={deckCosmetics}
      loadouts={loadouts}
      // A refused socket's reason is the console's (above); the board says it in a player's words.
      error={
        refusedWith === null
          ? match.error
          : t("{reason}. Head back to Play.", { reason: connectionWords("refused") })
      }
      // R2388000: each seat's rank before → after this ranked game, once its record is written.
      resultUnderReason={
        view.result === null || ranks === null ? null : <ResultSeats seats={ranks.seats} waiting={awaitingMoves} />
      }
      resultActions={
        // A rematch, never for a series game (the server refuses those, `series_game`, and the
        // Conquest continue flow owns what comes next) nor one with a player's bot (R8804000), then the
        // series' next game, then, last of the ways out, Main menu (R4742000).
        <>
          {followsRematch && !over ? (
            <RematchButtons
              token={token}
              matchId={matchId}
              connection={match.connection}
              ranked={ranks?.ranked ?? false}
              pushed={match.rematch}
              format={match.format}
              opponentLeftInResult={view.result !== null && resultSaysOpponentLeft(view.result, view.viewer)}
            />
          ) : null}
          <SeriesContinue series={series} matchId={matchId} />
          {voided || guest ? null : (
            <>
              <button type="button" data-testid={matchTestid.watchReplay} onClick={() => setWatching({ share: false })}>
                {t("Watch the replay")}
              </button>
              <button type="button" data-testid={matchTestid.shareLastTurn} onClick={() => setWatching({ share: true })}>
                {t("Share the last turn")}
              </button>
            </>
          )}
          {/* #7863, R7862007: a finished match against a seat the server marked automated.
              R8804000: after the replay, since the panel's first action wears the primary. */}
          <ReportBot
            over={view.result !== null && !voided}
            opponentAutomated={!guest && match.automated?.[opponent] === true}
            report={botReport}
          />
          <MainMenuButton testid="result-back" route={paths.play} onClick={() => navigate(paths.play)} />
          {/* R10420006: one quiet line, after some of a guest's Casual games. */}
          {guest && view.result !== null && saysWhatAnAccountKeeps(matchId) ? (
            <p className="result-overlay__note" data-testid={matchTestid.accountKeeps}>
              {t("An account keeps your rank, decks and cards.")}
            </p>
          ) : null}
          {/* R6371000: the format the game was dealt in, on the result as on the board's rail. */}
          {view.result !== null && match.format !== "all" ? (
            <p className="result-overlay__note">
              <FormatBadge format={match.format} testid={matchTestid.resultFormat} />
            </p>
          ) : null}
          {/* R1483000: the server said the day's Jlore cap held this account's Jlore for the match back. */}
          {view.result !== null && match.jloreCapped ? (
            <p className="result-overlay__note" data-testid="result-daily-jlore">
              {t("Daily Jlore reached")}
            </p>
          ) : null}
          {/* #1664: the tracks the game moved, level by level with their rewards, and the quests it completed,
              played once the panel has come in. */}
          {view.result !== null && match.economy !== null ? (
            <OnceRevealed>
              <XpReveal economy={match.economy} />
            </OnceRevealed>
          ) : null}
        </>
      }
      turnClock={
        (held && !awaitingClock) || view.result !== null ? (
          <Clock
            youMs={inMulligan ? mulliganMs : activeIsYou ? turnMs : null}
            opponentMs={inMulligan ? mulliganMs : activeIsYou ? null : turnMs}
            turn={view.turn}
            graceMs={graceMs}
            mulligan={inMulligan}
            mulliganAnswered={view.mulligan?.youReady === true}
            frame={clock}
            viewer={view.viewer}
            activePlayer={view.result === null ? view.active : null}
            promptHolder={view.result === null ? promptHolderOf(view.pending, view.viewer) : null}
          />
        ) : (
          // `false`, not null: the board draws its own frozen `view.clockMs` reading in place of a null slot, and a
          // view's reading with no frame is read as running (its alarm would beat on it).
          false
        )
      }
      promptEndsAt={promptEndsAt}
      matchStatus={
        <>
          {t("Online match")} ·{" "}
          {view.result !== null && match.connection === "closed" ? (
            // #10283: a finished match closed for good (R3694000, R679) names the finished state,
            // never the closed socket, which would otherwise read Disconnected. Other states keep
            // the live line: an open or retrying socket and R7243000's elsewhere seat still offer
            // what the live line offers.
            <span data-testid={matchTestid.status} data-connection={match.connection}>
              {voided ? t("This match is no longer available.") : t("Game over")}
            </span>
          ) : (
            <ConnectionLine state={match.connection} full={match.full} onReconnect={match.connect} testids={CONNECTION_TESTIDS} />
          )}
          {DEV_ONLY ? (
            <>
              {" "}· {t("match")} <code>{matchId}</code> · {t("seat")} <code>{view.viewer}</code>
            </>
          ) : null}
        </>
      }
      phoneRailTop
      boardRail={
        <>
          <BackLink showSettings={false} />
          {/* R169: every live modifier in full, one tap away; on a phone the badges beside each hero are cut short. */}
          <ModifierList view={view} opponentLabel={t("Opponent")} />
          <SeriesBanner series={series} matchId={matchId} gameOver={view.result !== null} />
          {/*
            The rematch navigation that survives "View the board": the buttons above live in the
            result panel's actions and unmount with it, so without this a seat that offered and
            folded the panel would never be taken to the game the offers created (Rematch.tsx).
            Same gate as the buttons: a series game and a game with a player's bot offer no rematch.
          */}
          {view.result !== null && followsRematch ? <RematchWatcher token={token} matchId={matchId} pushed={match.rematch} over={over} /> : null}
          {match.format === "all" ? null : (
            <p className="match-format">
              <FormatBadge format={match.format} testid={matchTestid.format} />
            </p>
          )}
          {ranks !== null ? (
            <p className="match-ranks" data-testid={matchTestid.ranks}>
              <span className="match-ranks__full">
                {ranks.ranked ? t("Ranked match") : t("Unranked match")} ·{" "}
                <ProfileFace face={ranks.seats.p1.face} size="list" still /><Username name={ranks.seats.p1.username} />
                {ranks.seats.p1.you ? t(" (you)") : ""}{ranks.ranked ? <StreakFlame streak={ranks.seats.p1.streak} size="small" /> : null} <RankCrest rank={ranks.seats.p1.rank} size="small" />{" "}
                {rankCaption(ranks.seats.p1.rank)} {t("vs")}{" "}
                <ProfileFace face={ranks.seats.p2.face} size="list" still /><Username name={ranks.seats.p2.username} />
                {ranks.seats.p2.you ? t(" (you)") : ""}{ranks.ranked ? <StreakFlame streak={ranks.seats.p2.streak} size="small" /> : null} <RankCrest rank={ranks.seats.p2.rank} size="small" />{" "}
                {rankCaption(ranks.seats.p2.rank)}
              </span>
              <span className="match-ranks__short">
                <span className="match-ranks__label">{ranks.ranked ? t("Ranked") : t("Unranked")} · </span>
                <ProfileFace face={ranks.seats.p1.face} size="list" still /><Username name={ranks.seats.p1.username} />
                {ranks.seats.p1.you ? t(" (you)") : ""}{ranks.ranked ? <StreakFlame streak={ranks.seats.p1.streak} size="small" /> : null} <RankCrest rank={ranks.seats.p1.rank} size="small" />{" "}
                <span className="match-ranks__tier">{rankShortWords(ranks.seats.p1.rank)}</span> {t("vs")}{" "}
                <ProfileFace face={ranks.seats.p2.face} size="list" still /><Username name={ranks.seats.p2.username} />
                {ranks.seats.p2.you ? t(" (you)") : ""}{ranks.ranked ? <StreakFlame streak={ranks.seats.p2.streak} size="small" /> : null} <RankCrest rank={ranks.seats.p2.rank} size="small" />{" "}
                <span className="match-ranks__tier">{rankShortWords(ranks.seats.p2.rank)}</span>
              </span>
            </p>
          ) : null}
          {/* #7863: each seat a bot token drives, as the server marked it. */}
          <AutomatedSeatsLine
            automated={match.automated}
            viewer={view.viewer}
            own={{ label: t("You"), username: youRanked?.username }}
            other={{ label: t("Opponent"), username: opponentName }}
          />
          {/* #936 B51: the server's `watchers {count}` frame, while anyone is watching. */}
          {match.watchers > 0 ? (
            <p className="match-watchers" data-testid={matchTestid.watchers} data-count={match.watchers} role="status">
              {watchersWords(match.watchers)}
            </p>
          ) : null}
        </>
      }
      boardNotice={
        gone ? (
          <p className="board-read-only" data-testid={matchTestid.gone} role="alert">
            {t("This match is no longer available.")}{" "}
            <a href={paths.play} onClick={followInApp(paths.play)}>
              {t("Back to Play")}
            </a>
          </p>
        ) : readOnly ? (
          <p className="board-read-only" data-testid={matchTestid.missingLegal} role="alert">
            {t("Your moves can't be sent from this board right now. Reload the page to rejoin the match.")}
          </p>
        ) : null
      }
    />
  );

  return (
    <div className="app-shell app-shell--wide">
      {/*
        The provider is ALWAYS rendered: wrapping the board conditionally would change the element type
        here and remount the whole board, losing a resolved click or a half-finished play (spec 05 lost
        a mulligan to it). The lookup is the shipped catalog's (`game/currentCatalog.ts`), the same
        function from the first render on.
      */}
      <CatalogContext.Provider value={lookup}>{board}</CatalogContext.Provider>
      {leaving === null ? null : (
        <ConfirmLeaveMatch
          onStay={() => {
            setLeaving(null);
          }}
          onLeave={leaving.leave}
        />
      )}
    </div>
  );
}
