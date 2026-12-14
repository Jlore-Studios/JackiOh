// The Duos co-op board (#936 S8, B61–B64; R2095000): Game.tsx for the seat's own duel, around it the life and
// teammate strips, the portal, the Both boards toggle, the pass control and the pings. Game.tsx stays the one
// board: the own duel is `<Game view={view.own}>`, its moves wrapped in `{kind: "duel"}`.
// The portal flips it to the teammate's view (B23) as `replay` with no legal action: read-only (B63). Each has
// its own key, so neither animates the other duel's events; the wide `duos-both` toggle shows both, `silent`
// so two mounted boards play one duel's cues.
// CLAUDE.md rule 7: nothing here decides a rule. Pass is live exactly when `legal` lists that card's `pass`
// (B19), the concede offer when it lists `concede` (B11); the board's Concede is the team's (B10). Game's R345
// preference is pinned off (B9); draw offers are refused (B10).
// PASSING (B62; R2095000, #2619): only the pass control on the seat's own hand card passes; a drop on the
// portal or the teammate's board passes nothing. The Trade control (R1838000) rides the same bar.
// PINGS (B64): a ping marks its place for PING_SHOW_MS on the board showing its duel; one on the other
// flashes the portal. REPLAY (#965): `replay` draws a finished game's step for `DuosReplay.tsx`, both Games
// read-only. #1755: "View the board" folds the team's result panel to the rail's "Result". R2092000: the
// panel draws the chrome's `playAgain` and decides nothing. R3731002: every part reads the seat, its team
// and its teammate off `view.seat`, so a 2v2's team B person sees their own duel as its Player 2, their
// team first.

import {
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactElement,
} from "react";

import type { ActionBody, CombatForecast, PlayerView } from "@jackioh/shared";
import { PING_SHOW_MS } from "@jackioh/server-config";

import type { DuosActionBody } from "../wire/generated/DuosActionBody.ts";
import type { DuosResult } from "../wire/generated/DuosResult.ts";
import type { DuosSeat } from "../wire/generated/DuosSeat.ts";
import type { DuosView } from "../wire/generated/DuosView.ts";
import type { GameOverReason } from "../wire/generated/GameOverReason.ts";
import { announceWallet } from "../economy/wallet.ts";
import XpReveal from "../economy/XpReveal.tsx";
import type { GameEconomy } from "../economy/xp.ts";
import Game from "../game/Game.tsx";
import { outcomeFor, resultReason, type ResultOutcome } from "../game/Result.tsx";
import { MainMenuButton } from "../game/MainMenuButton.tsx";
import { ModifierList } from "../game/ModifierList.tsx";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import type { PingKind, PingTarget, ReceivedPing } from "../net/duos.ts";
import { useBoardBusy } from "../replay/ReplayPlayer.tsx";
import type { GameSideline } from "../sideline/useSideline.ts";
import { tradeOfferFor } from "../game/TradeControl.tsx";
import { CardActions, type PingMarker } from "./CardActions.tsx";
import { DUOS_BOTH_KEY } from "./config.ts";
import { DuosChromeContext, type DuosPlayAgain } from "./context.ts";
import { LifeStrip, TeammateStrip } from "./LifeStrip.tsx";
import { PING_LABEL } from "./pings.ts";
import { duelOf, seatLabel, teamOf, teammateOf } from "./seats.ts";
import { playPingSound, playResultSting } from "./sounds.ts";
import { spotOfTarget } from "./spots.ts";
import { duosTestid } from "./testids.ts";
import { getStored, removeStored, setStored } from "../net/storage.ts";
import "./duos.css";

export type DuosBoardProps = {
  view: DuosView;
  legal: readonly DuosActionBody[];
  onAction: (body: DuosActionBody) => void;
  pings: readonly ReceivedPing[];
  onPing: (ping: PingKind, target: PingTarget) => void;
  error?: string | null;
  /** R1483000: the server's per-seat flag for whether the daily cap held this seat's pay back. */
  jloreCapped: boolean;
  /** #1664: what the result paid this seat's person, from the server's last view; none when it paid nothing. */
  economy?: GameEconomy | null;
  /**
   * R3477000: the engine's forecast of the attacks the seat is offered, from the server's last view; drawn
   * on the own board while it aims one, never on the teammate's or a replay's. Absent or null, none.
   */
  forecast?: CombatForecast | null;
  /** #965: a finished game's step to look at (`DuosReplay.tsx`): nothing is offered, and nothing is sent. */
  replay?: boolean;
  /**
   * R4606000: one object per match; remounts under the same key keep the match's music. Absent, the
   * board mints one per mount (a live co-op match, where only the inner `Game` remounts).
   */
  musicKey?: object;
  /**
   * R6234000: the key the result sting's once-guard reads, apart from the music key: a live route keeps
   * one per match id, so the board's remount (Watch the replay, then Back) does not sound it again
   * while the music still restarts on its own key (R4606000). Absent, the guard reads the music key.
   */
  stingKey?: object;
  /**
   * R3497000: a live co-op board drains its animation queue while the page is hidden, as the 1v1
   * board does. The teammate's `silent` board and replay boards never drain.
   */
  drainWhenHidden?: boolean;
  /** R2990004: the watchers' emotes, drawn on one board: the own one, or the teammate's while the portal shows it alone. */
  sideline?: GameSideline;
};

type Showing = "own" | "teammate";

/** What the teammate's board is offered: nothing (B63). */
const NOTHING: readonly ActionBody[] = [];

function ignore(): void {}

/** R2095000: the Both boards choice, kept per device. */
function readBoth(): boolean {
  return getStored(DUOS_BOTH_KEY) === "1";
}

function storeBoth(both: boolean): void {
  // Blocked storage: the choice lasts as long as the page does.
  if (both) setStored(DUOS_BOTH_KEY, "1");
  else removeStored(DUOS_BOTH_KEY);
}

/**
 * The time the pings are judged at: read as the board mounts and again as each shown ping's PING_SHOW_MS
 * runs out, so each goes on time (one already out when it arrives goes at once).
 */
function usePingNow(pings: readonly ReceivedPing[]): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const ends = pings.map((ping) => ping.at + PING_SHOW_MS).filter((end) => end > now);
    if (ends.length === 0) return undefined;
    const timer = window.setTimeout(() => {
      setNow(Date.now());
    }, Math.max(0, Math.min(...ends) - Date.now()));
    return () => {
      window.clearTimeout(timer);
    };
  }, [pings, now]);
  return now;
}

/** The teammate's pings play their sound once each, as they land (B64); the seat's own are silent. */
function usePingSounds(pings: readonly ReceivedPing[], seat: DuosSeat): void {
  const heard = useRef(new Set<ReceivedPing>());
  useEffect(() => {
    const seen = heard.current;
    for (const ping of pings) {
      if (seen.has(ping)) continue;
      seen.add(ping);
      if (ping.from !== seat && Date.now() - ping.at < PING_SHOW_MS) playPingSound(ping.ping);
    }
    for (const old of [...seen]) {
      if (!pings.includes(old)) seen.delete(old);
    }
  }, [pings, seat]);
}

type DuelResult = NonNullable<PlayerView["result"]>;

/** The first letter in lower case, so a sentence reads after "On your board:"; a script with no case is unchanged. */
function lowerFirst(text: string): string {
  return text.charAt(0).toLowerCase() + text.slice(1);
}

/**
 * #3697: how the teammate's duel ended, in the teammate's seat's words ("you" there is the teammate); `outcome` is the
 * teammate's own (`outcomeFor`, R1843004). Only the endings a duel hands the game by `duelResult` and the issue lists
 * have words (R850, R1843000, R1843001, R1843002); null for the rest, so the caller keeps its old line.
 */
function teammateReason(outcome: ResultOutcome, result: DuelResult): string | null {
  switch (result.reason) {
    case "alt-win":
      if (outcome === "draw") return t("Both players met a winning condition.");
      return outcome === "win"
        ? t("Your teammate met their winning condition.")
        : t("Their opponent met their own winning condition.");
    case "won-by-effect":
      return outcome === "win" ? t("Your teammate's card won the game.") : t("Their opponent's card won the game.");
    case "voted-out":
      return outcome === "win" ? t("Their opponent was voted out of the game.") : t("Your teammate was voted out of the game.");
    case "both-voted-out":
      return t("Both players were voted out together.");
    case "fled":
      if (outcome === "win") return t("Your teammate escaped the universe. Their opponent draws.");
      return result.winner === "draw"
        ? t("Both players escaped the universe.")
        : t("Their opponent escaped the universe. Your teammate draws.");
    case "fled-decisive":
      return outcome === "win"
        ? t("Your teammate escaped the universe and left their opponent behind.")
        : t("Their opponent escaped the universe and left your teammate behind.");
    default:
      return null;
  }
}

/** #3697: why a `duelResult` ended the game: the board whose duel ended, the seat's own first, and how. */
function duelReason(view: DuosView): string {
  const own = view.own.result;
  if (own !== null) {
    const why = t(resultReason(outcomeFor(own, view.own.viewer), own.reason, own.winner));
    return t("On your board: {reason}", { reason: lowerFirst(why) });
  }
  const mate = view.teammate.result;
  const said = mate === null ? null : teammateReason(outcomeFor(mate, view.teammate.viewer), mate);
  return said === null ? t("One of the duels decided the game.") : t("On your teammate's board: {reason}", { reason: lowerFirst(said) });
}

/**
 * R6234000: the team reason behind a folded duel result, as a real `GameOverReason`, so the
 * board's `data-reason` stays meaningful. `duelResult` is decided by a duel, so a fold there reads
 * the deciding duel's own reason; every other team reason has its own stand-in.
 */
function foldedReason(teamResult: DuosResult, view: DuosView): GameOverReason {
  switch (teamResult.reason) {
    case "concede":
      return "concede";
    case "poolEmptied":
      return "hero-death";
    case "turnCap":
      return "turn-cap";
    case "ceiling":
      return "match-ceiling";
    case "voided":
      return "voided";
    default:
      return view.own.result?.reason ?? view.teammate.result?.reason ?? "hero-death";
  }
}

/**
 * R6234000: the duel view the board shows once the team game is over. A duel that decided the
 * game keeps its own result; any other shown duel reads the team result folded in, won or lost
 * from the seat's side, a draw staying a draw. The fed music, crowd and chip then end the game as
 * in 1v1, while the words stay the team panel's (`resultWords`), never the folded reason's.
 */
function foldedDuel(view: DuosView, duel: PlayerView): PlayerView {
  const teamResult = view.result;
  if (teamResult === null || duel.result !== null) return duel;
  const team = teamOf(view.seat);
  const winner = teamResult.outcome === "draw" ? "draw" : teamResult.winner === team ? duel.viewer : duel.viewer === "p1" ? "p2" : "p1";
  return { ...duel, result: { winner, reason: foldedReason(teamResult, view) } };
}

/** R6234000: the match keys whose team-result sting has played, so portal flips and remounts play it once. */
const playedStingKeys = new WeakSet<object>();

function resultWords(result: DuosResult, view: DuosView): { outcome: "win" | "loss" | "draw"; heading: string; reason: string } {
  const team = teamOf(view.seat);
  const outcome = result.outcome === "draw" ? "draw" : result.winner === team ? "win" : "loss";
  const heading = outcome === "win" ? t("Your team won") : outcome === "loss" ? t("Your team lost") : t("Draw");
  switch (result.reason) {
    case "poolEmptied":
      return {
        outcome,
        heading,
        reason:
          outcome === "draw"
            ? t("Both pools ran out together.")
            : outcome === "win"
              ? t("The enemy team's pool ran out.")
              : t("Your team's pool ran out."),
      };
    case "concede":
      return { outcome, heading, reason: outcome === "win" ? t("The enemy team conceded.") : t("Your team conceded.") };
    case "turnCap":
      return { outcome, heading, reason: t("The turn limit was reached.") };
    case "duelResult":
      return { outcome, heading, reason: duelReason(view) };
    case "ceiling":
      return { outcome, heading, reason: t("The game ran out of time.") };
    case "voided":
      return { outcome, heading, reason: t("A Glitch voided one of the duels.") };
    default:
      return { outcome, heading, reason: "" };
  }
}

/** R2092000: the Play again line, from the route's last read and the last offer's refusal; none for a 2v2 (R3731003). */
function againLine(again: DuosPlayAgain | undefined): { words: string; alert: boolean } | null {
  if (again === undefined) return null;
  const status = again.status;
  if (status?.unavailable === true) return null;
  if (status !== null && !status.teammateHere) return { words: t("Your teammate has left"), alert: false };
  if (again.refusal !== null) return { words: t(again.refusal), alert: true };
  if (status === null || status.matchId !== null) return null;
  if (status.youOffered) return { words: t("Waiting for your teammate…"), alert: false };
  if (status.teammateOffered) return { words: t("Your teammate wants to play again"), alert: false };
  return null;
}

/** B11: the team's concede, offered by one seat and agreed by the other; agreeing asks twice. */
function ConcedeControl({ view, live, onConcede }: { view: DuosView; live: boolean; onConcede: () => void }): ReactElement | null {
  // The first click answers one offer: the seat that made it and the round it stands in (an offer lapses
  // with its round and cannot be withdrawn), so a later offer from the same seat starts at the first click.
  const [armedFor, setArmedFor] = useState<{ seat: DuosSeat; round: number } | null>(null);
  if (view.result !== null) return null;
  const offeredBy = view.concedeOfferedBy;
  if (offeredBy === view.seat) {
    return (
      <p className="duos-concede__status" data-testid={duosTestid.concedeStatus} role="status">
        {t("You offered to concede. If your teammate agrees, the game ends.")}
      </p>
    );
  }
  const offered = offeredBy !== null;
  const armed = offered && armedFor !== null && armedFor.seat === offeredBy && armedFor.round === view.round;
  return (
    <div className="duos-concede">
      {offered ? (
        <p className="duos-concede__status" data-testid={duosTestid.concedeStatus} role="status">
          {t("Your teammate offers to concede.")}
        </p>
      ) : null}
      <button
        type="button"
        className="duos-concede__button button-danger"
        data-testid={duosTestid.concede}
        data-armed={armed ? "true" : undefined}
        disabled={!live}
        onClick={() => {
          if (offered && !armed) {
            setArmedFor({ seat: offeredBy, round: view.round });
            return;
          }
          setArmedFor(null);
          onConcede();
        }}
      >
        {!offered ? t("Offer to concede") : armed ? t("Confirm: concede the game") : t("Concede with your teammate")}
      </button>
    </div>
  );
}

function ResultPanel({
  view,
  jloreCapped,
  economy,
  onShowBoard,
  onWatchReplay,
  onLeave,
  leaveRoute,
  onMenu,
  playAgain,
}: {
  view: DuosView;
  jloreCapped: boolean;
  economy: GameEconomy | null;
  onShowBoard: () => void;
  onWatchReplay: (() => void) | undefined;
  onLeave: (() => void) | undefined;
  leaveRoute: string | undefined;
  onMenu: (() => void) | undefined;
  playAgain: DuosPlayAgain | undefined;
}): ReactElement | null {
  // #1755: the panel focuses its first way on as it mounts (the rail's "Result" mounts it afresh).
  const actions = useRef<HTMLDivElement>(null);
  useEffect(() => {
    actions.current?.querySelector<HTMLElement>("button, a")?.focus({ preventScroll: true });
  }, []);
  if (view.result === null) return null;
  const words = resultWords(view.result, view);
  const line = againLine(playAgain);
  return (
    <div className="duos-result" data-testid={duosTestid.result} data-outcome={words.outcome} role="dialog" aria-label={words.heading}>
      <h2 className="duos-result__heading">{words.heading}</h2>
      {words.reason === "" ? null : <p className="duos-result__reason">{words.reason}</p>}
      {jloreCapped ? (
        <p className="duos-result__note" data-testid={duosTestid.resultJlore}>
          {t("Daily Jlore reached")}
        </p>
      ) : null}
      {/* #1664: the tracks the game moved, level by level with their rewards, and the quests it completed. */}
      {economy === null ? null : <XpReveal economy={economy} />}
      <div className="row duos-result__actions" ref={actions}>
        <button type="button" data-testid={duosTestid.resultBoard} onClick={onShowBoard}>
          {t("View the board")}
        </button>
        {onWatchReplay === undefined ? null : (
          <button type="button" data-testid={duosTestid.resultReplay} onClick={onWatchReplay}>
            {t("Watch the replay")}
          </button>
        )}
        {/* R3731003: a 2v2 offers no Play again. */}
        {playAgain === undefined || playAgain.status?.teammateHere !== true || playAgain.status.unavailable === true ? null : (
          <button
            type="button"
            className="button-primary"
            data-testid={duosTestid.resultAgain}
            disabled={playAgain.offering}
            aria-busy={playAgain.offering}
            onClick={playAgain.offer}
          >
            {t("Play again")}
          </button>
        )}
        {onLeave === undefined ? null : (
          <button type="button" data-testid={duosTestid.resultBack} data-route={leaveRoute} onClick={onLeave}>
            {t("Back to Play together")}
          </button>
        )}
        {/* #4742, R4742000: after the way back to the hub, out to the Play menu; /dev/duos has no route to leave for. */}
        {onMenu === undefined ? null : <MainMenuButton testid={duosTestid.resultMenu} onClick={onMenu} />}
      </div>
      {line === null ? null : (
        <p className="duos-result__note" data-testid={duosTestid.resultAgainStatus} role={line.alert ? "alert" : "status"}>
          {line.words}
        </p>
      )}
    </div>
  );
}

export function DuosBoard({
  view,
  legal,
  onAction,
  pings,
  onPing,
  error,
  jloreCapped,
  economy = null,
  forecast = null,
  replay = false,
  musicKey: musicKeyProp,
  stingKey: stingKeyProp,
  sideline,
  drainWhenHidden,
}: DuosBoardProps): ReactElement {
  useLocale();
  // #1664: the result paid this seat's person, so the pill reads the wallet again, once however many views say so.
  const paid = economy !== null;
  useEffect(() => {
    if (paid) announceWallet();
  }, [paid]);
  const chrome = useContext(DuosChromeContext);
  // The board's element as state, for the card bar: set as it mounts, so a ping already up is marked
  // on the first render rather than a frame later (CardActions.tsx).
  const [host, setHost] = useState<HTMLDivElement | null>(null);
  // R2095000: the teammate board's own host, a copy of the one above, so its card bar and ping
  // markers are laid over its own board, not the seat's.
  const [mateHost, setMateHost] = useState<HTMLDivElement | null>(null);
  // The team's result waits for the duel's last burst to play, as the 1v1 result does (Game.tsx).
  const boardBusy = useBoardBusy(host);
  const [showing, setShowing] = useState<Showing>("own");
  const [both, setBoth] = useState<boolean>(readBoth);
  const showBoth = both && !replay;
  const [boardAfterResult, setBoardAfterResult] = useState(false);
  // #1755: "View the board" folds the result to the rail's "Result", which takes the focus the panel
  // had and opens it again, as the 1v1 result's chip does (Result.tsx).
  const reopen = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (boardAfterResult) reopen.current?.focus({ preventScroll: true });
  }, [boardAfterResult]);

  // R4606000: one music key per mounted co-op match, so portal flips keep the match's music. A
  // co-op replay passes its own key down, outliving this board's remounts on every backward step.
  const ownMusicKey = useMemo(() => ({}), []);
  const musicKey = musicKeyProp ?? ownMusicKey;
  const stingKey = stingKeyProp ?? musicKey;
  const seat = view.seat;
  const mate = teammateOf(seat);
  const slot = duelOf(seat);
  const shownDuel = showing === "own" ? slot : duelOf(mate);
  const shownView = showing === "own" ? view.own : view.teammate;
  const over = view.result !== null;
  // R6234000: each shown duel reads the team result folded in where its own duel ended nothing.
  const foldedOwn = foldedDuel(view, view.own);
  const foldedMate = foldedDuel(view, view.teammate);
  // R6234000: the chip names the team's ending in the team panel's words, never the folded reason's.
  const teamReason = view.result === null ? undefined : resultWords(view.result, view).reason;
  // R6234000: the chip reopens the team's result panel; a replay has no panel to reopen.
  const openTeamResult = replay
    ? undefined
    : (): void => {
        setBoardAfterResult(false);
      };
  const openTeamResultTestId = replay ? undefined : duosTestid.resultOpen;

  // R6234000: the seat's win, lose or draw sting when the team result arrives on a shown duel its
  // own duel never ended. These endings send no duel `gameOver` event, so nothing else sounds it;
  // a duel that decided the game sounds its own through its board. Once per match key.
  useEffect(() => {
    if (view.result === null || shownView.result !== null) return;
    if (playedStingKeys.has(stingKey)) return;
    playedStingKeys.add(stingKey);
    playResultSting(resultWords(view.result, view).outcome);
  }, [view, shownView, stingKey]);

  const duelLegal = useMemo(() => legal.flatMap((body) => (body.kind === "duel" ? [body.body] : [])), [legal]);
  const passLegal = useMemo(
    () => new Set(legal.flatMap((body) => (body.kind === "pass" ? [body.instanceId] : []))),
    [legal],
  );
  const concedeLegal = legal.some((body) => body.kind === "concede");
  // R3477000: the own duel's forecast; a replay's board, which is offered nothing, shows none.
  const ownForecast = replay || forecast === null ? undefined : forecast;

  const sendDuel = useCallback(
    (body: ActionBody) => {
      // B10: a duel's own concede is refused in Duos; the board's Concede means the team's.
      onAction(body.type === "concede" ? { kind: "concede" } : { kind: "duel", body });
    },
    [onAction],
  );
  const sendPass = useCallback(
    (instanceId: string) => {
      const body = legal.find((entry) => entry.kind === "pass" && entry.instanceId === instanceId);
      if (body !== undefined) onAction(body);
    },
    [legal, onAction],
  );
  const sendConcede = useCallback(() => {
    const body = legal.find((entry) => entry.kind === "concede");
    if (body !== undefined) onAction(body);
  }, [legal, onAction]);
  // R1838000: a Trade is a duel move: the listed `trade`, in its envelope, or nothing.
  const sendTrade = useCallback(
    (instanceId: string) => {
      const body = duelLegal.find((entry) => entry.type === "trade" && entry.instanceId === instanceId);
      if (body !== undefined) sendDuel(body);
    },
    [duelLegal, sendDuel],
  );

  // B64: the pings still up, marked on the board that shows their duel.
  usePingSounds(pings, seat);
  const now = usePingNow(pings);
  const livePings = pings.filter((ping) => now - ping.at < PING_SHOW_MS);
  const markersFor = (boardView: PlayerView, duel: 0 | 1): PingMarker[] =>
    livePings.flatMap((ping, index) => {
      const spot = spotOfTarget(ping.target, boardView, duel);
      return spot === null
        ? []
        : [{ key: `${ping.from}-${String(ping.at)}-${String(index)}`, spot, ping: ping.ping, from: ping.from, mine: ping.from === seat }];
    });
  const markersOwn = markersFor(view.own, slot);
  const markersMate = markersFor(view.teammate, duelOf(mate));
  const markers = showing === "own" ? markersOwn : markersMate;
  // R2095000: the portal flashes for a ping on the duel it does not show (unseen on a wide screen,
  // where CSS hides the portal).
  const flash = livePings.some((ping) => ping.from !== seat && ping.target.duel !== shownDuel);
  const heard = [...livePings].reverse().find((ping) => ping.from !== seat);

  // B4, R1168001: whose turn the round is on in the seat's own duel. The duel's active player may be
  // a turn ahead of the round there, when its round's turn ended as it began.
  const ended = view.team.ended[slot] === true;
  const ourTurn = view.roundSeats[slot] === seat;

  const rail = (
    <div className="duos-rail">
      {chrome?.back}
      <p className="duos-round" data-testid={duosTestid.round} data-round={view.round}>
        {view.round === 0 ? t("Mulligan") : t("Round {n}", { n: formatNumber(view.round) })}
        {view.round === 0 || over ? null : <> · {ourTurn ? t("Your team's turn") : t("Enemy team's turn")}</>}
        {" · "}
        {t("You are {seat}", { seat: seatLabel(seat) })}
        {replay && view.result !== null ? <> · {resultWords(view.result, view).heading}</> : null}
      </p>
      <LifeStrip view={view} />
      <TeammateStrip view={view} link={chrome?.teammate ?? null} />
      <div className="duos-rail__row">
        <button
          type="button"
          className="duos-portal"
          data-testid={duosTestid.portal}
          data-showing={showing}
          data-flash={flash ? "ping" : undefined}
          aria-pressed={showing === "teammate"}
          onClick={() => {
            setShowing((current) => (current === "own" ? "teammate" : "own"));
          }}
        >
          {showing === "own" ? t("Teammate's board") : t("Back to your board")}
        </button>
        {!replay ? (
          <button
            type="button"
            className="duos-both-toggle"
            data-testid={duosTestid.both}
            aria-pressed={both}
            onClick={() => {
              const next = !both;
              setBoth(next);
              storeBoth(next);
              // Both boards open on the own one, which carries the rail.
              if (next) setShowing("own");
            }}
          >
            {t("Both boards")}
          </button>
        ) : null}
        {replay ? null : <ConcedeControl view={view} live={concedeLegal} onConcede={sendConcede} />}
        {/* R169: the seat's own duel's live modifiers in full, whichever board the portal shows. */}
        <ModifierList view={view.own} opponentLabel={t("Opponent")} />
        {over && boardAfterResult && !replay ? (
          <button
            ref={reopen}
            type="button"
            data-testid={duosTestid.resultReopen}
            onClick={() => {
              setBoardAfterResult(false);
            }}
          >
            {t("Result")}
          </button>
        ) : null}
      </div>
      {!replay && !over && ended ? (
        <p className="duos-waiting" data-testid={duosTestid.waiting} role="status">
          {t("Waiting for your teammate")}
        </p>
      ) : null}
    </div>
  );

  // The seat's own board, the same whether it is drawn alone or beside the teammate's; `chromed`
  // when it carries the rail, with the clock and the status (R2095000).
  const ownBoard = (chromed: boolean): ReactElement => (
    <Game
      key="board-own"
      view={foldedOwn}
      legal={replay ? NOTHING : duelLegal}
      onAction={replay ? ignore : sendDuel}
      forecast={ownForecast}
      replay={replay}
      musicKey={musicKey}
      drainWhenHidden={drainWhenHidden ?? !replay}
      wearCosmetics
      error={error ?? null}
      autoEndTurn={false}
      resultForm="chip"
      resultReason={teamReason}
      onOpenResult={openTeamResult}
      openResultTestId={openTeamResultTestId}
      turnClock={chromed ? chrome?.clock : undefined}
      matchStatus={chromed ? chrome?.status : undefined}
      boardRail={chromed ? rail : undefined}
      tradeBar={false}
      sideline={sideline}
    />
  );

  return (
    <div
      className="duos-board"
      ref={showBoth ? undefined : setHost}
      data-testid={duosTestid.board}
      data-seat={seat}
      data-showing={showing}
      data-duel={shownDuel}
      data-both={showBoth}
    >
      {/* R2095000: the rail, with the clock and the status, rides the board `showing` names, as
          the single board's does, so a narrowed screen, which draws only that board, keeps the
          portal to flip back. */}
      {showBoth ? (
        <div className="duos-both">
          <div className="duos-board-own" data-testid={duosTestid.boardOwn} ref={setHost}>
            {ownBoard(showing === "own")}
            <CardActions
              key="actions-own"
              container={host}
              view={view.own}
              duel={slot}
              enabled={!over}
              pass={{ legal: passLegal, cost: view.team.passCost, left: view.team.passesLeft[slot] ?? 0 }}
              onPass={sendPass}
              trade={tradeOfferFor(view.own, duelLegal)}
              onTrade={sendTrade}
              onPing={onPing}
              markers={markersOwn}
            />
          </div>
          <div className="duos-board-teammate" data-testid={duosTestid.boardTeammate} ref={setMateHost}>
            <Game
              key="board-teammate"
              view={foldedMate}
              legal={NOTHING}
              onAction={ignore}
              replay
              silent
              musicKey={musicKey}
              resultForm="chip"
              resultReason={teamReason}
              onOpenResult={openTeamResult}
              openResultTestId={openTeamResultTestId}
              turnClock={showing === "teammate" ? chrome?.clock : undefined}
              matchStatus={showing === "teammate" ? chrome?.status : undefined}
              boardRail={showing === "teammate" ? rail : undefined}
            />
            <CardActions
              key="actions-teammate"
              container={mateHost}
              view={view.teammate}
              duel={duelOf(mate)}
              enabled={!over}
              pass={null}
              onPass={sendPass}
              trade={null}
              onPing={onPing}
              markers={markersMate}
            />
          </div>
        </div>
      ) : showing === "own" ? (
        ownBoard(true)
      ) : (
        <Game
          key="board-teammate"
          view={foldedMate}
          legal={NOTHING}
          onAction={ignore}
          replay
          musicKey={musicKey}
          resultForm="chip"
          resultReason={teamReason}
          onOpenResult={openTeamResult}
          openResultTestId={openTeamResultTestId}
          turnClock={chrome?.clock}
          matchStatus={chrome?.status}
          boardRail={rail}
          // R2990004: the one board drawn keeps the strip while the portal shows the teammate's duel.
          sideline={sideline}
        />
      )}
      {replay || showBoth ? null : (
        <CardActions
          key={`actions-${showing}`}
          container={host}
          view={shownView}
          duel={shownDuel}
          enabled={!over}
          pass={showing === "own" ? { legal: passLegal, cost: view.team.passCost, left: view.team.passesLeft[slot] ?? 0 } : null}
          onPass={sendPass}
          trade={showing === "own" ? tradeOfferFor(view.own, duelLegal) : null}
          onTrade={sendTrade}
          onPing={onPing}
          markers={markers}
        />
      )}
      <p className="duos-sr-only" role="status" aria-live="polite">
        {heard === undefined ? "" : t("{seat}: {ping}", { seat: seatLabel(heard.from), ping: t(PING_LABEL[heard.ping]) })}
      </p>
      {over && !boardAfterResult && !replay && !boardBusy ? (
        <ResultPanel
          view={view}
          jloreCapped={jloreCapped}
          economy={economy}
          onShowBoard={() => {
            setBoardAfterResult(true);
          }}
          onWatchReplay={chrome?.onWatchReplay}
          onLeave={chrome?.onLeave}
          leaveRoute={chrome?.leaveRoute}
          onMenu={chrome?.onMenu}
          playAgain={chrome?.playAgain}
        />
      ) : null}
    </div>
  );
}
