// `/jlards` (#10378): Ranked, a game against the AI and a private lobby, and the ways to the rules and the leaderboard.
// While guest play is on a visitor gets Unranked in Ranked's place, and the lobby, after the one screen (R10637000).
// Rule 7: the server queues, seats and rates; a refusal is shown in its words. The wait itself is the shell's, as at
// Battlegrounds' door (`battlegrounds/Door.tsx`): its banner counts and cancels it, and `useQueueFollow` takes the player
// to the game from any screen, this one too.

import { useEffect, useRef, useState, type ReactElement, type ReactNode } from "react";

import { JLARDS_GOAL } from "@jackioh/engine/config";

import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { LobbyPanel } from "../lobby/LobbyPanel.tsx";
import { WaitingLine } from "../modes/WaitingLine.tsx";
import { enqueue, getOwnRank, ladderPath } from "../net/api.ts";
import { attempt, messageOf } from "../net/errors.ts";
import { announceAccountChange, isUnauthorized } from "../net/gate.ts";
import { agreedToCurrentTerms, isDeviceKey, readGuest } from "../net/guest.ts";
import { useGuestPlay } from "../net/guestPlay.ts";
import { queueEnded, rememberQueued, useWaiting } from "../net/liveGame.ts";
import { navigate, paths } from "../net/navigate.ts";
import { LadderLine } from "../rank/LadderLine.tsx";
import { ArrowIcon } from "../routes/ArrowIcon.tsx";
import { BackLink, followInApp } from "../routes/nav.tsx";
import { useOnce } from "../routes/useOnce.ts";
import { usePolled } from "../together/session.ts";
import { FIRST_COMPLEXITY } from "./complexity.ts";
import { jlardsTestid } from "./testids.ts";
import "../auth/tavern.css";
import "../routes/lobby.css";
import "../routes/play-hub.css";
import "../battlegrounds/door.css";
import "./door.css";

/** R10807001: the setup with the first level picked. */
const FIRST_LEVEL = `${paths.jlardsPractice}?complexity=${String(FIRST_COMPLEXITY)}`;
const LEADERBOARD = ladderPath(paths.leaderboard, "jlards");

function Panel({ title, testid, children }: { title: string; testid: string; children: ReactNode }): ReactElement {
  return (
    <section className="lobby-card play-panel bg-door__panel" aria-labelledby={`${testid}-heading`} data-testid={testid}>
      <h2 id={`${testid}-heading`} className="play-panel__heading">
        {title}
      </h2>
      {children}
    </section>
  );
}

/** The mode's other pages. The leaderboard needs an account, so a visitor is not sent there. */
function Pages({ signedIn }: { signedIn: boolean }): ReactElement {
  const pages = [
    { to: paths.jlardsHowTo, name: t("How to play"), testid: jlardsTestid.howTo },
    ...(signedIn ? [{ to: LEADERBOARD, name: t("Leaderboard"), testid: jlardsTestid.toLeaderboard }] : []),
  ];
  return (
    <ul className="bg-door__pages">
      {pages.map(({ to, name, testid }) => (
        <li key={to}>
          <a className="bg-door__how" href={to} data-testid={testid} onClick={followInApp(to)}>
            {name}
            <ArrowIcon direction="forward" />
          </a>
        </li>
      ))}
    </ul>
  );
}

function OwnRank({ token }: { token: string }): ReactElement {
  const [read, reload] = usePolled(() => getOwnRank(token, "jlards"), null);
  if (read.kind === "failed") return <LoadFailed compact what={t("Your rank didn't load.")} failure={read} onRetry={reload} />;
  if (read.kind === "loading") return <p className="lobby-note">{t("Loading…")}</p>;
  return (
    <div className="jl-door__rank">
      <LadderLine rank={read.value} testids={{ rank: jlardsTestid.rank, seasonRecord: jlardsTestid.record }} />
    </div>
  );
}

/** One queue's panel: the wait, and what the last press came to. `onAsk`: a visitor with no account yet, whose press
 * asks for one. `atOnce`: searches as the screen opens, unless a search is under way. */
function Queue({ token, ranked, onAsk, atOnce = false }: { token: string | null; ranked: boolean; onAsk?: (() => void) | undefined; atOnce?: boolean }): ReactElement {
  const waiting = useWaiting();
  const [busy, setBusy] = useState(false);
  const [refused, setRefused] = useState<string | null>(null);
  /** The wait this screen saw ran out. One left or answered by a game is the shell's to say. */
  const [expired, setExpired] = useState(false);
  const saw = useRef(waiting);
  useEffect(() => {
    if (saw.current === "jlards" && waiting === null) setExpired(queueEnded());
    saw.current = waiting;
  }, [waiting]);
  const queued = waiting === "jlards";
  const status = queued
    ? t("We'll take you to your game from any screen.")
    : expired
      ? t("Your queue expired. Find a match to queue again.")
      : null;

  function find(): void {
    if (token === null) return;
    setBusy(true);
    setRefused(null);
    setExpired(false);
    attempt(() => enqueue(token, { mode: "jlards", ...(ranked ? {} : { ranked: false }) }))
      .then(
        () => {
          // Paired at once or not, the shell's follow reads the account and goes to the game it names.
          rememberQueued("jlards");
        },
        (cause: unknown) => {
          // A guest whose account is gone is asked again (R10420000), by the gate that let them in.
          if (isDeviceKey(token) && isUnauthorized(cause)) announceAccountChange();
          else setRefused(messageOf(cause));
        },
      )
      .finally(() => {
        setBusy(false);
      });
  }
  useOnce(atOnce && waiting === null, find);

  return (
    <Panel title={ranked ? t("Ranked") : t("Unranked")} testid={ranked ? jlardsTestid.ranked : jlardsTestid.unranked}>
      <p>
        {t("You both start with the same small deck and buy the rest from a shared shop as you play. First to {goal} Valor wins, or bring the enemy hero down.", {
          goal: formatNumber(JLARDS_GOAL),
        })}
      </p>
      {ranked && token !== null ? <OwnRank token={token} /> : <p className="lobby-note">{t("No rank is at stake, win or lose.")}</p>}
      <button
        type="button"
        className="button-primary"
        data-testid={jlardsTestid.queue}
        disabled={busy || waiting !== null}
        aria-busy={busy || undefined}
        onClick={onAsk ?? find}
      >
        {queued ? t("You're in the queue") : t("Find a match")}
      </button>
      {queued ? <WaitingLine mode="jlards" /> : null}
      <p className="lobby-note" role="status" data-testid={jlardsTestid.queueStatus}>
        {status}
      </p>
      {refused === null ? null : (
        <p role="alert" data-testid={jlardsTestid.queueError}>
          {t(refused)}
        </p>
      )}
    </Panel>
  );
}

function AgainstTheAi(): ReactElement {
  return (
    <Panel title={t("Against the AI")} testid="jlards-ai">
      <p>{t("Pick easy, medium or hard. It doesn't change your rank.")}</p>
      <a className="button-secondary" href={paths.jlardsPractice} data-testid={jlardsTestid.toPractice} onClick={followInApp(paths.jlardsPractice)}>
        {t("Play the AI")}
      </a>
      <a href={FIRST_LEVEL} data-testid={jlardsTestid.toFirstLevel} onClick={followInApp(FIRST_LEVEL)}>
        {t("New here? Start at level {level}.", { level: formatNumber(FIRST_COMPLEXITY) })}
      </a>
    </Panel>
  );
}

function Screen({ signedIn, children, after }: { signedIn: boolean; children: ReactNode; after?: ReactNode }): ReactElement {
  useLocale();
  return (
    <div className="app-shell tavern lobby play-screen play-hub one-screen" data-testid={jlardsTestid.door}>
      <BackLink to={paths.play} title={t("Jlore Jlards")} />
      <div className="play-body one-screen__body">
        <div className="bg-door__lead">
          <Pages signedIn={signedIn} />
        </div>
        <div className="bg-door__ways">{children}</div>
        {after}
      </div>
    </div>
  );
}

export default function Door({ token }: { token: string }): ReactElement {
  return (
    <Screen signedIn>
      <Queue token={token} ranked />
      <div className="jl-door__side">
        <AgainstTheAi />
        <LobbyPanel format="duel" mode="jlards" boxed />
      </div>
    </Screen>
  );
}

/** What a visitor pressed, done once they are in; `look` is a device whose guest is there already. */
type DoorStart = "look" | "unranked" | "create";

/** `token` null is a visitor with no account yet, whose press asks for one (`onAsk`); nothing is read. */
function GuestDoor({ token, start, onAsk }: { token: string | null; start?: DoorStart; onAsk?: (start: DoorStart) => void }): ReactElement {
  const asks = (wanted: DoorStart): (() => void) | undefined =>
    onAsk === undefined
      ? undefined
      : () => {
          onAsk(wanted);
        };
  return (
    <Screen
      signedIn={false}
      after={
        <p className="bg-door__account">
          {t("Ranked games and the leaderboard need an account.")}{" "}
          <a href={paths.login} data-testid={jlardsTestid.signIn} onClick={followInApp(paths.login)}>
            {t("Sign in")}
          </a>
        </p>
      }
    >
      <Queue token={token} ranked={false} onAsk={asks("unranked")} atOnce={start === "unranked"} />
      <div className="jl-door__side">
        <AgainstTheAi />
        <LobbyPanel format="duel" mode="jlards" boxed onAsk={asks("create")} atOnce={start === "create"} />
      </div>
    </Screen>
  );
}

/** The gate a guest plays behind (`auth/GuestGate.tsx`), handed in by the app, as `/play` takes it. */
export type AsGuestAtDoor = (gate: {
  key: DoorStart;
  ask: boolean;
  onSignIn: () => void;
  children: (account: { token: string }) => ReactElement;
}) => ReactElement;

/** R10637000: a visitor's door. While guest play is off, or not known to be on, nothing is read, and the engine's module may
 * not be there. */
export function SignedOutDoor({ asGuest }: { asGuest: AsGuestAtDoor }): ReactElement {
  useLocale();
  const guests = useGuestPlay(true);
  const [start, setStart] = useState<DoorStart | null>(() => {
    const guest = readGuest();
    return guest !== null && agreedToCurrentTerms(guest) ? "look" : null;
  });
  if (start !== null) {
    return asGuest({
      key: start,
      ask: start !== "look",
      // A look finds the device's guest gone, or guest play off: the door stands as any visitor sees it.
      onSignIn: () => {
        if (start === "look") setStart(null);
        else navigate(paths.login);
      },
      children: ({ token }) => <GuestDoor token={token} start={start} />,
    });
  }
  if (guests) return <GuestDoor token={null} onAsk={setStart} />;
  return (
    <Screen signedIn={false}>
      <section className="play-online play-online--signed-out" aria-labelledby="jl-door-account">
        <h2 id="jl-door-account" className="play-online__heading">
          {t("You need an account")}
        </h2>
        <p>{t("Sign in to play a ranked game or to play a friend.")}</p>
        <a className="button-primary play-cta" href={paths.login} data-testid={jlardsTestid.signIn} onClick={followInApp(paths.login)}>
          {t("Sign in")}
        </a>
      </section>
      <div className="jl-door__side">
        <AgainstTheAi />
      </div>
    </Screen>
  );
}
