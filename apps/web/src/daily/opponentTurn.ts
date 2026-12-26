// R9238000: the opponent's moves on a daily board, a step at a time as the replay player shows them. When a game opens
// and they have acted since the player did, their actions play from the position the player left; "Replay last turn"
// shows their whole last turn again. Every step is the server's view for this seat (rule 7).
//
// A span that reaches the game as it stands ends on the live board itself, so the last action animates into a board the
// player can use. Any other span ends on a fresh board: what the player did since is not played again.

import { useCallback, useEffect, useRef, useState, useSyncExternalStore } from "react";

import type { ReplayStep } from "@jackioh/engine";

import { useFxSettings } from "../fx/settings.ts";
import { scaleForSpeed } from "../game/animations.ts";
import { getOpponentTurn, type DailyGame } from "../net/daily.ts";
import { messageOf } from "../net/errors.ts";
import { REPLAY_PLAY_GAP_MS } from "../replay/config.ts";
import { useBoardBusy } from "../replay/ReplayPlayer.tsx";
import { DAILY_PLAYBACK_WAIT_MS } from "./config.ts";

type Playback = { steps: readonly ReplayStep[]; at: number; endsLive: boolean };

/** The steps of one span, however many pages they take, and whether it reaches the game as it stands. */
async function loadSpan(matchId: string, which: "unseen" | "turn"): Promise<Omit<Playback, "at"> | null> {
  const first = await getOpponentTurn(matchId);
  const span = first[which];
  if (span === null) return null;
  const steps = first.steps.filter((step) => step.step >= span.from && step.step <= span.to);
  if (steps[0]?.step !== span.from) steps.length = 0;
  while (steps.length <= span.to - span.from) {
    const next = span.from + steps.length;
    const page = (await getOpponentTurn(matchId, next)).steps.filter((step) => step.step <= span.to);
    if (page[0]?.step !== next) throw new Error(`the opponent's turn did not hold step ${String(next)}`);
    steps.push(...page);
  }
  const endsLive = span.to === first.seq;
  return { steps: endsLive ? steps.slice(0, -1) : steps, endsLive };
}

function watchVisible(changed: () => void): () => void {
  document.addEventListener("visibilitychange", changed);
  return () => {
    document.removeEventListener("visibilitychange", changed);
  };
}

export type OpponentTurn = {
  /** The step on the board; null shows the game as it stands. */
  step: ReplayStep | null;
  /** A game just opened waits for its first step, so the board never shows how the turn ended first. */
  opening: boolean;
  loading: boolean;
  /** Counts the boards that must start fresh, so a move back or a jump never animates. */
  board: number;
  /** Whether the opponent has taken a turn to show. */
  canReplay: boolean;
  /** An answer for the board; only a game's first starts a playback. */
  opened: (answer: DailyGame) => void;
  replay: () => void;
  skip: () => void;
};

export function useOpponentTurn(game: DailyGame | null, root: HTMLElement | null, onError: (message: string | null) => void): OpponentTurn {
  const [playback, setPlayback] = useState<Playback | null>(null);
  const [opening, setOpening] = useState(false);
  const [loading, setLoading] = useState(false);
  const [board, setBoard] = useState(0);
  /** The seq a load found no turn at. */
  const [noneAt, setNoneAt] = useState<number | null>(null);
  const openedFor = useRef<string | null>(null);
  /** The newest playback asked for: an older one's answer is dropped. */
  const wanted = useRef(0);
  const [fx] = useFxSettings();
  const busy = useBoardBusy(root);
  const visible = useSyncExternalStore(watchVisible, () => document.visibilityState !== "hidden");

  const settle = useCallback((): void => {
    wanted.current += 1;
    setPlayback(null);
    setOpening(false);
    setLoading(false);
  }, []);
  useEffect(
    () => () => {
      wanted.current += 1;
    },
    [],
  );

  const opened = useCallback(
    (answer: DailyGame): void => {
      if (openedFor.current === answer.matchId) return;
      openedFor.current = answer.matchId;
      settle();
      setNoneAt(null);
      if (answer.opponentTurn !== "new") return;
      const ticket = wanted.current;
      setOpening(true);
      const giveUp = window.setTimeout(() => {
        if (wanted.current === ticket) settle();
      }, DAILY_PLAYBACK_WAIT_MS);
      loadSpan(answer.matchId, "unseen")
        // The board opens as it stands; Replay last turn asks again and says why.
        .catch(() => null)
        .then((loaded) => {
          window.clearTimeout(giveUp);
          if (wanted.current !== ticket) return;
          setOpening(false);
          if (loaded !== null) setPlayback({ ...loaded, at: 0 });
        });
    },
    [settle],
  );

  const matchId = game?.matchId ?? null;
  const seq = game?.seq ?? null;
  const replay = useCallback((): void => {
    if (matchId === null) return;
    settle();
    const ticket = wanted.current;
    setLoading(true);
    onError(null);
    loadSpan(matchId, "turn").then(
      (loaded) => {
        if (wanted.current !== ticket) return;
        setLoading(false);
        if (loaded === null) {
          setNoneAt(seq);
          return;
        }
        setBoard((before) => before + 1);
        setPlayback({ ...loaded, at: 0 });
      },
      (cause: unknown) => {
        if (wanted.current !== ticket) return;
        setLoading(false);
        onError(messageOf(cause));
      },
    );
  }, [matchId, seq, settle, onError]);

  const skip = useCallback((): void => {
    settle();
    setBoard((before) => before + 1);
  }, [settle]);

  // The next step a gap after the board settles, as the replay player's Play. A hidden tab waits: nobody is watching.
  useEffect(() => {
    if (playback === null || busy || !visible) return;
    const timer = window.setTimeout(() => {
      if (playback.at + 1 < playback.steps.length) {
        setPlayback({ ...playback, at: playback.at + 1 });
        return;
      }
      setPlayback(null);
      if (!playback.endsLive) setBoard((before) => before + 1);
    }, scaleForSpeed(REPLAY_PLAY_GAP_MS, fx.speed));
    return () => {
      window.clearTimeout(timer);
    };
  }, [playback, busy, visible, fx.speed]);

  const known = game?.opponentTurn ?? "none";
  return {
    step: playback?.steps[playback.at] ?? null,
    opening,
    loading,
    board,
    canReplay: known !== "none" && noneAt !== seq,
    opened,
    replay,
    skip,
  };
}
