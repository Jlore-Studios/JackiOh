// The way into a private lobby (R3730000) on `/play` and `/together`: Create, Join by code, and the
// player's own lobbies not started, so a reload finds its lobby again (R3730004). A co-op panel also makes
// and lists 2v2 lobbies (R3731000) and offers the way back to a live co-op game (B42). Rule 7: the server
// makes the lobby and refuses what it refuses.

import { useEffect, useId, useState, type ReactElement } from "react";

import { t, useLocale } from "../i18n/i18n.ts";
import type { QueueMode } from "../net/api.ts";
import { getDuosLive } from "../net/duos.ts";
import { attempt, messageOf } from "../net/errors.ts";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { MODE_LABEL } from "../net/liveGame.ts";
import { navigate, paths } from "../net/navigate.ts";
import { readPlayFormat } from "../game/playFormat.ts";
import { followInApp } from "../routes/nav.tsx";
import { useOnce } from "../routes/useOnce.ts";
import { cardFormatField, createLobby, getMyLobbies, type LobbySettings, type MyLobby } from "./api.ts";
import { JoinByCode, type PanelError } from "./shared.tsx";
import { lobbyTestid } from "./testids.ts";
import "./lobby.css";

function lobbyWords(lobby: MyLobby): string {
  if (lobby.settings.format === "duel") return t("1v1 · {mode}", { mode: t(MODE_LABEL[lobby.settings.mode]) });
  return lobby.settings.format === "2v2" ? t("2v2") : t("Co-op");
}

/** The screen a panel stands on: Play's 1v1 or its co-op one (R3732002), which makes 2v2 lobbies too (R3731000). */
export type LobbyPanelFormat = "duel" | "coop";

export type LobbyPanelProps = {
  format: LobbyPanelFormat;
  /** A 1v1 lobby's first mode: the one the Play screen has chosen. */
  mode?: QueueMode;
  /** Drawn as a mode's door draws its other panels, for a screen whose picture lies behind it. */
  boxed?: boolean;
  /** R10637000: a visitor with no account yet, whose press asks for one; nothing is read. */
  onAsk?: (() => void) | undefined;
  /** Makes a lobby as the panel opens: what that visitor pressed, once they are in. */
  atOnce?: boolean;
};

/** R6371000: a new 1v1 lobby's settings; an All random one starts on the device's Format pick. */
function duelSettings(mode: QueueMode): LobbySettings {
  return { format: "duel", mode, ...(mode === "random" ? cardFormatField(readPlayFormat()) : {}) };
}

export function LobbyPanel({ format, mode, boxed = false, onAsk, atOnce = false }: LobbyPanelProps): ReactElement {
  useLocale();
  const headingId = useId();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<PanelError | null>(null);
  const [mine, setMine] = useState<readonly MyLobby[]>([]);
  const [live, setLive] = useState<string | null>(null);
  const [liveFailure, setLiveFailure] = useState<ReadFailure | null>(null);
  const [liveRound, setLiveRound] = useState(0);

  const nobody = onAsk !== undefined;
  useEffect(() => {
    if (nobody) return undefined;
    let canceled = false;
    attempt(getMyLobbies).then(
      (answer) => {
        if (!canceled) setMine(answer.lobbies);
      },
      () => undefined,
    );
    return () => {
      canceled = true;
    };
  }, [nobody]);

  // B42: a co-op screen offers the way back to the live co-op game; #1900: a failed read says why, with Try again.
  useEffect(() => {
    if (format !== "coop") return undefined;
    let canceled = false;
    attempt(getDuosLive).then(
      (answer) => {
        if (!canceled) setLive(answer.matchId);
      },
      (cause: unknown) => {
        if (!canceled) setLiveFailure(readFailureOf(cause));
      },
    );
    return () => {
      canceled = true;
    };
  }, [format, liveRound]);

  const create = (settings: LobbySettings): void => {
    setBusy(true);
    setError(null);
    attempt(() => createLobby(settings)).then(
      (made) => {
        navigate(paths.lobby(made.code));
      },
      (cause: unknown) => {
        setBusy(false);
        setError({ key: messageOf(cause) });
      },
    );
  };

  const first: LobbySettings = format === "duel" ? duelSettings(mode ?? "bo1") : { format, difficulty: "medium" };
  useOnce(atOnce, () => {
    create(first);
  });

  const shown = mine.filter((lobby) => lobby.settings.format === format || (format === "coop" && lobby.settings.format === "2v2"));
  return (
    <section className={`lobby-card lobby-panel${boxed ? " play-panel bg-door__panel" : ""}`} aria-labelledby={headingId} data-testid={lobbyTestid.panel} data-format={format}>
      <h2 id={headingId} className="play-panel__heading">
        {format === "duel" ? t("Play a friend") : t("Co-op with a friend")}
      </h2>
      {live === null ? null : (
        <a className="button-secondary" data-testid={lobbyTestid.rejoin} href={paths.duos(live)} onClick={followInApp(paths.duos(live))}>
          {t("Back to your co-op game")}
        </a>
      )}
      {liveFailure === null ? null : (
        <LoadFailed
          compact
          what={t("Your live co-op game didn't load.")}
          failure={liveFailure}
          retryTestId={lobbyTestid.liveRetry}
          onRetry={() => {
            setLiveFailure(null);
            setLiveRound((before) => before + 1);
          }}
        />
      )}
      <p className="lobby-note">
        {format === "duel"
          ? t("Make a private lobby, invite a friend, and start when you're both ready.")
          : t("Make a co-op lobby, invite a friend, and take on the AI team together.")}
      </p>
      <button
        type="button"
        className="button-secondary"
        data-testid={lobbyTestid.create}
        disabled={busy}
        onClick={() => {
          if (onAsk === undefined) create(first);
          else onAsk();
        }}
      >
        {t("Create a lobby")}
      </button>
      {format === "coop" ? (
        <button
          type="button"
          className="button-secondary"
          data-testid={lobbyTestid.create2v2}
          disabled={busy}
          onClick={() => {
            create({ format: "2v2" });
          }}
        >
          {t("Create a 2v2 lobby")}
        </button>
      ) : null}
      {shown.length === 0 ? null : (
        <ul className="lobby-panel__mine" data-testid={lobbyTestid.mine}>
          {shown.map((lobby) => (
            <li key={lobby.code}>
              <a href={paths.lobby(lobby.code)} onClick={followInApp(paths.lobby(lobby.code))}>
                {t("Your lobby {code} · {what}", { code: lobby.code, what: lobbyWords(lobby) })}
              </a>
            </li>
          ))}
        </ul>
      )}
      <JoinByCode to={paths.lobby} onError={setError} />
      {error === null ? null : (
        <p className="lobby__error" role="alert" data-testid={lobbyTestid.error}>
          {t(error.key, error.params)}
        </p>
      )}
    </section>
  );
}
