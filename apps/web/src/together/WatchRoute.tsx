// `/watch/:matchId?friend=<id>`: a friend's live game from the friend's seat (#936, B50). The hello names whom
// to watch; the socket answers the friend's `PlayerView` frames, each `SPECTATE_DELAY_MS` late, with
// `legal: []`. Nothing a watcher sends after the hello reaches the game, and this screen sends the hello and
// its emotes, nothing else (rule 7). R2990000, R2990001: the socket deals the watcher an emote hand
// (`spectatorHand`); a pick shows at once, since the server never echoes it, and others' relays
// (`spectatorEmote`) show by name. Whether the friend may be watched is the server's (a `forbidden` frame).
// A woken tab probes a quiet socket with the hello and replaces one that does not answer (R1441, R1103000),
// within the reopen attempts. `online` reopens a watch that waits to retry or ran out of tries on a
// running game, as Reconnect now does (R8942000).
// R1834003, R1834004: both seats' frozen loadouts are kept merged as the match socket keeps them
// (game/net.ts); a watched board wears nobody's device picks, so both seats wear their own.
// R10040000: both seats' heroes come in the players' `portraits` frame, with an empty hand.
// R2881000: a co-op game (the link's `&coop=1`) uses the same socket; its frames are `DuosView`s.
// #2974: the turn clock counts down from each frame's `clockMs`, silently.

import { useCallback, useEffect, useRef, useState, type ReactElement } from "react";

import type { ActionBody, EmojiEmoteId, PlayerView } from "@jackioh/shared";
import { SEAT_TAKEN_CLOSE_CODE, SPECTATE_DELAY_MS } from "@jackioh/server-config";

import { getAudioEngine } from "../audio/index.ts";
import { createLoadoutsHolder, type SeatLoadouts } from "../cards/loadouts.ts";
import { watchConnectionWords, type WatchConnection } from "../game/connectionWords.ts";
import Game from "../game/Game.tsx";
import { ModifierList } from "../game/ModifierList.tsx";
import type { SeatPortraits } from "../game/contract.ts";
import { CatalogContext } from "../game/catalog.ts";
import { MS_PER_SECOND } from "../game/clockConstants.ts";
import { createWakeProbe, parseServerFrame, UNAUTHORIZED_CLOSE_CODE } from "../game/net.ts";
import type { AutomatedSeats } from "../bots/automated.ts";
import { AutomatedSeatsLine } from "../bots/AutomatedBadge.tsx";
import { DuosChromeContext } from "../duos/context.ts";
import { DuosBoard } from "../duos/DuosBoard.tsx";
import { parseDuosFrame } from "../duos/socket.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { Loading, ShellPanel } from "../main.tsx";
import { matchSocketUrl, serverSocketUrl } from "../net/api.ts";
import { paths } from "../net/navigate.ts";
import type { ReceivedPing } from "../net/duos.ts";
import { socketProtocols } from "../net/socketProtocols.ts";
import { getFriends } from "../net/social.ts";
import { BackLink, followInApp } from "../routes/nav.tsx";
import { useSetting } from "../settings/index.ts";
import { useSideline } from "../sideline/useSideline.ts";
import type { DuosActionBody } from "../wire/generated/DuosActionBody.ts";
import type { DuosView } from "../wire/generated/DuosView.ts";
import { useCatalogLookup } from "./catalog.ts";
import { WATCH_RECONNECT_ATTEMPTS, WATCH_RECONNECT_MS, WATCH_RETRY_CLOSE_CODES } from "./config.ts";
import { usePolled } from "./session.ts";
import { watchTestid } from "./testids.ts";
import { WatchClock, watchClockOf, type WatchClockReading } from "./WatchClock.tsx";
import { Named } from "./words.tsx";

import "./together.css";

const WATCH_PATH = "/ws/watch";

const NOTHING_LEGAL: readonly ActionBody[] = [];
const IGNORE = (): void => undefined;
/** R2881000: a watched co-op board is offered nothing and hears no ping, as `DuosReplay.tsx`'s. */
const NO_COOP_ACTIONS: readonly DuosActionBody[] = [];
const NO_PINGS: readonly ReceivedPing[] = [];
/** R2990001: no hand dealt yet, or the socket is not open. */
const NO_HAND: readonly EmojiEmoteId[] = [];

/** What ends a query string: without these, `/\?.*$/` would cross lines (#4009). */
const QUERY_LINE_END = /[\n\r\u2028\u2029]/;

/**
 * `url` without its `?…` query (#4009: `/\?.*$/` scans super-linearly on a long `?` run).
 * Like the pattern, a query reaching another line is left alone.
 */
function stripQuery(url: string): string {
  const at = url.indexOf("?");
  if (at === -1) return url;
  return QUERY_LINE_END.test(url.slice(at + 1)) ? url : url.slice(0, at);
}

/** The watch socket's address beside the match socket's, with no token: it is offered as a subprotocol (R1379000). */
export function watchSocketUrl(matchId: string, friendId: string, base: string = matchSocketUrl()): string {
  const query = new URLSearchParams({ matchId, friendId }).toString();
  return `${stripQuery(serverSocketUrl(WATCH_PATH, base))}?${query}`;
}

/** The newest delayed view (a co-op seat's in `coopView`, R2881000), both seats' loadouts (R1834003) and a retry. */
function useWatch(
  matchId: string,
  friendId: string,
  coop: boolean,
  token: string,
): {
  view: PlayerView | null;
  coopView: DuosView | null;
  loadouts: SeatLoadouts | null;
  /** R10040000: both seats' heroes, from the last `portraits` frame; a server from before it sends none. */
  portraits: SeatPortraits | null;
  /** R7859002: the seats a bot token drives, from the last `loadouts` frame. */
  automated: AutomatedSeats | null;
  /** #2974: the newest frame's `clockMs`, stamped as it arrived; a new frame is a new reading. */
  clock: WatchClockReading | null;
  connection: WatchConnection;
  /** #7038: a drop has been seen on this watch, so `connecting` means a retry, not the first open. */
  everDropped: boolean;
  reconnect: () => void;
  /** R2990001: the watcher's own emote hand, from the last `spectatorHand` frame. */
  hand: readonly EmojiEmoteId[];
  /** R2990000: another watcher's last relayed emote; `seq` makes repeats notify. */
  relayed: { watcher: string; emote: EmojiEmoteId; seq: number } | null;
  sendEmote: (emote: EmojiEmoteId) => void;
} {
  const [view, setView] = useState<PlayerView | null>(null);
  const [coopView, setCoopView] = useState<DuosView | null>(null);
  const [loadouts, setLoadouts] = useState<SeatLoadouts | null>(null);
  const [portraits, setPortraits] = useState<SeatPortraits | null>(null);
  const [automated, setAutomated] = useState<AutomatedSeats | null>(null);
  const [clock, setClock] = useState<WatchClockReading | null>(null);
  const [connection, setConnection] = useState<WatchConnection>("connecting");
  /**
   * #7038: the watch a drop was seen on. Set on the first retry and never cleared, so a later
   * `connecting` is worded as a retry; a new watch (match, friend or side) compares unequal and
   * starts worded as a first open again, whether the hook remounts or the route reuses it.
   */
  const [droppedWatch, setDroppedWatch] = useState<{ matchId: string; friendId: string; coop: boolean } | null>(null);
  const [hand, setHand] = useState<readonly EmojiEmoteId[]>(NO_HAND);
  const [relayed, setRelayed] = useState<{ watcher: string; emote: EmojiEmoteId; seq: number } | null>(null);
  /** The running effect's retry (#1570); a no-op until the effect sets it. */
  const reconnectRef = useRef<() => void>(IGNORE);
  const sendEmoteRef = useRef<(emote: EmojiEmoteId) => void>(IGNORE);
  const relaySeq = useRef(0);
  /** R8491000: the gate's token, held so a renewal never reopens a healthy socket (R194); each open offers it. */
  const tokenRef = useRef(token);
  /** The running effect's answer to a token handed down after a 4401 (R1115000); a no-op until the effect sets it. */
  const tokenGivenRef = useRef<(next: string) => void>(IGNORE);
  // Declared before the watch effect so a reopen in the same commit offers the new token.
  useEffect(() => {
    tokenRef.current = token;
  }, [token]);

  useEffect(() => {
    let stopped = false;
    let socket: WebSocket | null = null;
    let timer: number | undefined;
    let tries = 0;
    let refused = false;
    /** R8491000: the open socket sent a `forbidden` frame; its close code, not the frame, settles the watch. */
    let forbidden = false;
    /** R1115000: the token a 4401 refused; only a different one reopens a watch that ended on it. */
    let refusedToken: string | null = null;
    let over = false;
    /** R7241000: another tab or device took the watch (`SEAT_TAKEN_CLOSE_CODE`); no reopen until `reconnect`. */
    let elsewhere = false;
    const held = createLoadoutsHolder();
    const relay = (watcher: string, emote: EmojiEmoteId): void => {
      relaySeq.current += 1;
      setRelayed({ watcher, emote, seq: relaySeq.current });
    };

    const replace = (stale: WebSocket): void => {
      if (stopped || refused || over || elsewhere) return;
      window.clearTimeout(timer);
      socket = null;
      wakeProbe.cancel();
      const closeStale = (): void => {
        try {
          stale.close(1000, "replaced");
        } catch {
          // Already gone.
        }
      };
      if (tries >= WATCH_RECONNECT_ATTEMPTS) {
        closeStale();
        setConnection("closed");
        return;
      }
      tries += 1;
      // #7038: the wake probe opens a fresh socket, so this is a retry.
      setDroppedWatch({ matchId, friendId, coop });
      setConnection("connecting");
      open();
      closeStale();
    };

    const wakeProbe = createWakeProbe<WebSocket>({
      socket: () => socket,
      sendProbe: (live) => live.send(JSON.stringify({ type: "hello", matchId, friendId })),
      replace,
      disabled: () => stopped || refused || over || elsewhere,
      // R8942000: as Reconnect now, whose guards cover the other settled states; on a watch another
      // device took that press is Watch here, which only the watcher may make (R7241000).
      networkBack: () => {
        if (!elsewhere) reconnectRef.current();
      },
    });

    const open = (): void => {
      const offered = tokenRef.current;
      if (friendId.length === 0) {
        refused = true;
        setConnection("refused");
        return;
      }
      // R1115000: a refusal is its handshake's; a socket opened since is answered afresh.
      forbidden = false;
      refusedToken = null;
      let live: WebSocket;
      try {
        live = new WebSocket(watchSocketUrl(matchId, friendId), socketProtocols(offered));
      } catch {
        setConnection("closed");
        return;
      }
      socket = live;
      wakeProbe.hear();
      live.addEventListener("open", () => {
        if (socket !== live) return;
        wakeProbe.hear();
        setConnection("open");
        live.send(JSON.stringify({ type: "hello", matchId, friendId }));
      });
      live.addEventListener("message", (event: MessageEvent) => {
        if (socket !== live) return;
        wakeProbe.hear();
        wakeProbe.cancel();
        if (typeof event.data !== "string") return;
        if (coop) {
          // R2881000: a co-op seat's views and a refusal, and R2990000's emote frames.
          const frame = parseDuosFrame(event.data);
          if (frame?.type === "view") {
            tries = 0; // R8766000: a delivered view, not `open`, starts the tries over.
            over = frame.view.result !== null;
            setCoopView(frame.view);
            setClock(watchClockOf(frame.view.own.clockMs));
          } else if (frame?.type === "spectatorHand") {
            setHand(frame.emotes);
          } else if (frame?.type === "spectatorEmote") {
            relay(frame.watcher, frame.emote);
          } else if (frame?.type === "error" && frame.code === "forbidden") {
            forbidden = true;
          }
          return;
        }
        const frame = parseServerFrame(event.data);
        if (frame === null) return;
        if (frame.type === "view") {
          tries = 0; // R8766000
          over = frame.view.result !== null;
          setView(frame.view);
          setClock(watchClockOf(frame.view.clockMs));
        } else if (frame.type === "loadouts") {
          setLoadouts(held.seats(frame.seats));
          setAutomated(frame.automated);
        } else if (frame.type === "portraits") {
          setPortraits({ p1: frame.p1, p2: frame.p2 });
        } else if (frame.type === "cardLoadouts") {
          setLoadouts(held.cards(frame.cards));
        } else if (frame.type === "spectatorHand") {
          setHand(frame.emotes);
        } else if (frame.type === "spectatorEmote") {
          relay(frame.watcher, frame.emote);
        } else if (frame.type === "error" && frame.code === "forbidden") {
          forbidden = true;
        }
      });
      live.addEventListener("close", (event: CloseEvent) => {
        if (stopped || socket !== live) return;
        socket = null;
        wakeProbe.cancel();
        if (refused) return;
        if (forbidden) {
          // R8491000: every refusal is the same `forbidden` frame and only the close code says which.
          forbidden = false;
          if (!WATCH_RETRY_CLOSE_CODES.includes(event.code)) {
            // R1115000: a 4401 refuses the token, not the watch; one handed down since (or at once, if it
            // came before this close) opens one more socket. Everything else after the frame is final.
            if (event.code === UNAUTHORIZED_CLOSE_CODE && tokenRef.current !== offered) {
              setConnection("connecting");
              open();
              return;
            }
            refused = true;
            refusedToken = event.code === UNAUTHORIZED_CLOSE_CODE ? offered : null;
            setConnection("refused");
            return;
          }
        }
        if (event.code === SEAT_TAKEN_CLOSE_CODE) {
          // R7241000: another tab or device took the watch. No timer, no probe, no socket
          // however long the page waits; the last view stays. `reconnect` (Watch here) takes it back.
          elsewhere = true;
          setConnection("elsewhere");
          return;
        }
        if (over || tries >= WATCH_RECONNECT_ATTEMPTS) {
          setConnection("closed");
          return;
        }
        tries += 1;
        // #7038: a retry is under way, so `connecting` is worded as reconnecting from here on.
        setDroppedWatch({ matchId, friendId, coop });
        setConnection("connecting");
        timer = window.setTimeout(open, WATCH_RECONNECT_MS);
      });
    };

    // #1570: once the reopens run out on a running game, the watcher's retry starts the attempts over.
    // R7241000: in `elsewhere` the socket is null, so this guard passes and one socket takes the watch back.
    reconnectRef.current = () => {
      if (stopped || refused || over || socket !== null) return;
      window.clearTimeout(timer);
      tries = 0;
      elsewhere = false;
      setConnection("connecting");
      open();
    };
    // R8491000, R1115000: a token handed down after a 4401 for another one opens exactly one more socket.
    tokenGivenRef.current = (next) => {
      if (stopped || !refused || refusedToken === null || next === refusedToken) return;
      refused = false;
      tries = 0;
      setConnection("connecting");
      open();
    };
    // R2990000: cosmetic, as a seat's emote is: dropped without an open socket.
    sendEmoteRef.current = (emote) => {
      try {
        socket?.send(JSON.stringify({ type: "emote", emote }));
      } catch {
        // Not open yet; its `open` brings the strip's hand back.
      }
    };

    wakeProbe.listen();
    open();
    return () => {
      stopped = true;
      window.clearTimeout(timer);
      wakeProbe.dispose();
      socket?.close();
    };
  }, [matchId, friendId, coop]);

  // After the watch effect, so a token that arrives with a new watch finds that watch's handler.
  useEffect(() => {
    tokenGivenRef.current(token);
  }, [token]);

  // #7038: `connecting` is the first open until a drop has been seen on this exact watch.
  const everDropped =
    droppedWatch !== null &&
    droppedWatch.matchId === matchId &&
    droppedWatch.friendId === friendId &&
    droppedWatch.coop === coop;

  const reconnect = useCallback((): void => {
    reconnectRef.current();
  }, []);
  const sendEmote = useCallback((emote: EmojiEmoteId): void => {
    sendEmoteRef.current(emote);
  }, []);

  return { view, coopView, loadouts, portraits, automated, clock, connection, everDropped, reconnect, hand, relayed, sendEmote };
}

function BackToTogether(): ReactElement {
  return (
    <a className="button-secondary" href={paths.together} data-testid={watchTestid.back} onClick={followInApp(paths.together)}>
      {t("Back to Friends")}
    </a>
  );
}

/** #1570: offered once the reopens have run out and, #1691, while one waits. */
function ReconnectNow({ className, onReconnect }: { className: string; onReconnect: () => void }): ReactElement {
  return (
    <button type="button" className={className} data-testid={watchTestid.reconnect} onClick={onReconnect}>
      {t("Reconnect now")}
    </button>
  );
}

export function WatchRoute({
  matchId,
  friendId,
  coop = false,
  token,
}: {
  matchId: string;
  friendId: string;
  /** R8491000: the bearer token the gate already resolved; the watch socket offers it, never reading storage. */
  token: string;
  /** R2881000: the game is a co-op one, drawn on the co-op board. */
  coop?: boolean;
}): ReactElement {
  useLocale();
  const { view, coopView, loadouts, portraits, automated, clock, connection, everDropped, reconnect, hand, relayed, sendEmote } = useWatch(matchId, friendId, coop, token);
  // R2990000–R2990002, R2990004: the watcher's own picks while the socket is open, the others' by `seq`.
  const sideline = useSideline({
    hand: connection === "open" ? hand : NO_HAND,
    emit: sendEmote,
    engine: getAudioEngine(),
    globalMute: useSetting("muteSpectatorEmotes"),
  });
  const lastRelaySeq = useRef(0);
  useEffect(() => {
    if (relayed === null || relayed.seq === lastRelaySeq.current) return;
    lastRelaySeq.current = relayed.seq;
    sideline.receive(relayed.watcher, relayed.emote);
  }, [relayed, sideline]);
  const lookup = useCatalogLookup();
  const [friends] = usePolled(() => getFriends({ keep: false }), null);
  const name = friends.kind === "ready" ? friends.value.friends.find((friend) => friend.profileId === friendId)?.username : undefined;
  const behind = Math.round(SPECTATE_DELAY_MS / MS_PER_SECOND);
  const shown = coop ? coopView : view;
  // #2974: a game with a result is over, whatever its socket does after (it closes as "closed" too).
  const finished = shown?.result != null;
  // #1570: the reopens ran out on a running game.
  const exhausted = connection === "closed" && !finished;
  // #1691: and while a reopen waits; a click opens the socket at once.
  const offerReconnect = exhausted || (connection === "connecting" && !finished);
  /** R7241000: the watch is open in another tab or on another device; Watch here takes it back. */
  const offerWatchHere = connection === "elsewhere" && !finished;
  // #2974: the friend's turn clock, counted down silently from the newest frame; a finished game has none.
  const turnClock = <WatchClock reading={finished ? null : clock} />;
  const status = (
    <>
      <span data-testid={watchTestid.status} data-connection={connection}>
        {name === undefined ? t("Watching your friend") : <Named text={t("Watching {name}")} name={name} />} ·{" "}
        {t("{seconds} s behind", { seconds: formatNumber(behind) })} · {finished ? t("Game over") : watchConnectionWords(connection, everDropped)}
      </span>
      {offerReconnect ? (
        <>
          {" "}
          <ReconnectNow className="link-button" onReconnect={reconnect} />
        </>
      ) : null}
      {offerWatchHere ? (
        <>
          {" "}
          <button type="button" className="link-button" data-testid={watchTestid.reconnect} onClick={reconnect}>
            {t("Watch here")}
          </button>
        </>
      ) : null}
    </>
  );

  let screen: ReactElement;
  if (connection === "refused") {
    screen = (
      <ShellPanel>
        <p className="notice" data-testid={watchTestid.refused} role="alert">
          {t("You can't watch this game. It may be over or full, or you may no longer be friends.")}
        </p>
        <div className="row">
          <BackToTogether />
        </div>
      </ShellPanel>
    );
  } else if (connection === "elsewhere" && shown === null) {
    // R7241000: another tab or device took the watch before the first view; nothing is loading,
    // and a press takes the watch back.
    screen = (
      <ShellPanel testId={watchTestid.waiting}>
        <p className="notice" data-testid={watchTestid.elsewhere} role="alert">
          {t("This game is open in another tab or on another device.")}
        </p>
        <div className="row">
          <button type="button" className="button-primary" data-testid={watchTestid.reconnect} onClick={reconnect}>
            {t("Watch here")}
          </button>
          <BackToTogether />
        </div>
      </ShellPanel>
    );
  } else if (shown === null && connection === "closed") {
    // #1599: the reopens ran out before any view; a spinner would be a dead end.
    screen = (
      <ShellPanel testId={watchTestid.waiting}>
        <p className="notice" data-testid={watchTestid.gone} role="alert">
          {t("This game can no longer be reached. It may be over, or the connection gave up.")}
        </p>
        <div className="row">
          <ReconnectNow className="button-primary" onReconnect={reconnect} />
          <BackToTogether />
        </div>
      </ShellPanel>
    );
  } else if (coopView !== null) {
    // R2881000: the friend's co-op seat, read-only, as the co-op replay draws a step.
    screen = (
      <div className="app-shell app-shell--wide watch-screen">
        <CatalogContext.Provider value={lookup}>
          <DuosChromeContext.Provider value={{ back: <BackLink to={paths.together} label="Back to Friends" showSettings={false} />, status, statusStays: true, clock: turnClock }}>
            <DuosBoard view={coopView} legal={NO_COOP_ACTIONS} onAction={IGNORE} pings={NO_PINGS} onPing={IGNORE} jloreCapped={false} replay drainWhenHidden sideline={sideline} />
          </DuosChromeContext.Provider>
        </CatalogContext.Provider>
      </div>
    );
  } else if (view !== null) {
    screen = (
      <div className="app-shell app-shell--wide watch-screen">
        <CatalogContext.Provider value={lookup}>
          <Game
            view={view}
            legal={NOTHING_LEGAL}
            onAction={IGNORE}
            // R7363001
            heading={t("Watching")}
            replay
            drainWhenHidden
            resultForm="chip"
            loadouts={loadouts}
            portraits={portraits}
            sideline={sideline}
            matchStatus={status}
            matchStatusStays
            phoneRailTop
            turnClock={turnClock}
            boardRail={
              <>
                <BackLink to={paths.together} label="Back to Friends" showSettings={false} />
                {/* R169: the friend's seat's live modifiers, from the newest view. */}
                <ModifierList view={view} opponentLabel={t("Opponent")} />
                {/* #7863: each seat a bot token drives, as the server marked it. */}
                <AutomatedSeatsLine automated={automated} viewer={view.viewer} own={{ label: t("Your friend") }} other={{ label: t("Opponent") }} />
              </>
            }
          />
        </CatalogContext.Provider>
      </div>
    );
  } else {
    screen = (
      <Loading what="Joining as a watcher…" slow testId={watchTestid.waiting}>
        <p className="auth-hint">{t("What you watch runs {seconds} seconds behind the game.", { seconds: formatNumber(behind) })}</p>
        <div className="row">
          <BackToTogether />
        </div>
      </Loading>
    );
  }

  return (
    <div className="watch-root" data-testid={watchTestid.screen} data-connection={connection}>
      {screen}
    </div>
  );
}
