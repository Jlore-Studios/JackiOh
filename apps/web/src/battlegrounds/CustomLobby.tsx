// `/battlegrounds/lobby/:code` (#9262, R9258000): a custom lobby's seats of people and bots, its shop time, invites,
// Ready and Start. Rule 7: it draws the server's view and sends intent; who may do what is the server's, and a refusal
// is shown in its words. What every private lobby does (reading again, the code, invites) is `lobby/shared.tsx`'s.

import { useEffect, useId, useRef, useState, type ReactElement } from "react";

import { LoadFailed } from "../failed/LoadFailed.tsx";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { Icon } from "../icons/Icon.tsx";
import { dropInvite } from "../inbox/invites.ts";
import { InviteList, LobbyCode, useLobbyRead, type LobbySource } from "../lobby/shared.tsx";
import {
  getBattlegroundsLobby,
  inviteToBattlegroundsLobby,
  joinBattlegroundsLobby,
  leaveBattlegroundsLobby,
  moveInBattlegroundsLobby,
  readyBattlegroundsLobby,
  removeFromBattlegroundsLobby,
  setBattlegroundsBot,
  setBattlegroundsLobby,
  startBattlegroundsLobby,
  type BgLobbySeatView,
  type BgLobbyView,
  type BgPace,
} from "../net/battlegrounds.ts";
import { attempt, messageOf } from "../net/errors.ts";
import { isDeviceKey } from "../net/guest.ts";
import { navigate, paths } from "../net/navigate.ts";
import { PAGE_TITLE_ID } from "../routes/PageTitle.tsx";
import { BackLink, followInApp } from "../routes/nav.tsx";
import { Loading } from "../shell/Loading.tsx";
import { useToastClearance } from "../toast/Toast.tsx";
import { onBattlegroundsLobbyPush } from "../together/socialPoll.ts";
import { bgConstants } from "./content.ts";
import { bgTestid } from "./testids.ts";
import "../auth/tavern.css";
import "../routes/lobby.css";
import "./door.css";

const SOURCE: LobbySource<BgLobbyView> = {
  read: getBattlegroundsLobby,
  onPush: onBattlegroundsLobbyPush,
  expiresAt: (view) => view.expiresAt,
};

const PACES: readonly BgPace[] = ["slow", "normal", "fast"];

function paceWords(pace: BgPace): string {
  switch (pace) {
    case "slow":
      return t("Slow");
    case "normal":
      return t("Normal");
    case "fast":
      return t("Fast");
  }
}

function strengthWords(strength: number): string {
  return t("Strength {strength}", { strength: formatNumber(strength) });
}

const upTo = (most: number, from = 1): number[] => Array.from({ length: most - from + 1 }, (_, index) => from + index);

/** One request at a time. */
type Run = (work: () => Promise<unknown>) => void;

type SeatProps = {
  view: BgLobbyView;
  seat: BgLobbySeatView;
  at: number;
  busy: boolean;
  run: Run;
  onInvite: () => void;
};

/** The host moves a person by naming their new seat; everyone else reads which one it is. */
function SeatNumber({ view, seat, at, busy, run }: Omit<SeatProps, "onInvite">): ReactElement {
  const words = (seat: number): string => t("Seat {seat}", { seat: formatNumber(seat + 1) });
  const { profileId, username } = seat;
  if (view.you !== view.host || view.you === null || profileId === undefined) return <span className="lobby-note">{words(at)}</span>;
  return (
    <select
      className="lobby-select"
      data-testid={bgTestid.lobbyMove(at)}
      aria-label={t("{name}'s seat", { name: username ?? "" })}
      value={at}
      disabled={busy}
      onChange={(event) => {
        const to = Number(event.currentTarget.value);
        run(() => moveInBattlegroundsLobby(view.code, profileId, to));
      }}
    >
      {view.seats.map((_, index) => (
        <option key={index} value={index}>
          {words(index)}
        </option>
      ))}
    </select>
  );
}

function BotSeat({ view, seat, at, busy, run }: Omit<SeatProps, "onInvite">): ReactElement {
  const strength = seat.bot ?? 1;
  const host = view.you !== null && view.you === view.host;
  return (
    <>
      <span className="lobby-seat__name">{t("Bot")}</span>
      {host ? (
        <select
          className="lobby-select"
          data-testid={bgTestid.lobbyBot(at)}
          aria-label={t("Bot's strength, seat {seat}", { seat: formatNumber(at + 1) })}
          value={strength}
          disabled={busy}
          onChange={(event) => {
            const next = Number(event.currentTarget.value);
            run(() => setBattlegroundsBot(view.code, at, next));
          }}
        >
          {upTo(bgConstants().botStrengths).map((each) => (
            <option key={each} value={each}>
              {strengthWords(each)}
            </option>
          ))}
        </select>
      ) : (
        <span className="lobby-seat__state" data-testid={bgTestid.lobbyBot(at)}>
          {strengthWords(strength)}
        </span>
      )}
      {host && (
        <button
          type="button"
          className="link-button"
          data-testid={bgTestid.lobbyRemove(at)}
          aria-label={t("Remove the bot in seat {seat}", { seat: formatNumber(at + 1) })}
          disabled={busy}
          onClick={() => {
            run(() => setBattlegroundsBot(view.code, at, null));
          }}
        >
          {t("Remove")}
        </button>
      )}
    </>
  );
}

/** The middle strength, for a bot whose host has not chosen one. */
function plainBot(): number {
  return Math.ceil(bgConstants().botStrengths / 2);
}

function Seat({ view, seat, at, busy, run, onInvite }: SeatProps): ReactElement {
  const host = view.you !== null && view.you === view.host;
  const { profileId, username, bot, ready } = seat;
  const kind = profileId !== undefined ? "person" : bot !== undefined ? "bot" : "empty";
  return (
    <div
      className={kind === "empty" ? "lobby-seat lobby-seat--empty" : "lobby-seat"}
      data-testid={bgTestid.lobbySeat(at)}
      data-seat={kind}
      data-you={view.you === at ? "true" : undefined}
      data-ready={kind === "person" ? String(ready) : undefined}
    >
      {kind === "bot" && <BotSeat view={view} seat={seat} at={at} busy={busy} run={run} />}
      {kind === "person" && (
        <>
          <SeatNumber view={view} seat={seat} at={at} busy={busy} run={run} />
          <span className="lobby-seat__name">
            {username}
            {view.host === at && (
              <span className="lobby-seat__crown" title={t("Host")} role="img" aria-label={t("Host")}>
                <Icon name="crown" />
              </span>
            )}
          </span>
          <span className="lobby-seat__state" data-state={ready ? "ready" : "choosing"}>
            {ready && <Icon name="check" />} {ready ? t("Ready") : t("Not ready")}
          </span>
          {host && view.host !== at && profileId !== undefined && (
            <button
              type="button"
              className="link-button"
              data-testid={bgTestid.lobbyRemove(at)}
              aria-label={t("Remove {name}", { name: username ?? "" })}
              disabled={busy}
              onClick={() => {
                run(() => removeFromBattlegroundsLobby(view.code, profileId));
              }}
            >
              {t("Remove")}
            </button>
          )}
        </>
      )}
      {kind === "empty" && (
        <>
          <span className="lobby-note">{t("Empty seat")}</span>
          {host && (
            <button
              type="button"
              className="button-secondary"
              data-testid={bgTestid.lobbyAddBot(at)}
              aria-label={t("Add a bot, seat {seat}", { seat: formatNumber(at + 1) })}
              disabled={busy}
              onClick={() => {
                run(() => setBattlegroundsBot(view.code, at, plainBot()));
              }}
            >
              {t("Add a bot")}
            </button>
          )}
          {view.you !== null && (
            <button type="button" className="link-button" disabled={busy} onClick={onInvite}>
              {t("Invite a friend")}
            </button>
          )}
        </>
      )}
    </div>
  );
}

/** Everyone sees them and the host alone changes them. */
function Settings({ view, busy, run }: { view: BgLobbyView; busy: boolean; run: Run }): ReactElement {
  const id = useId();
  const { seatsMin, seatsMax } = bgConstants();
  const host = view.you !== null && view.you === view.host;
  const seats = view.seats.length;
  return (
    <>
      <div className="lobby__setting">
        <label htmlFor={`${id}-seats`}>{t("Seats")}</label>
        {host ? (
          <select
            id={`${id}-seats`}
            className="lobby-select"
            data-testid={bgTestid.lobbySeats}
            value={seats}
            disabled={busy}
            onChange={(event) => {
              const next = Number(event.currentTarget.value);
              run(() => setBattlegroundsLobby(view.code, { seats: next }));
            }}
          >
            {upTo(seatsMax, seatsMin).map((each) => (
              <option key={each} value={each}>
                {formatNumber(each)}
              </option>
            ))}
          </select>
        ) : (
          <output id={`${id}-seats`} data-testid={bgTestid.lobbySeats}>
            {formatNumber(seats)}
          </output>
        )}
      </div>
      <div className="lobby__setting">
        <label htmlFor={`${id}-pace`}>{t("Shop time")}</label>
        {host ? (
          <select
            id={`${id}-pace`}
            className="lobby-select"
            data-testid={bgTestid.lobbyPace}
            value={view.pace}
            disabled={busy}
            onChange={(event) => {
              const next = PACES.find((pace) => pace === event.currentTarget.value);
              if (next !== undefined) run(() => setBattlegroundsLobby(view.code, { pace: next }));
            }}
          >
            {PACES.map((pace) => (
              <option key={pace} value={pace}>
                {paceWords(pace)}
              </option>
            ))}
          </select>
        ) : (
          <output id={`${id}-pace`} data-testid={bgTestid.lobbyPace}>
            {paceWords(view.pace)}
          </output>
        )}
      </div>
    </>
  );
}

function Lobby({ view, removed, guest, reload }: { view: BgLobbyView; removed: boolean; guest: boolean; reload: () => void }): ReactElement {
  const [working, setWorking] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const inviteHeading = useRef<HTMLHeadingElement>(null);
  const clearOfToasts = useToastClearance("bottom");
  const { code, started, gameId } = view;
  const busy = working || started;

  // A Start this screen saw takes everyone in; one that reads a game already on offers it, so a player who is out can
  // stay (R9258003). Replaced, so Back from the game does not come here first.
  const [waited, setWaited] = useState(!started);
  if (!started && !waited) setWaited(true);
  useEffect(() => {
    if (waited && gameId !== null) navigate(paths.battlegroundsGame(gameId), { replace: true, force: true });
  }, [waited, gameId]);

  const run: Run = (work) => {
    setWorking(true);
    setError(null);
    attempt(work)
      .catch((cause: unknown) => {
        setError(messageOf(cause));
      })
      .finally(() => {
        setWorking(false);
        reload();
      });
  };

  const member = view.you !== null;
  const host = member && view.you === view.host;
  const ready = view.you !== null && view.seats[view.you]?.ready === true;
  const empty = view.seats.flatMap((seat, at) => (seat.profileId === undefined && seat.bot === undefined ? [at] : []));
  const allReady = empty.length === 0 && view.seats.every((seat) => seat.profileId === undefined || seat.ready);
  return (
    <section className="lobby-card lobby" aria-labelledby={PAGE_TITLE_ID}>
      <header className="lobby__head">
        <LobbyCode code={code} url={`${window.location.origin}${view.link}`} />
      </header>
      {removed && (
        <p className="lobby__notice" role="status" data-testid={bgTestid.lobbyRemoved}>
          {t("You were removed from this lobby.")}
        </p>
      )}
      {started && (
        <p className="lobby__notice" role="status">
          {t("This lobby's game is on. The lobby opens again when it ends.")}{" "}
          {gameId !== null && (
            <a href={paths.battlegroundsGame(gameId)} data-testid={bgTestid.lobbyGame} onClick={followInApp(paths.battlegroundsGame(gameId))}>
              {t("Go to the game")}
            </a>
          )}
        </p>
      )}
      <div className="lobby__body">
        <ol className="bg-seats" aria-label={t("Seats")}>
          {view.seats.map((seat, at) => (
            <li key={at}>
              <Seat view={view} seat={seat} at={at} busy={busy} run={run} onInvite={() => inviteHeading.current?.focus()} />
            </li>
          ))}
        </ol>
        <div className="lobby__side">
          <Settings view={view} busy={busy} run={run} />
          {host && empty.length > 0 && (
            <button
              type="button"
              className="button-secondary"
              data-testid={bgTestid.lobbyFill}
              disabled={busy}
              onClick={() => {
                run(async () => {
                  for (const at of empty) await setBattlegroundsBot(code, at, plainBot());
                });
              }}
            >
              {t("Fill the empty seats with bots")}
            </button>
          )}
          {member && guest && empty.length > 0 && !started && (
            <div className="lobby__invites">
              <h2 className="lobby__subhead" tabIndex={-1} ref={inviteHeading}>
                {t("Invite")}
              </h2>
              <p className="lobby-note">{t("Send a friend the link or the code to play them here.")}</p>
            </div>
          )}
          {member && !guest && empty.length > 0 && !started && (
            <InviteList
              code={code}
              seated={view.seats.flatMap((seat) => (seat.profileId === undefined ? [] : [seat.profileId]))}
              busy={busy}
              heading={inviteHeading}
              run={run}
              invite={inviteToBattlegroundsLobby}
            />
          )}
        </div>
      </div>
      {error !== null && (
        <p className="lobby__error" role="alert" data-testid={bgTestid.lobbyError}>
          {t(error)}
        </p>
      )}
      <footer className="lobby__actions" ref={clearOfToasts}>
        {member ? (
          <>
            <button
              type="button"
              className="button-secondary"
              data-testid={bgTestid.lobbyLeave}
              disabled={busy}
              onClick={() => {
                run(async () => {
                  await leaveBattlegroundsLobby(code);
                  navigate(paths.battlegrounds);
                });
              }}
            >
              {t("Leave")}
            </button>
            <button
              type="button"
              className="button-secondary lobby__ready"
              data-testid={bgTestid.lobbyReady}
              aria-pressed={ready}
              disabled={busy}
              onClick={() => {
                run(() => readyBattlegroundsLobby(code, !ready));
              }}
            >
              {ready ? t("Not ready") : t("Ready")}
            </button>
            {host && (
              <button
                type="button"
                className="button-primary"
                data-testid={bgTestid.lobbyStart}
                disabled={busy || !allReady}
                onClick={() => {
                  run(() => startBattlegroundsLobby(code));
                }}
              >
                {t("Start")}
              </button>
            )}
          </>
        ) : (
          <button
            type="button"
            className="button-primary"
            data-testid={bgTestid.lobbyJoin}
            disabled={busy}
            onClick={() => {
              run(() => joinBattlegroundsLobby(code));
            }}
          >
            {t("Join lobby")}
          </button>
        )}
      </footer>
    </section>
  );
}

/** R10421004: a guest has no friends list, so they send the link themselves. */
export default function CustomLobby({ code, token }: { code: string; token: string }): ReactElement {
  useLocale();
  const [read, reload] = useLobbyRead(code, SOURCE);
  const view = read.kind === "ready" ? read.value : null;
  const seated = view !== null && view.you !== null;
  // R3730004: a member who reads the lobby as a visitor was removed from it.
  const [wasMember, setWasMember] = useState(false);
  if (seated && !wasMember) setWasMember(true);
  // R6209000: a read that seats the viewer answers the lobby's held invite.
  useEffect(() => {
    if (seated) dropInvite(code);
  }, [code, seated]);
  return (
    <div className="lobby-screen" data-testid={bgTestid.lobby}>
      <BackLink to={paths.battlegrounds} title={t("Battlegrounds lobby")} />
      {read.kind === "loading" && <Loading what="Loading the lobby…" slow skeleton="panel" />}
      {read.kind === "closed" && (
        <section className="lobby-card lobby-closed" data-testid={bgTestid.lobbyClosed}>
          <p>{t("This lobby is closed.")}</p>
          <a className="button-primary" href={paths.battlegrounds} onClick={followInApp(paths.battlegrounds)}>
            {t("Back to Battlegrounds")}
          </a>
        </section>
      )}
      {read.kind === "failed" && <LoadFailed what={t("The lobby didn't load.")} failure={read.failure} testId={bgTestid.lobbyError} onRetry={reload} />}
      {view !== null && <Lobby view={view} removed={wasMember && !seated} guest={isDeviceKey(token)} reload={reload} />}
    </div>
  );
}
