// `/battlegrounds` (#9262): Ranked and a custom lobby, and the way to the rules. Rule 7: the server queues, seats and
// rates; a refusal is shown in its words. The wait itself is the shell's: its banner counts and cancels it
// (`shell/QueueBanner.tsx`) and `useQueueFollow` takes the player to the game from any screen, this one too.

import { useEffect, useRef, useState, type ReactElement, type ReactNode } from "react";

import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { JoinByCode, type PanelError } from "../lobby/shared.tsx";
import { WaitingLine } from "../modes/WaitingLine.tsx";
import { ApiRequestError, getMe } from "../net/api.ts";
import { createBattlegroundsLobby, getBattlegroundsRating, getMyBattlegroundsLobby, joinBattlegroundsQueue } from "../net/battlegrounds.ts";
import { attempt, messageOf } from "../net/errors.ts";
import { withSession } from "../net/gate.ts";
import { queueEnded, rememberQueued, useWaiting } from "../net/liveGame.ts";
import { navigate, paths, statsPath } from "../net/navigate.ts";
import { ArrowIcon } from "../routes/ArrowIcon.tsx";
import { BackLink, followInApp } from "../routes/nav.tsx";
import { usePolled } from "../together/session.ts";
import { bgConstants } from "./content.ts";
import { bgTestid } from "./testids.ts";
import "../auth/tavern.css";
import "../routes/lobby.css";
import "../routes/play-hub.css";
import "./door.css";

type Refused = { message: string; gameId: string | null };

/** The live game an `already_in_match` refusal names (R9256005). */
function refusedBy(cause: unknown): Refused {
  const details = cause instanceof ApiRequestError ? cause.details : undefined;
  const id = typeof details === "object" && details !== null ? (details as Record<string, unknown>).battlegroundsGameId : undefined;
  return { message: messageOf(cause), gameId: typeof id === "string" ? id : null };
}

/** Joins the queue and lets this tab remember it. A ticket the account holds already is taken up again. */
export async function enterRanked(): Promise<void> {
  try {
    await joinBattlegroundsQueue();
  } catch (cause) {
    if (!(cause instanceof ApiRequestError) || cause.code !== "already_queued") throw cause;
    const me = await withSession(getMe);
    if (me.battlegroundsQueued !== true) throw cause;
  }
  rememberQueued("battlegrounds");
}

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

/** The mode's other pages. The puzzles and the leaderboard need an account, so a visitor is not sent there. */
function Pages({ signedIn }: { signedIn: boolean }): ReactElement {
  const pages = [
    { to: paths.battlegroundsHowTo, name: t("How to play"), testid: bgTestid.howTo },
    ...(signedIn
      ? [
          { to: paths.battlegroundsPuzzles, name: t("Puzzles"), testid: bgTestid.toPuzzles },
          { to: paths.battlegroundsLeaderboard, name: t("Leaderboard"), testid: bgTestid.toLeaderboard },
        ]
      : []),
    { to: statsPath("battlegrounds"), name: t("Statistics"), testid: bgTestid.toStats },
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

/** The rating as a number, never a rank's name (R9257001). */
function OwnRating(): ReactElement {
  const [read, reload] = usePolled(getBattlegroundsRating, null);
  if (read.kind === "failed") return <LoadFailed compact what={t("Your rating didn't load.")} failure={read} onRetry={reload} />;
  const you = read.kind === "ready" ? read.value : null;
  return (
    <div className="bg-door__rating" data-testid={bgTestid.rating}>
      <p className="bg-door__figure">
        <span>{t("Your rating")}</span> <strong>{you === null ? "–" : formatNumber(you.rating)}</strong>
      </p>
      <p className="lobby-note">
        {you === null
          ? t("Loading…")
          : you.needed > 0
            ? t("Games this season: {games}. {needed} more to be on the leaderboard.", { games: formatNumber(you.games), needed: formatNumber(you.needed) })
            : t("Games this season: {games}", { games: formatNumber(you.games) })}
      </p>
    </div>
  );
}

function Ranked(): ReactElement {
  const waiting = useWaiting();
  const [busy, setBusy] = useState(false);
  const [refused, setRefused] = useState<Refused | null>(null);
  /** The wait this screen saw ran out. One left or answered by a game is the shell's to say. */
  const [expired, setExpired] = useState(false);
  const saw = useRef(waiting);
  useEffect(() => {
    if (saw.current === "battlegrounds" && waiting === null) setExpired(queueEnded());
    saw.current = waiting;
  }, [waiting]);
  const queued = waiting === "battlegrounds";
  const status = queued
    ? t("We'll take you to your game from any screen.")
    : expired
      ? t("Your queue expired. Find a match to queue again.")
      : null;

  function find(): void {
    setBusy(true);
    setRefused(null);
    setExpired(false);
    attempt(enterRanked)
      .catch((cause: unknown) => {
        setRefused(refusedBy(cause));
      })
      .finally(() => {
        setBusy(false);
      });
  }

  return (
    <Panel title={t("Ranked")} testid={bgTestid.ranked}>
      <p>{t("{count} players. A better place earns more rating.", { count: formatNumber(bgConstants().seatsMax) })}</p>
      <OwnRating />
      <button type="button" className="button-primary" data-testid={bgTestid.queue} disabled={busy || waiting !== null} aria-busy={busy || undefined} onClick={find}>
        {queued ? t("You're in the queue") : t("Find a match")}
      </button>
      {queued ? <WaitingLine mode="battlegrounds" /> : null}
      <p className="lobby-note" role="status" data-testid={bgTestid.queueStatus}>
        {status}
      </p>
      {refused !== null && (
        <div role="alert" data-testid={bgTestid.doorError}>
          <p>{t(refused.message)}</p>
          {refused.gameId !== null && (
            <a href={paths.battlegroundsGame(refused.gameId)} data-testid={bgTestid.rejoin} onClick={followInApp(paths.battlegroundsGame(refused.gameId))}>
              {t("Go to your game")}
              <ArrowIcon direction="forward" />
            </a>
          )}
        </div>
      )}
    </Panel>
  );
}

function Custom(): ReactElement {
  const { seatsMin, seatsMax } = bgConstants();
  const [mine, setMine] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<PanelError | null>(null);
  useEffect(() => {
    let canceled = false;
    attempt(getMyBattlegroundsLobby).then(
      (code) => {
        if (!canceled) setMine(code);
      },
      () => undefined,
    );
    return () => {
      canceled = true;
    };
  }, []);

  function create(): void {
    setBusy(true);
    setError(null);
    attempt(() => createBattlegroundsLobby()).then(
      ({ code }) => {
        navigate(paths.battlegroundsLobby(code));
      },
      (cause: unknown) => {
        setBusy(false);
        setError({ key: messageOf(cause) });
      },
    );
  }

  return (
    <Panel title={t("Custom lobby")} testid={bgTestid.custom}>
      <p>
        {t("{min} to {max} players: friends, and bots in the seats left. It doesn't change your rating.", {
          min: formatNumber(seatsMin),
          max: formatNumber(seatsMax),
        })}
      </p>
      {mine === null ? (
        <button type="button" className="button-secondary" data-testid={bgTestid.createLobby} disabled={busy} onClick={create}>
          {t("Create a lobby")}
        </button>
      ) : (
        <a
          className="button-secondary"
          href={paths.battlegroundsLobby(mine)}
          data-testid={bgTestid.myLobby}
          onClick={followInApp(paths.battlegroundsLobby(mine))}
        >
          {t("Back to your lobby {code}", { code: mine })}
        </a>
      )}
      <JoinByCode to={paths.battlegroundsLobby} onError={setError} />
      {error !== null && (
        <p className="lobby__error" role="alert" data-testid={bgTestid.doorError}>
          {t(error.key, error.params)}
        </p>
      )}
    </Panel>
  );
}

/** `signedIn` false is a visitor: nothing is read, and the engine's module may not be there. */
export default function Door({ signedIn }: { signedIn: boolean }): ReactElement {
  useLocale();
  return (
    <div className="app-shell tavern lobby play-screen play-hub one-screen" data-testid={bgTestid.door}>
      <BackLink to={paths.play} title={t("Battlegrounds")} />
      <div className="play-body one-screen__body">
        <div className="bg-door__lead">
          <Pages signedIn={signedIn} />
        </div>
        {signedIn ? (
          <div className="bg-door__ways">
            <Ranked />
            <Custom />
          </div>
        ) : (
          <section className="play-online play-online--signed-out" aria-labelledby="bg-door-account">
            <h2 id="bg-door-account" className="play-online__heading">
              {t("You need an account")}
            </h2>
            <p>{t("Battlegrounds is played online. Sign in to queue for a ranked game or to open a lobby.")}</p>
            <a className="button-primary play-cta" href={paths.login} data-testid={bgTestid.signIn} onClick={followInApp(paths.login)}>
              {t("Sign in")}
            </a>
          </section>
        )}
      </div>
    </div>
  );
}
