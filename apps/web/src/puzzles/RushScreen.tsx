// `/puzzles/rush[?run=]` (#8361, §17.11): the four Rushes with the player's bests, then the run the address names, so a
// reload goes on with it, and its end. While guest play is on a guest plays one the page keeps (R10637004).

import { useCallback, useEffect, useState, type ReactElement } from "react";

import { RUSH_DURATION_MS, RUSH_STRIKES } from "@jackioh/server-config";

import { LoadFailed } from "../failed/LoadFailed.tsx";
import { MS_PER_SECOND } from "../game/clockConstants.ts";
import { minuteSecondText } from "../game/countWords.ts";
import { DeadlineAlarm } from "../game/DeadlineAlarm.tsx";
import { useScreenAwake } from "../game/screenAwake.ts";
import { formatNumber, t, together, useLocale } from "../i18n/i18n.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { navigate, paths, useLeaveGuard } from "../net/navigate.ts";
import { useGuestPlay } from "../net/guestPlay.ts";
import { getGuestRushPuzzle, getOwnPuzzles, startRush, type OwnPuzzles, type Puzzler, type RushKind, type RushRun } from "../net/puzzles.ts";
import type { PracticeHost } from "../practice/host.ts";
import { Plaque } from "../plaque/Plaque.tsx";
import { BackLink } from "../routes/nav.tsx";
import { useWhenPlayable } from "./boardChunk.ts";
import { RUSH_KINDS, RUSH_URGENT_MS } from "./config.ts";
import { LeaveQuestion } from "./LeaveQuestion.tsx";
import { heldLine, OWN_STAND_IN } from "./held.ts";
import { RushPlay } from "./RushPlay.tsx";
import { SettingUpPuzzle } from "./PuzzleSetup.tsx";
import { SignInFirst } from "./SignInFirst.tsx";
import { puzzlesTestid } from "./testids.ts";
import { newGuestRun, useGuestRush } from "./useGuestRush.ts";
import { useRead } from "./useRead.ts";
import { useRushRun } from "./useRushRun.ts";
import { rushName, strikesText } from "./words.ts";

const NONE_READY = 503;

function runPath(id: string): string {
  return `${paths.puzzlesRush}?run=${encodeURIComponent(id)}`;
}

function toPicker(): void {
  navigate(paths.puzzlesRush);
}

function toPuzzles(): void {
  navigate(paths.puzzles);
}

type Start = {
  start: (rush: RushKind) => void;
  starting: RushKind | null;
  /** The puzzle's engine and board are still on their way. */
  waiting: boolean;
  failure: ReadFailure | null;
};

/** Starts a Rush and goes to it; `started` keeps the answer, so its first puzzle is not asked for twice. */
function startKept(started: (run: RushRun) => void): (rush: RushKind) => Promise<void> {
  return async (rush) => {
    const run = await startRush(rush);
    started(run);
    navigate(runPath(run.id));
  };
}

/** R10637004: a guest's, which has no address. */
function startGuests(started: (run: RushRun) => void): (rush: RushKind) => Promise<void> {
  return async (rush) => {
    started(newGuestRun(rush, await getGuestRushPuzzle(rush, [])));
  };
}

function useStart(begin: (rush: RushKind) => Promise<void>): Start {
  const [starting, setStarting] = useState<RushKind | null>(null);
  const [failure, setFailure] = useState<ReadFailure | null>(null);
  const { whenPlayable, waiting } = useWhenPlayable();
  const start = (rush: RushKind): void => {
    if (starting !== null) return;
    setStarting(rush);
    setFailure(null);
    const failed = (why: ReadFailure): void => {
      setStarting(null);
      setFailure(why);
    };
    // R9337000: the server's clock runs from its answer, so it is asked only once the Rush can be played.
    whenPlayable(() => {
      begin(rush)
        .catch((cause: unknown) => {
          setFailure(readFailureOf(cause));
        })
        .finally(() => {
          setStarting(null);
        });
    }, failed);
  };
  return { start, starting, waiting, failure };
}

function StartFailed({ failure }: { failure: ReadFailure }): ReactElement {
  return (
    <p className="notice" role="alert">
      {failure.status === NONE_READY ? t("No puzzle is ready for that Rush right now. Pick another one, or try again in a moment.") : t(failure.message)}
    </p>
  );
}

function Picker({ onStarted }: { onStarted: (run: RushRun) => void }): ReactElement {
  const own = useRead("own", getOwnPuzzles);
  const numbers = own.kind === "ready" ? own.value : OWN_STAND_IN;
  return (
    <Rushes
      begin={startKept(onStarted)}
      best={(rush) => <span {...heldLine(own.kind !== "ready", "plaque__line")}>{t("Your best: {score}", { score: formatNumber(numbers.rushBest[rush]) })}</span>}
    />
  );
}

/** The four Rushes, and the way to the battles. `best`: what a card says of the player's own, if anything. */
function Rushes({ begin, best }: { begin: (rush: RushKind) => Promise<void>; best?: (rush: RushKind) => ReactElement }): ReactElement {
  const { start, starting, waiting, failure } = useStart(begin);
  return (
    <>
      <p>
        {t("Solve as many puzzles as you can in {time}. A miss is a strike, and strike {strikes} ends the Rush.", {
          time: minuteSecondText(RUSH_DURATION_MS / MS_PER_SECOND),
          strikes: formatNumber(RUSH_STRIKES),
        })}
      </p>
      {failure === null ? null : <StartFailed failure={failure} />}
      {waiting ? <SettingUpPuzzle /> : null}
      <ul className="puzzles-cards" data-testid={puzzlesTestid.rushPicker}>
        {RUSH_KINDS.map((rush) => (
          <li key={rush}>
            <Plaque
              name={rushName(rush)}
              className="puzzles-card"
              data-testid={puzzlesTestid.rushStart(rush)}
              disabled={starting !== null}
              aria-busy={starting === rush}
              onClick={() => {
                start(rush);
              }}
            >
              {rush === "mixed" ? <span className="plaque__line">{t("Starts easy and gets harder.")}</span> : null}
              {best?.(rush)}
            </Plaque>
          </li>
        ))}
      </ul>
      <h2>{t("Rush battles")}</h2>
      <ul className="puzzles-cards">
        <li>
          <Plaque
            name={t("Rush battle")}
            className="puzzles-card"
            data-testid={puzzlesTestid.battleOpen}
            data-route={paths.puzzlesBattle}
            onClick={() => navigate(paths.puzzlesBattle)}
          >
            <span className="plaque__line">{t("Race an opponent through the same puzzles")}</span>
          </Plaque>
        </li>
      </ul>
    </>
  );
}

function End({ run, onStarted }: { run: RushRun; onStarted: (run: RushRun) => void }): ReactElement {
  const own = useRead<OwnPuzzles>(`own ${run.id}`, getOwnPuzzles);
  const best = (own.kind === "ready" ? own.value : OWN_STAND_IN).rushBest[run.rush];
  return (
    <Over run={run} begin={startKept(onStarted)} onPick={toPicker}>
      <p data-testid={own.kind === "ready" ? puzzlesTestid.rushBest : undefined} {...heldLine(own.kind !== "ready")}>
        {run.score > 0 && run.score >= best ? t("That's your best so far.") : t("Your best: {score}", { score: formatNumber(best) })}
      </p>
    </Over>
  );
}

/** A run's end. `children`: what became of its score. */
function Over({ run, begin, onPick, children }: { run: RushRun; begin: (rush: RushKind) => Promise<void>; onPick: () => void; children: ReactElement }): ReactElement {
  const { start, starting, waiting, failure } = useStart(begin);
  return (
    <section className="panel puzzles-panel" data-testid={puzzlesTestid.rushEnd}>
      <h2>{t("Rush over: {rush}", { rush: rushName(run.rush) })}</h2>
      <p className="puzzles-own">
        <strong data-testid={puzzlesTestid.rushScore}>{t("Solved: {score}", { score: formatNumber(run.score) })}</strong>
        <span>{t("Answered: {count}", { count: formatNumber(run.k) })}</span>
        <span data-testid={puzzlesTestid.rushStrikes}>{strikesText(run.strikes)}</span>
      </p>
      {children}
      {failure === null ? null : <StartFailed failure={failure} />}
      {waiting ? <SettingUpPuzzle /> : null}
      <p className="puzzles-own">
        <button
          type="button"
          className="button-primary"
          data-testid={puzzlesTestid.rushAgain}
          disabled={starting !== null}
          aria-busy={starting !== null}
          onClick={() => {
            start(run.rush);
          }}
        >
          {t("Play again")}
        </button>
        <button type="button" className="button-secondary" onClick={onPick}>
          {t("Pick another Rush")}
        </button>
      </p>
    </section>
  );
}

function Run({
  id,
  first,
  onStarted,
  onLeft,
  hostFactory,
}: {
  id: string;
  first: RushRun | null;
  onStarted: (run: RushRun) => void;
  /** This run's showing ended. */
  onLeft: (id: string) => void;
  hostFactory?: () => PracticeHost;
}): ReactElement {
  const play = useRushRun(id, first);
  useEffect(
    () => () => {
      onLeft(id);
    },
    [id, onLeft],
  );
  const { run } = play;
  // R9110000: while the server's clock runs on this run, every way off asks, whatever the screen draws.
  const running = run !== null && run.finishedAt === null;
  const [leaving, setLeaving] = useLeaveGuard(running);
  // R9562000: and the phone stays lit.
  useScreenAwake(running);
  const screen =
    run !== null && run.finishedAt === null && run.puzzle !== null ? (
      <RushPlay play={play} heading={t("Puzzle Rush: {rush}", { rush: rushName(run.rush) })} onLeave={toPicker} hostFactory={hostFactory} />
    ) : (
      <Page>
        {play.failure !== null ? (
          <section className="panel puzzles-panel">
            <LoadFailed what={t("The Rush didn't load.")} failure={play.failure} onRetry={play.retry} retryTestId={puzzlesTestid.retry} />
          </section>
        ) : run !== null && run.finishedAt !== null ? (
          <End run={run} onStarted={onStarted} />
        ) : (
          <section className="panel puzzles-panel">
            <p role="status" data-testid={puzzlesTestid.rushWait}>
              {run === null ? t("Loading your Rush…") : t("Waiting for the next puzzle…")}
            </p>
          </section>
        )}
      </Page>
    );
  // The question sits beside the screen, so opening it never remounts the board.
  return (
    <>
      {screen}
      {/* Above the board, which each puzzle dealt remounts, so one run warns once. */}
      {run !== null && running && play.deadlineMono !== null ? (
        <DeadlineAlarm until={play.deadlineMono} from={RUSH_URGENT_MS} monotonic={play.monotonic} />
      ) : null}
      <LeaveQuestion leaving={leaving} setLeaving={setLeaving} title={t("Leave this Rush?")} body={t("The clock keeps running. What you solved so far still counts.")} />
    </>
  );
}

/** R10637004: a guest's run, which ends with the page. Every way off a live one asks, its score being lost. */
function GuestRun({
  first,
  onStarted,
  onPick,
  hostFactory,
}: {
  first: RushRun;
  onStarted: (run: RushRun) => void;
  onPick: () => void;
  hostFactory?: () => PracticeHost;
}): ReactElement {
  const play = useGuestRush(first);
  const run = play.run ?? first;
  const running = run.finishedAt === null;
  const [leaving, setLeaving] = useLeaveGuard(running);
  useScreenAwake(running);
  return (
    <>
      {running ? (
        <RushPlay play={play} heading={t("Puzzle Rush: {rush}", { rush: rushName(run.rush) })} onLeave={toPuzzles} hostFactory={hostFactory} />
      ) : (
        <Page>
          <Over run={run} begin={startGuests(onStarted)} onPick={onPick}>
            <SignInFirst why={together("Your score isn't kept. An account keeps it.", "Sign in")} testId={puzzlesTestid.rushUnkept} />
          </Over>
        </Page>
      )}
      {running && play.deadlineMono !== null ? (
        <DeadlineAlarm until={play.deadlineMono} from={RUSH_URGENT_MS} monotonic={play.monotonic} />
      ) : null}
      <LeaveQuestion leaving={leaving} setLeaving={setLeaving} title={t("Leave this Rush?")} body={t("Your score isn't kept, so this Rush ends here.")} />
    </>
  );
}

function GuestRush({ hostFactory }: { hostFactory?: () => PracticeHost }): ReactElement {
  const guests = useGuestPlay(true);
  /** `n`: each start is a run of its own. */
  const [held, setHeld] = useState<{ n: number; run: RushRun } | null>(null);
  const started = (run: RushRun): void => {
    setHeld((before) => ({ n: (before?.n ?? 0) + 1, run }));
  };
  if (held !== null) {
    return (
      <GuestRun
        key={held.n}
        first={held.run}
        onStarted={started}
        onPick={() => {
          setHeld(null);
        }}
        hostFactory={hostFactory}
      />
    );
  }
  return (
    <Page>
      <section className="panel puzzles-panel">
        {guests ? <Rushes begin={startGuests(started)} /> : <SignInFirst why={together("Puzzle Rush keeps your score, so it needs an account.", "Sign in")} />}
      </section>
    </Page>
  );
}

function Page({ children }: { children: ReactElement }): ReactElement {
  return (
    <div className="app-shell tavern puzzles-screen one-screen">
      <BackLink to={paths.puzzles} title={t("Puzzle Rush")} />
      <div className="one-screen__body one-screen__stack">{children}</div>
    </div>
  );
}

export function RushScreen({ who, search, hostFactory }: { who: Puzzler; search: string; hostFactory?: () => PracticeHost }): ReactElement {
  useLocale();
  const [first, setFirst] = useState<RushRun | null>(null);
  // R9032000: the start's answer serves its run's first showing only; a later visit reads the run.
  const spend = useCallback((left: string): void => {
    setFirst((kept) => (kept?.id === left ? null : kept));
  }, []);
  const id = new URLSearchParams(search).get("run");
  if (who === "account" && id !== null) return <Run key={id} id={id} first={first} onStarted={setFirst} onLeft={spend} hostFactory={hostFactory} />;
  if (who === "guest") return <GuestRush hostFactory={hostFactory} />;
  return (
    <Page>
      <section className="panel puzzles-panel">
        <Picker onStarted={setFirst} />
      </section>
    </Page>
  );
}
