// `/battlegrounds` (#9262): Ranked, Unranked and a custom lobby, and the way to the rules. While guest play is on a
// visitor plays the last two with no account, after the one screen `/play` asks too (R10421004). Rule 7: the server
// queues, seats and rates; a refusal is shown in its words. The wait itself is the shell's: its banner counts and
// cancels it (`shell/QueueBanner.tsx`) and `useQueueFollow` takes the player to the game from any screen, this one too.

import { useEffect, useEffectEvent, useRef, useState, type ComponentType, type ReactElement, type ReactNode } from "react";

import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { JoinByCode, type PanelError } from "../lobby/shared.tsx";
import { WaitingLine } from "../modes/WaitingLine.tsx";
import { ApiRequestError, type MeResponse } from "../net/api.ts";
import { createBattlegroundsLobby, getBattlegroundsRating, getMyBattlegroundsLobby, joinBattlegroundsQueue } from "../net/battlegrounds.ts";
import { attempt, messageOf } from "../net/errors.ts";
import { playerRequest } from "../net/gate.ts";
import { agreedToCurrentTerms, readGuest } from "../net/guest.ts";
import { useGuestPlay } from "../net/guestPlay.ts";
import { queueEnded, rememberQueued, useWaiting } from "../net/liveGame.ts";
import { navigate, paths, puzzlesPath, statsPath } from "../net/navigate.ts";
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

/** Joins a queue and lets this tab remember it. A ticket the player holds already, of either, is taken up again. */
export async function enterQueue(ranked: boolean): Promise<void> {
  try {
    await joinBattlegroundsQueue(ranked);
  } catch (cause) {
    if (!(cause instanceof ApiRequestError) || cause.code !== "already_queued") throw cause;
    const me = await playerRequest<MeResponse>("/api/auth/me");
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

/** The mode's other pages. The leaderboard needs an account and the puzzles rate one, so a visitor is not sent there. */
function Pages({ signedIn }: { signedIn: boolean }): ReactElement {
  const pages = [
    { to: paths.battlegroundsHowTo, name: t("How to play"), testid: bgTestid.howTo },
    ...(signedIn
      ? [
          { to: puzzlesPath("battlegrounds"), name: t("Puzzles"), testid: bgTestid.toPuzzles },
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

/** The one wait both queues share, since an account has one ticket (R10421000), and what the last press came to. */
type Queueing = { queued: boolean; locked: boolean; busy: boolean; expired: boolean; refused: Refused | null; find: (ranked: boolean) => void };

function useQueueing(): Queueing {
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

  function find(ranked: boolean): void {
    setBusy(true);
    setRefused(null);
    setExpired(false);
    attempt(() => enterQueue(ranked))
      .catch((cause: unknown) => {
        setRefused(refusedBy(cause));
      })
      .finally(() => {
        setBusy(false);
      });
  }

  return { queued: waiting === "battlegrounds", locked: busy || waiting !== null, busy, expired, refused, find };
}

function FindButton({ queueing, testid, onFind }: { queueing: Queueing; testid: string; onFind: () => void }): ReactElement {
  return (
    <button type="button" className="button-primary" data-testid={testid} disabled={queueing.locked} aria-busy={queueing.busy || undefined} onClick={onFind}>
      {queueing.queued ? t("You're in the queue") : t("Find a match")}
    </button>
  );
}

function QueueState({ queueing: { queued, expired, refused } }: { queueing: Queueing }): ReactElement {
  const status = queued
    ? t("We'll take you to your game from any screen.")
    : expired
      ? t("Your queue expired. Find a match to queue again.")
      : null;
  return (
    <>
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
    </>
  );
}

/** `children`: the wait's state, where no other queue's panel shares it. */
function Ranked({ queueing, children }: { queueing: Queueing; children?: ReactNode }): ReactElement {
  return (
    <Panel title={t("Ranked")} testid={bgTestid.ranked}>
      <p>{t("{count} players. A better place earns more rating.", { count: formatNumber(bgConstants().seatsMax) })}</p>
      <OwnRating />
      <FindButton
        queueing={queueing}
        testid={bgTestid.queue}
        onFind={() => {
          queueing.find(true);
        }}
      />
      {children}
    </Panel>
  );
}

function Unranked({ queueing, onFind, children }: { queueing: Queueing; onFind: () => void; children?: ReactNode }): ReactElement {
  return (
    <Panel title={t("Unranked")} testid={bgTestid.unranked}>
      <p>{t("{count} players, and no rating at stake.", { count: formatNumber(bgConstants().seatsMax) })}</p>
      <FindButton queueing={queueing} testid={bgTestid.queueUnranked} onFind={onFind} />
      {children}
    </Panel>
  );
}

/** `onAsk`: a visitor with no account yet, whose press asks for one. `atOnce`: makes a lobby as the screen opens. */
function Custom({ onAsk, atOnce = false }: { onAsk?: (() => void) | undefined; atOnce?: boolean }): ReactElement {
  const { seatsMin, seatsMax } = bgConstants();
  const [mine, setMine] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<PanelError | null>(null);
  const nobody = onAsk !== undefined;
  useEffect(() => {
    if (nobody) return undefined;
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
  }, [nobody]);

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
  useOnce(atOnce, create);

  return (
    <Panel title={t("Custom lobby")} testid={bgTestid.custom}>
      <p>
        {t("{min} to {max} players: friends, and bots in the seats left. It doesn't change your rating.", {
          min: formatNumber(seatsMin),
          max: formatNumber(seatsMax),
        })}
      </p>
      {mine === null ? (
        <button type="button" className="button-secondary" data-testid={bgTestid.createLobby} disabled={busy} onClick={onAsk ?? create}>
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

/** What a visitor pressed, done once they are in; `look` is a device whose guest is there already. */
export type DoorStart = "look" | "unranked" | "create";

/** `work` once, as the screen opens. */
function useOnce(wanted: boolean, work: () => void): void {
  const done = useRef(false);
  const run = useEffectEvent(work);
  useEffect(() => {
    if (!wanted || done.current) return;
    done.current = true;
    run();
  }, [wanted]);
}

/** `onAsk`: the visitor has no account yet, and nothing is read. */
function Ways({ guest, start, onAsk }: { guest: boolean; start?: DoorStart | undefined; onAsk?: ((start: DoorStart) => void) | undefined }): ReactElement {
  const queueing = useQueueing();
  const unranked = useGuestPlay(false);
  const state = <QueueState queueing={queueing} />;
  // A search under way goes on.
  useOnce(start === "unranked" && !queueing.locked, () => {
    queueing.find(false);
  });
  const custom = (
    <Custom
      atOnce={start === "create"}
      onAsk={
        onAsk &&
        (() => {
          onAsk("create");
        })
      }
    />
  );
  const findUnranked = (): void => {
    if (onAsk === undefined) queueing.find(false);
    else onAsk("unranked");
  };
  if (guest) {
    return (
      <div className="bg-door__ways">
        <Unranked queueing={queueing} onFind={findUnranked}>
          {state}
        </Unranked>
        {custom}
      </div>
    );
  }
  if (!unranked) {
    return (
      <div className="bg-door__ways">
        <Ranked queueing={queueing}>{state}</Ranked>
        {custom}
      </div>
    );
  }
  return (
    <>
      <div className="bg-door__ways bg-door__ways--three">
        <Ranked queueing={queueing} />
        <Unranked queueing={queueing} onFind={findUnranked} />
        {custom}
      </div>
      <div className="bg-door__wait">{state}</div>
    </>
  );
}

function Screen({ signedIn, children }: { signedIn: boolean; children: ReactNode }): ReactElement {
  useLocale();
  return (
    <div className="app-shell tavern lobby play-screen play-hub one-screen" data-testid={bgTestid.door}>
      <BackLink to={paths.play} title={t("Battlegrounds")} />
      <div className="play-body one-screen__body">
        <div className="bg-door__lead">
          <Pages signedIn={signedIn} />
        </div>
        {children}
      </div>
    </div>
  );
}

export default function Door(): ReactElement {
  return (
    <Screen signedIn>
      <Ways guest={false} />
    </Screen>
  );
}

function GuestDoor(ways: { start?: DoorStart; onAsk?: (start: DoorStart) => void }): ReactElement {
  return (
    <Screen signedIn={false}>
      <Ways guest {...ways} />
      <p className="bg-door__account">
        {t("Ranked games and the leaderboard need an account.")}{" "}
        <a href={paths.login} data-testid={bgTestid.signIn} onClick={followInApp(paths.login)}>
          {t("Sign in")}
        </a>
      </p>
    </Screen>
  );
}

/** The gate a guest plays behind (`auth/GuestGate.tsx`), handed in by the app, as `/play` takes it. */
export type AsGuestAtDoor = (gate: { key: DoorStart; ask: boolean; onSignIn: () => void; children: () => ReactElement }) => ReactElement;

/** R10421004: a visitor's door. While guest play is off, or not known to be on, nothing is read and nothing needs the engine. */
export function SignedOutDoor({ asGuest, EngineGate }: { asGuest: AsGuestAtDoor; EngineGate: ComponentType<{ children: ReactNode }> }): ReactElement {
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
      children: () => <GuestDoor start={start} />,
    });
  }
  if (guests) {
    return (
      <EngineGate>
        <GuestDoor onAsk={setStart} />
      </EngineGate>
    );
  }
  return (
    <Screen signedIn={false}>
      <section className="play-online play-online--signed-out" aria-labelledby="bg-door-account">
        <h2 id="bg-door-account" className="play-online__heading">
          {t("You need an account")}
        </h2>
        <p>{t("Battlegrounds is played online. Sign in to queue for a ranked game or to open a lobby.")}</p>
        <a className="button-primary play-cta" href={paths.login} data-testid={bgTestid.signIn} onClick={followInApp(paths.login)}>
          {t("Sign in")}
        </a>
      </section>
    </Screen>
  );
}
