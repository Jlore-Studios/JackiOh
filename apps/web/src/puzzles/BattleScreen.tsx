// `/puzzles/battle[?id=]` (#8361, §17.11): the rated queue, and one Rush battle: its countdown, both scores while it
// runs, and how it was decided. A simulated opponent is drawn as anyone is: the server marks none (R8359003).

import { useCallback, useEffect, useState, type ReactElement } from "react";

import { RUSH_BATTLE_POLL_MS } from "@jackioh/server-config";

import { LoadFailed } from "../failed/LoadFailed.tsx";
import { anchorDeadline, defaultMonotonic, pollWhileVisible } from "../game/net.ts";
import { secondsLeft } from "../game/clockUrgency.ts";
import { DeadlineAlarm } from "../game/DeadlineAlarm.tsx";
import { useScreenAwake } from "../game/screenAwake.ts";
import { useVisibleNow } from "../game/visibleNow.ts";
import { formatNumber, t, together, useLocale } from "../i18n/i18n.ts";
import { messageOf } from "../net/errors.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { navigate, paths, rushBattlePath, useLeaveGuard } from "../net/navigate.ts";
import { askRushQueue, getOwnPuzzles, getRushBattle, leaveRushQueue, type BattleSide, type Puzzler, type RushBattle } from "../net/puzzles.ts";
import { createRushChallenge } from "../net/social.ts";
import type { PracticeHost } from "../practice/host.ts";
import { BackLink, followInApp } from "../routes/nav.tsx";
import { followChallenge } from "../together/follow.ts";
import { noteRushOver, reloadSocial } from "../together/socialPoll.ts";
import { useWhenPlayable } from "./boardChunk.ts";
import { RUSH_TICK_MS, RUSH_URGENT_MS } from "./config.ts";
import { heldLine, OWN_STAND_IN } from "./held.ts";
import { moveLine } from "./PuzzleResult.tsx";
import { SettingUpPuzzle } from "./PuzzleSetup.tsx";
import { LeaveQuestion } from "./LeaveQuestion.tsx";
import { RushPlay } from "./RushPlay.tsx";
import { SignInFirst } from "./SignInFirst.tsx";
import { puzzlesTestid } from "./testids.ts";
import { useRead } from "./useRead.ts";
import { useRushRun } from "./useRushRun.ts";
import { strikesText } from "./words.ts";

const CONFLICT = 409;
const UNAVAILABLE = 503;

function Page({ children }: { children: ReactElement }): ReactElement {
  return (
    <div className="app-shell tavern puzzles-screen one-screen" data-testid={puzzlesTestid.battle}>
      <BackLink to={paths.puzzles} title={t("Rush battle")} />
      <section className="panel puzzles-panel one-screen__frame">
        <div className="one-screen__body one-screen__stack">{children}</div>
      </section>
    </div>
  );
}

function nameOf(side: BattleSide): string {
  return side.name ?? t("a deleted account");
}

function Queue({ onLeft }: { onLeft: () => void }): ReactElement {
  const [failure, setFailure] = useState<ReadFailure | null>(null);
  const [tries, setTries] = useState(0);
  const [leaving, setLeaving] = useState(false);
  // R9562000: the phone stays lit while the queue is asked; a failed queue has stopped asking.
  useScreenAwake(failure === null);
  useEffect(() => {
    let live = true;
    let matched = false;
    // Asked from a hidden tab too: the server drops a player it has not heard from.
    const ask = (): void => {
      askRushQueue().then(
        (answer) => {
          if (!live || answer.battleId === null) return;
          matched = true;
          navigate(rushBattlePath(answer.battleId), { replace: true });
        },
        (cause: unknown) => {
          if (!live) return;
          const why = readFailureOf(cause);
          // R8359003: with no puzzle to deal the player goes on waiting; a dropped read is asked again.
          if (why.status === UNAVAILABLE || why.status === undefined) return;
          setFailure(why);
          window.clearInterval(timer);
        },
      );
    };
    const timer = window.setInterval(ask, RUSH_BATTLE_POLL_MS);
    ask();
    return () => {
      live = false;
      window.clearInterval(timer);
      // Gone from the screen is gone from the queue; the server's own drop covers one that does not arrive.
      if (!matched) leaveRushQueue().catch(() => undefined);
    };
  }, [tries]);
  if (failure !== null) {
    return (
      <LoadFailed
        what={t("You're not in the queue.")}
        failure={failure}
        onRetry={() => {
          setFailure(null);
          setTries((count) => count + 1);
        }}
        retryTestId={puzzlesTestid.retry}
      />
    );
  }
  return (
    <div data-testid={puzzlesTestid.battleQueue}>
      <p role="status">{t("Finding an opponent near your battle rating…")}</p>
      <button
        type="button"
        className="button-secondary"
        data-testid={puzzlesTestid.battleQueueLeave}
        disabled={leaving}
        onClick={() => {
          setLeaving(true);
          leaveRushQueue().then(onLeft, (cause: unknown) => {
            setLeaving(false);
            // The battle is being made: the next ask names it.
            if (readFailureOf(cause).status !== CONFLICT) onLeft();
          });
        }}
      >
        {t("Leave the queue")}
      </button>
    </div>
  );
}

/** R9337000: a battle's clock starts once two are paired, so nobody joins the queue without a board. */
function FindOpponent({ label, onFind }: { label: string; onFind: () => void }): ReactElement {
  const { whenPlayable, waiting } = useWhenPlayable();
  const [failure, setFailure] = useState<ReadFailure | null>(null);
  return (
    <>
      {failure === null ? null : (
        <p className="notice" role="alert">
          {t(failure.message)}
        </p>
      )}
      {waiting ? <SettingUpPuzzle /> : null}
      <p>
        <button
          type="button"
          className="button-primary"
          data-testid={puzzlesTestid.battleFind}
          disabled={waiting}
          aria-busy={waiting}
          onClick={() => {
            setFailure(null);
            whenPlayable(onFind, setFailure);
          }}
        >
          {label}
        </button>
      </p>
    </>
  );
}

function Lobby({ queued, setQueued }: { queued: boolean; setQueued: (queued: boolean) => void }): ReactElement {
  const own = useRead("own", getOwnPuzzles);
  if (queued) return <Queue onLeft={() => setQueued(false)} />;
  return (
    <div className="puzzles-panel" data-testid={puzzlesTestid.battleLobby}>
      <p>{t("You and an opponent play the same Mixed Rush at the same time. The most solved wins.")}</p>
      <p data-testid={own.kind === "ready" ? puzzlesTestid.battleRating : undefined} {...heldLine(own.kind !== "ready")}>
        {t("Your battle rating: {rating}", { rating: formatNumber((own.kind === "ready" ? own.value : OWN_STAND_IN).battleRating) })}
      </p>
      <FindOpponent label={t("Find an opponent")} onFind={() => setQueued(true)} />
      <p>
        <a href={paths.together} onClick={followInApp(paths.together)}>
          {t("Or challenge a friend from your friends list.")}
        </a>
      </p>
    </div>
  );
}

/** What decided the battle, in the order the server looks (R8359001). */
export function decidedBy(battle: RushBattle): string {
  const { you, opponent } = battle;
  if (you.score !== opponent.score) return t("The most solved wins.");
  if (you.strikes !== opponent.strikes) return t("You solved the same number, so the fewer strikes win.");
  if (battle.result === "draw") return t("The same solves, strikes and time.");
  return t("You solved the same number with the same strikes, so the earlier last solve wins.");
}

function Score({ name, side, testid }: { name: string; side: BattleSide; testid?: string }): ReactElement {
  return (
    <span data-testid={testid}>
      {t("{name}: {score} solved", { name, score: formatNumber(side.score) })} · {strikesText(side.strikes)}
    </span>
  );
}

function Scores({ battle }: { battle: RushBattle }): ReactElement {
  return (
    <p className="puzzles-own">
      <Score name={t("You")} side={battle.you} testid={puzzlesTestid.rushScore} />
      <Score name={nameOf(battle.opponent)} side={battle.opponent} testid={puzzlesTestid.battleRival} />
    </p>
  );
}

function Rematch({ friendId, name }: { friendId: string; name: string }): ReactElement {
  const [state, setState] = useState<"idle" | "sending" | "sent">("idle");
  const [error, setError] = useState<string | null>(null);
  if (state === "sent") return <p role="status">{t("Challenge sent. The battle starts when {name} accepts.", { name })}</p>;
  return (
    <>
      <button
        type="button"
        className="button-primary"
        data-testid={puzzlesTestid.battleRematch}
        disabled={state === "sending"}
        onClick={() => {
          setState("sending");
          setError(null);
          createRushChallenge(friendId).then(
            () => {
              setState("sent");
              // The shell takes the challenger to the battle once the friend accepts.
              followChallenge();
              reloadSocial();
            },
            (cause: unknown) => {
              setState("idle");
              setError(messageOf(cause));
            },
          );
        }}
      >
        {t("Rematch")}
      </button>
      {error === null ? null : (
        <p className="notice" role="alert">
          {t(error)}
        </p>
      )}
    </>
  );
}

function Result({ battle, onFindAnother }: { battle: RushBattle; onFindAnother: () => void }): ReactElement {
  return (
    <div className="puzzles-panel" data-testid={puzzlesTestid.battleResult} data-result={battle.result ?? undefined}>
      <h2>{battle.result === "win" ? t("You won the battle!") : battle.result === "loss" ? t("You lost the battle.") : t("The battle is a draw.")}</h2>
      <Scores battle={battle} />
      <p data-testid={puzzlesTestid.battleReason}>{decidedBy(battle)}</p>
      {battle.rating === null ? null : <p data-testid={puzzlesTestid.battleRating}>{moveLine(t("Your battle rating"), battle.rating)}</p>}
      {battle.kind === "friend" ? (
        battle.friendId === null ? null : (
          <Rematch friendId={battle.friendId} name={nameOf(battle.opponent)} />
        )
      ) : (
        <FindOpponent label={t("Find another opponent")} onFind={onFindAnother} />
      )}
    </div>
  );
}

function Countdown({ battle, startsAtMono, monotonic = defaultMonotonic }: { battle: RushBattle; startsAtMono: number; monotonic?: () => number }): ReactElement {
  // For its repaint alone; the countdown ticks from the monotonic anchor.
  useVisibleNow(RUSH_TICK_MS);
  const mono = monotonic ?? defaultMonotonic;
  return (
    <div data-testid={puzzlesTestid.battleCountdown}>
      <p>{t("You against {name}.", { name: nameOf(battle.opponent) })}</p>
      <p role="timer">{t("Starts in {seconds}", { seconds: formatNumber(secondsLeft(startsAtMono - mono())) })}</p>
    </div>
  );
}

function Playing({
  battle,
  startsAtMono,
  monotonic = defaultMonotonic,
  onAnswered,
  hostFactory,
}: {
  battle: RushBattle;
  /** The battle's start on the monotonic clock, anchored at receipt. */
  startsAtMono: number;
  monotonic?: () => number;
  onAnswered: () => void;
  hostFactory?: () => PracticeHost;
}): ReactElement {
  const play = useRushRun(battle.you.runId, null, onAnswered);
  const { run } = play;
  // R9110000: until the player's own run is over; a run not read yet is one of a battle already on.
  const running = !battle.you.finished && (run === null || run.finishedAt === null);
  const [leaving, setLeaving] = useLeaveGuard(running);
  // R9562000: and the phone stays lit.
  useScreenAwake(running);
  const screen =
    run !== null && run.finishedAt === null && run.puzzle !== null && !battle.you.finished ? (
      <RushPlay
        play={play}
        heading={t("Rush battle against {name}", { name: nameOf(battle.opponent) })}
        rival={<Score name={nameOf(battle.opponent)} side={battle.opponent} testid={puzzlesTestid.battleRival} />}
        onLeave={() => navigate(paths.puzzles)}
        hostFactory={hostFactory}
      />
    ) : (
      <Page>
        {play.failure !== null ? (
          <LoadFailed what={t("The battle didn't load.")} failure={play.failure} onRetry={play.retry} retryTestId={puzzlesTestid.retry} />
        ) : run === null || run.now < run.startedAt ? (
          <Countdown battle={battle} startsAtMono={startsAtMono} monotonic={monotonic} />
        ) : (
          <div data-testid={puzzlesTestid.battleWait}>
            <Scores battle={battle} />
            <p role="status">
              {battle.opponent.finished ? t("Working out who won…") : t("You're done. {name} is still playing.", { name: nameOf(battle.opponent) })}
            </p>
          </div>
        )}
      </Page>
    );
  // One place for the question, so one opened in the countdown stays when the board is dealt.
  return (
    <>
      {screen}
      {/* Above the board, which each puzzle dealt remounts, so one run warns once. */}
      {run !== null && running && play.deadlineMono !== null ? (
        <DeadlineAlarm until={play.deadlineMono} from={RUSH_URGENT_MS} monotonic={play.monotonic} />
      ) : null}
      <LeaveQuestion leaving={leaving} setLeaving={setLeaving} title={t("Leave this battle?")} body={t("It goes on without you. What you solved so far still counts.")} />
    </>
  );
}

function Battle({ id, onFindAnother, hostFactory }: { id: string; onFindAnother: () => void; hostFactory?: () => PracticeHost }): ReactElement {
  const [held, setHeld] = useState<{ battle: RushBattle; startsAtMono: number } | null>(null);
  const [failure, setFailure] = useState<ReadFailure | null>(null);
  const read = useCallback(
    (): Promise<void> =>
      getRushBattle(id).then(
        (battle) => {
          setFailure(null);
          // Anchored to the monotonic clock at receipt, so a wall-clock step moves neither countdown.
          const startsAtMono = anchorDeadline(battle.startsAt, battle.now) ?? defaultMonotonic();
          // A settled battle stays settled, whatever an older read still out answers.
          setHeld((before) => (before?.battle.state === "over" ? before : { battle, startsAtMono }));
        },
        (cause: unknown) => {
          setFailure(readFailureOf(cause));
        },
      ),
    [id],
  );
  const over = held?.battle.state === "over";
  useEffect(() => {
    if (over) return undefined;
    void read();
    return pollWhileVisible(() => void read(), RUSH_BATTLE_POLL_MS);
  }, [over, read]);
  const done = over || held?.battle.you.finished === true;
  useEffect(() => {
    if (done) noteRushOver(id);
  }, [done, id]);
  if (held === null) {
    return (
      <Page>
        {failure === null ? (
          <p role="status" data-testid={puzzlesTestid.loading}>
            {t("Loading the battle…")}
          </p>
        ) : (
          <LoadFailed what={t("The battle didn't load.")} failure={failure} onRetry={() => void read()} retryTestId={puzzlesTestid.retry} />
        )}
      </Page>
    );
  }
  if (over) {
    return (
      <Page>
        <Result battle={held.battle} onFindAnother={onFindAnother} />
      </Page>
    );
  }
  return <Playing battle={held.battle} startsAtMono={held.startsAtMono} onAnswered={() => void read()} hostFactory={hostFactory} />;
}

export function BattleScreen({ who, search, hostFactory }: { who: Puzzler; search: string; hostFactory?: () => PracticeHost }): ReactElement {
  useLocale();
  const id = new URLSearchParams(search).get("id");
  const [queued, setQueued] = useState(false);
  // R8361001: a search lasts until a battle is shown, so Back and Forward never join the queue again.
  if (id !== null && queued) setQueued(false);
  const findAnother = (): void => {
    if (navigate(paths.puzzlesBattle)) setQueued(true);
  };
  if (who === "account" && id !== null) return <Battle key={id} id={id} onFindAnother={findAnother} hostFactory={hostFactory} />;
  return <Page>{who === "guest" ? <SignInFirst why={together("A Rush battle keeps a rating, so it needs an account.", "Sign in")} /> : <Lobby queued={queued} setQueued={setQueued} />}</Page>;
}
