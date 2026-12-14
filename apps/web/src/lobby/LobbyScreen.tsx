// The private lobby screen, `/lobby/:code` (SPEC §9.5, §13.9; R3730000 to R3730006, R3731000, R6209000): one screen
// for a 1v1 lobby, a co-op lobby and a 2v2. Its seats show who is in, an empty seat invites a friend, each
// member picks their own deck and presses Ready, the host sets the game and presses Start, and a countdown
// opens the board. A 2v2's seats are two teams: a member other than the host switches team, and the host
// moves a member across, by a seat's button or by dragging it onto another. With no lobby under the code it
// is the classic room's join card, so an old link still joins.
//
// CLAUDE.md rule 7: the screen sends intent and draws the server's view. Who may enter, what a pick may
// be, who sits on which team, whether the Start may go and every seat's state are the server's; a refusal
// is shown in its words. The view holds no card, no 1v1 opponent's deck and no other team's. It reads again on every `lobby` push over the social
// socket, every LOBBY_POLL_MS while the socket is down, and as the lobby's time runs out.

import {
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
  type DragEvent,
  type FormEvent,
  type ReactElement,
  type RefObject,
} from "react";
import { createPortal } from "react-dom";

import { DIFFICULTIES, type Difficulty } from "@jackioh/engine/config";
import { LOBBY_START_COUNTDOWN_SECONDS } from "@jackioh/server-config";
import { FORMAT_ALL, leanInFormat, type FormatPick, type LeanPick } from "@jackioh/shared";

import { FormatPicker } from "../game/FormatPicker.tsx";
import { LeanSetPicker, readPlayLean, writePlayLean } from "../game/LeanNewest.tsx";
import { readPlayFormat, writePlayFormat } from "../game/playFormat.ts";
import { Icon } from "../icons/Icon.tsx";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { dropInvite } from "../inbox/invites.ts";
import { ApiRequestError, joinRoom, type ModeChoice, type QueueMode, type SavedDeck } from "../net/api.ts";
import { joinDuosRoom } from "../net/duos.ts";
import { MODE_LABEL } from "../net/liveGame.ts";
import { navigate, paths } from "../net/navigate.ts";
import { lobbyLinkUrl, sendRoomLink } from "../net/roomLink.ts";
import { getFriends, type Friend } from "../net/social.ts";
import { attempt, messageOf } from "../net/errors.ts";
import { QUEUE_MODES, Verdict, useLobbyData, verdictFor, type LobbyData } from "../routes/play.tsx";
import { BackLink, followInApp } from "../routes/nav.tsx";
import { PAGE_TITLE_ID } from "../routes/PageTitle.tsx";
import { onFriendsPush, onLobbyPush, useSocialPoll } from "../together/socialPoll.ts";
import { STATUS_WORDS } from "../together/words.tsx";
import { choiceOf, firstDeck, firstTrio } from "../together/challengeChoice.ts";
import {
  enterLobby,
  getLobby,
  inviteToLobby,
  leaveLobby,
  moveInLobby,
  cardFormatField,
  pickLobby,
  readyLobby,
  removeFromLobby,
  setLobbySettings,
  startLobby,
  switchLobbyTeam,
  type CoopPick,
  type CoopRoomView,
  type LobbyMoveSeat,
  type LobbyRead,
  type LobbyRole,
  type LobbySeat,
  type LobbySettingsChange,
  type LobbyView,
  type RoomView,
} from "./api.ts";
import { LOBBY_COUNTDOWN_TICK_MS, LOBBY_POLL_MS } from "./config.ts";
import { takeInviteRefusal } from "./inviteRefusal.ts";
import { canStart, deckWords, lobbyTeamOf, moveTargetOf, otherTeamHasRoom, seatsOf, type SeatShown } from "./seats.ts";
import { lobbyTestid } from "./testids.ts";
import { coopStartingDeck, rememberCoopPick } from "./coopDeck.ts";
import "./lobby.css";

/** Unit conversion, not configuration. */
const MS_PER_SECOND = 1000;

/** The co-op deck select's value for a random deck. */
const RANDOM = "random";

/** R3731000: what a seat the host drags carries, its member's profile id. */
const SEAT_DRAG_MIME = "application/x-jackioh-lobby-seat";

export const DIFFICULTY_LABEL: Readonly<Record<Difficulty, string>> = { easy: "Easy", medium: "Medium", hard: "Hard" };

/** The board a started lobby opens: a series for Conquest, a Duos board for co-op and a 2v2, or a match (R3730002). */
export function boardOf(view: LobbyView): string | null {
  if (view.seriesId !== null) return paths.series(view.seriesId);
  if (view.matchId === null) return null;
  return view.settings.format === "duel" ? paths.match(view.matchId) : paths.duos(view.matchId);
}

/** R3731000: a 2v2 team's name from the reader's seat: theirs, else the host's or the other one. */
function teamName(team: 0 | 1, yours: 0 | 1 | null): string {
  if (team === yours) return t("Your team");
  return team === 0 ? t("Host's team") : t("Other team");
}

/** A seat's role, for the AI's none. */
function roleOf(shown: SeatShown): LobbyRole | null {
  if (shown.kind === "ai") return null;
  return shown.kind === "player" ? shown.seat.role : shown.role;
}

type Read =
  | { kind: "loading" }
  | { kind: "ready"; value: LobbyRead }
  | { kind: "closed" }
  | { kind: "failed"; message: string };

/** The lobby under `code` as the server shows it, read again on `reload`, a push, a poll and its expiry. */
function useLobbyRead(code: string): [Read, () => void] {
  const [read, setRead] = useState<Read>({ kind: "loading" });
  const [round, setRound] = useState(0);
  const [retry, setRetry] = useState(0);
  const readRef = useRef(read);
  useEffect(() => {
    readRef.current = read;
  }, [read]);
  const social = useSocialPoll();
  const reload = useCallback((): void => {
    setRound((before) => before + 1);
  }, []);
  useEffect(() => {
    let canceled = false;
    attempt(() => getLobby(code)).then(
      (value) => {
        if (!canceled) setRead({ kind: "ready", value });
      },
      (cause: unknown) => {
        if (canceled) return;
        // R4021000: a non-404 re-read keeps a lobby already shown and schedules one retry.
        if (cause instanceof ApiRequestError && cause.status === 404) setRead({ kind: "closed" });
        else if (readRef.current.kind === "ready") setRetry((n) => n + 1);
        else setRead({ kind: "failed", message: messageOf(cause) });
      },
    );
    return () => {
      canceled = true;
    };
  }, [code, round]);
  // R3730000: a push names the lobby that changed.
  useEffect(() => onLobbyPush((pushed) => pushed === code && reload()), [code, reload]);
  // R3730000: the server pushes only to a socket it holds when it writes, so whenever the socket comes up
  // (or drops) the lobby reads once for what changed meanwhile, as the open chat does (R3214000).
  const lastLive = useRef<boolean | null>(null);
  useEffect(() => {
    if (lastLive.current !== null && lastLive.current !== social.live) reload();
    lastLive.current = social.live;
  }, [social.live, reload]);
  // While the socket is down, the lobby reads itself at its own pace, hidden tab or not (R3205000): a
  // Start begins the game at once (R3730002), and this read takes the member to its board.
  useEffect(() => {
    if (social.live) return undefined;
    const timer = window.setInterval(reload, LOBBY_POLL_MS);
    return () => {
      window.clearInterval(timer);
    };
  }, [social.live, reload]);
  // R4021000: retry a failed re-read once at the lobby's pace even while the socket is live.
  useEffect(() => {
    if (retry === 0) return undefined;
    const timer = window.setTimeout(reload, LOBBY_POLL_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [retry, reload]);
  // R3730004: an idle lobby closes at its expiry, so the screen reads it then.
  const expiresAt = read.kind === "ready" && read.value.kind === "lobby" ? read.value.expiresAt : null;
  useEffect(() => {
    if (expiresAt === null) return undefined;
    const timer = window.setTimeout(reload, Math.max(0, expiresAt - Date.now()) + MS_PER_SECOND);
    return () => {
      window.clearTimeout(timer);
    };
  }, [expiresAt, reload]);
  return [read, reload];
}

export type LobbyScreenProps = { token: string; code: string };

export function LobbyScreen({ token, code }: LobbyScreenProps): ReactElement {
  useLocale();
  const [read, reload] = useLobbyRead(code);
  // R3730004: a member who reads the lobby as a visitor was removed from it.
  const [wasMember, setWasMember] = useState(false);
  const view = read.kind === "ready" && read.value.kind === "lobby" ? read.value : null;
  const removed = view !== null && view.you === null && wasMember;
  if (view !== null && view.you !== null && !wasMember) setWasMember(true);
  // R6209000: a read that seats the viewer answers the lobby's held invite, however they came in.
  const seated = view !== null && view.you !== null;
  useEffect(() => {
    if (seated) dropInvite(code);
  }, [code, seated]);

  let body: ReactElement;
  if (read.kind === "loading") {
    body = (
      <p className="lobby-note" role="status">
        {t("Loading the lobby…")}
      </p>
    );
  } else if (read.kind === "closed") {
    body = (
      <section className="lobby-card lobby-closed" data-testid={lobbyTestid.closed}>
        <p>{t("This lobby is closed.")}</p>
        <a className="button-primary" href={paths.play} onClick={followInApp(paths.play)}>
          {t("Back to the lobby")}
        </a>
      </section>
    );
  } else if (read.kind === "failed") {
    body = (
      <section className="lobby-card" role="alert" data-testid={lobbyTestid.error}>
        <p>{t("The lobby could not be read: {message}", { message: t(read.message) })}</p>
        <button type="button" className="button-secondary" onClick={reload}>
          {t("Try again")}
        </button>
      </section>
    );
  } else if (read.value.kind === "lobby") {
    body = <Lobby token={token} view={read.value} removed={removed} reload={reload} />;
  } else {
    body = <RoomJoinCard token={token} room={read.value} />;
  }
  return (
    <div className="lobby-screen" data-testid={lobbyTestid.screen}>
      <BackLink title={t("Private lobby")} />
      {body}
    </div>
  );
}

/** The lobby itself: its code, its seats, its settings, the member's deck, invites and the actions. */
function Lobby({ token, view, removed, reload }: { token: string; view: LobbyView; removed: boolean; reload: () => void }): ReactElement {
  const [busy, setBusy] = useState(false);
  // R3874000: an invite refused on Play together opens this lobby saying why, once; the next request clears it.
  // The English sentence is kept and worded when drawn, so a later language switch rewords it.
  const [error, setError] = useState<string | null>(() => takeInviteRefusal(view.code));
  const [copied, setCopied] = useState<"code" | "shared" | "copied" | null>(null);
  // R3954000: Ready is drawn in the action bar, so YourDeck portals it into this slot.
  const [readySlot, setReadySlot] = useState<HTMLElement | null>(null);
  const inviteHeading = useRef<HTMLHeadingElement>(null);

  /** One request at a time; its refusal is shown, and every answer reads the lobby again. */
  const run = (work: () => Promise<unknown>, onRefused?: () => void): void => {
    setBusy(true);
    setError(null);
    attempt(work)
      .then(
        () => undefined,
        (cause: unknown) => {
          // The English sentence is kept and worded when drawn, so a later language switch rewords it.
          setError(messageOf(cause));
          onRefused?.();
        },
      )
      .finally(() => {
        setBusy(false);
        reload();
      });
  };

  const you = view.you;
  const host = you === "host";
  const member = you !== null;
  const full = view.seats.every((seat) => seat.player !== null);
  const started = view.startedAt !== null;
  const twoVTwo = view.settings.format === "2v2";
  const yourTeam = you === null ? null : lobbyTeamOf(you);
  const move = (profileId: string, seat: LobbyMoveSeat): void => {
    run(() => moveInLobby(view.code, profileId, seat));
  };
  /** R3731000: the seat a host's drag may drop on: in a 2v2, any but the host's own. */
  const dropRoleOf = (shown: SeatShown): LobbyMoveSeat | null => {
    const role = roleOf(shown);
    return host && twoVTwo && role !== null && role !== "host" ? role : null;
  };

  return (
    <section className="lobby-card lobby" aria-labelledby={PAGE_TITLE_ID} data-format={view.settings.format}>
      <header className="lobby__head">
        <div className="lobby__code">
          <span className="lobby__code-label">{t("Code")}</span>
          <code data-testid={lobbyTestid.code}>{view.code}</code>
          <button
            type="button"
            className="button-secondary"
            data-testid={lobbyTestid.copyCode}
            onClick={() => {
              void attempt(() => navigator.clipboard.writeText(view.code)).then(() => {
                setCopied("code");
              }, () => undefined);
            }}
          >
            {t("Copy")}
          </button>
          <button
            type="button"
            className="button-secondary"
            data-testid={lobbyTestid.copyLink}
            onClick={() => {
              void attempt(() => sendRoomLink(lobbyLinkUrl(view.code))).then(setCopied, () => undefined);
            }}
          >
            {t("Copy link")}
          </button>
          {copied === null ? null : (
            <span className="lobby-note" role="status">
              {copied === "shared" ? t("Link shared.") : t("Copied.")}
            </span>
          )}
        </div>
      </header>

      {removed ? (
        <p className="lobby__notice" role="status" data-testid={lobbyTestid.removed}>
          {t("You were removed from this lobby.")}
        </p>
      ) : null}

      <div className="lobby__body">
        <div className="lobby__seats">
          {seatsOf(view).map((team, index) => {
            // R3731000: a 2v2's teams are the host's (1) and the other (2); the coin picks which plays as A.
            const name = twoVTwo ? String(index + 1) : index === 0 ? "a" : "b";
            const label = twoVTwo ? teamName(index === 0 ? 0 : 1, yourTeam) : null;
            return (
              <div
                key={name}
                className="lobby__team"
                data-testid={lobbyTestid.team}
                data-team={name}
                role={label === null ? undefined : "group"}
                aria-label={label ?? undefined}
              >
                {label === null ? null : (
                  <p className="lobby__team-name" aria-hidden="true">
                    {label}
                  </p>
                )}
                {team.map((shown, place) => (
                  <Seat
                    key={`${String(index)}-${String(place)}`}
                    shown={shown}
                    hostView={host}
                    duel={view.settings.format === "duel"}
                    busy={busy || started}
                    moveTo={host && twoVTwo && shown.kind === "player" ? moveTargetOf(view, shown.seat.role) : null}
                    dropRole={dropRoleOf(shown)}
                    onInvite={() => inviteHeading.current?.focus()}
                    onEnter={() => {
                      run(() => enterLobby(view.code));
                    }}
                    onRemove={(profileId) => {
                      run(() => removeFromLobby(view.code, profileId));
                    }}
                    onMove={move}
                  />
                ))}
              </div>
            );
          })}
          {twoVTwo && you !== null && you !== "host" ? (
            <button
              type="button"
              className="button-secondary lobby__switch"
              data-testid={lobbyTestid.switchTeam}
              disabled={busy || started || !otherTeamHasRoom(view, you)}
              onClick={() => {
                run(() => switchLobbyTeam(view.code));
              }}
            >
              {t("Switch team")}
            </button>
          ) : null}
        </div>

        <div className="lobby__side">
          <Settings view={view} disabled={!host || busy || started} onChange={(change) => {
            run(() => setLobbySettings(view.code, change));
          }} />
          {member ? <YourDeck token={token} view={view} busy={busy || started} run={run} readySlot={readySlot} /> : null}
          {member && !full && !started ? <InviteList code={view.code} heading={inviteHeading} run={run} /> : null}
        </div>
      </div>

      {error === null ? null : (
        <p className="lobby__error" role="alert" data-testid={lobbyTestid.error}>
          {t(error)}
        </p>
      )}
      {started ? <Countdown view={view} /> : null}

      <footer className="lobby__actions">
        {member ? (
          <button
            type="button"
            className="button-secondary"
            data-testid={lobbyTestid.leave}
            disabled={busy || started}
            onClick={() => {
              run(async () => {
                await leaveLobby(view.code);
                navigate(paths.play);
              });
            }}
          >
            {t("Leave")}
          </button>
        ) : null}
        {member ? <div className="lobby__ready-slot" ref={setReadySlot} /> : null}
        {host ? (
          <button
            type="button"
            className="button-primary"
            data-testid={lobbyTestid.start}
            disabled={busy || !canStart(view)}
            onClick={() => {
              run(() => startLobby(view.code));
            }}
          >
            {t("Start")}
          </button>
        ) : null}
      </footer>
    </section>
  );
}

/**
 * R3731000: what a seat the host may drop a dragged seat on answers: the drag's member to this seat, unless
 * it is the seat dragged. No handlers where nothing may drop.
 */
function dropProps(
  role: LobbyMoveSeat | null,
  self: string | null,
  onMove: (profileId: string, seat: LobbyMoveSeat) => void,
): { onDragOver?: (event: DragEvent<HTMLElement>) => void; onDrop?: (event: DragEvent<HTMLElement>) => void } {
  if (role === null) return {};
  return {
    onDragOver: (event) => {
      if (Array.from(event.dataTransfer.types).includes(SEAT_DRAG_MIME)) event.preventDefault();
    },
    onDrop: (event) => {
      const profileId = event.dataTransfer.getData(SEAT_DRAG_MIME);
      if (profileId === "") return;
      event.preventDefault();
      if (profileId !== self) onMove(profileId, role);
    },
  };
}

/** One seat: a player, an empty seat to invite into or take, or one of the AI's. */
function Seat({
  shown,
  hostView,
  duel,
  busy,
  moveTo,
  dropRole,
  onInvite,
  onEnter,
  onRemove,
  onMove,
}: {
  shown: SeatShown;
  hostView: boolean;
  duel: boolean;
  busy: boolean;
  /** R3731000: the seat the host's Move asks for this seat's member; null offers none. */
  moveTo: LobbyMoveSeat | null;
  /** R3731000: this seat, when the host may drop another seat's member on it; else null. */
  dropRole: LobbyMoveSeat | null;
  onInvite: () => void;
  onEnter: () => void;
  onRemove: (profileId: string) => void;
  onMove: (profileId: string, seat: LobbyMoveSeat) => void;
}): ReactElement {
  if (shown.kind === "ai") {
    return (
      <div className="lobby-seat lobby-seat--ai" data-testid={lobbyTestid.seat} data-seat="ai">
        <span className="lobby-seat__name">{t("AI team")}</span>
        <span className="lobby-seat__state">{shown.label}</span>
      </div>
    );
  }
  if (shown.kind === "invite") {
    return (
      <button
        type="button"
        className="lobby-seat lobby-seat--empty"
        data-testid={lobbyTestid.invite}
        data-seat="invite"
        data-role={shown.role}
        disabled={busy}
        onClick={onInvite}
        {...dropProps(busy ? null : dropRole, null, onMove)}
      >
        <span aria-hidden="true">+</span> {t("Invite a friend")}
      </button>
    );
  }
  if (shown.kind === "open") {
    return (
      <div className="lobby-seat lobby-seat--empty" data-seat="open">
        <button type="button" className="button-primary" data-testid={lobbyTestid.enter} disabled={busy} onClick={onEnter}>
          {t("Join lobby")}
        </button>
      </div>
    );
  }
  const { seat } = shown;
  const player = seat.player;
  const draggable = moveTo !== null && player !== null && !busy;
  return (
    <div
      className="lobby-seat"
      data-testid={lobbyTestid.seat}
      data-seat={seat.role}
      data-state={seat.state}
      data-you={shown.you ? "true" : "false"}
      draggable={draggable ? true : undefined}
      onDragStart={
        draggable
          ? (event) => {
              event.dataTransfer.setData(SEAT_DRAG_MIME, player.profileId);
              event.dataTransfer.effectAllowed = "move";
            }
          : undefined
      }
      {...dropProps(busy ? null : dropRole, player?.profileId ?? null, onMove)}
    >
      <span className="lobby-seat__portrait" aria-hidden="true">
        {player?.username.slice(0, 1) ?? "?"}
      </span>
      <span className="lobby-seat__name">
        {player?.username ?? ""}
        {shown.host ? (
          <span className="lobby-seat__crown" title={t("Host")} aria-label={t("Host")}>
            <Icon name="crown" />
          </span>
        ) : null}
      </span>
      {player === null ? null : <span className="lobby-seat__presence">{t(STATUS_WORDS[player.status])}</span>}
      <SeatDeck seat={seat} duel={duel} you={shown.you} />
      {hostView && !shown.host && player !== null ? (
        <button
          type="button"
          className="link-button"
          data-testid={lobbyTestid.remove}
          disabled={busy}
          onClick={() => {
            onRemove(player.profileId);
          }}
        >
          {t("Remove")}
        </button>
      ) : null}
      {moveTo !== null && player !== null ? (
        <button
          type="button"
          className="link-button"
          data-testid={lobbyTestid.move}
          disabled={busy}
          onClick={() => {
            onMove(player.profileId, moveTo);
          }}
        >
          {t("Move to the other team")}
        </button>
      ) : null}
    </div>
  );
}

/** A seat's deck line: its state, and the deck's name where it may be shown. */
function SeatDeck({ seat, duel, you }: { seat: LobbySeat; duel: boolean; you: boolean }): ReactElement {
  const named = seat.state === "ready" && (seat.deck !== null || seat.random) && (you || !duel);
  return (
    <span className="lobby-seat__state" data-state={seat.state}>
      {named ? `${seat.deck ?? t("Random deck")} · ` : null}
      {seat.state === "ready" ? <><Icon name="check" /> </> : null}
      {deckWords(seat)}
    </span>
  );
}

/** R3730003: the host's settings, which everyone sees and only the host changes. */
function Settings({
  view,
  disabled,
  onChange,
}: {
  view: LobbyView;
  disabled: boolean;
  onChange: (change: LobbySettingsChange) => void;
}): ReactElement {
  const id = useId();
  const host = view.you === "host";
  // R3731000: a 2v2 has nothing to set.
  if (view.settings.format === "2v2") {
    return (
      <div className="lobby__setting">
        <label htmlFor={id}>{t("Format")}</label>
        <output id={id} data-testid={lobbyTestid.settings}>
          {t("2v2 · two teams of two · unranked")}
        </output>
      </div>
    );
  }
  if (view.settings.format === "duel") {
    const mode = view.settings.mode;
    return (
      <>
        <div className="lobby__setting">
          <label htmlFor={id}>{t("Format")}</label>
          {host ? (
            <select
              id={id}
              className="lobby-select"
              data-testid={lobbyTestid.settings}
              value={mode}
              disabled={disabled}
              onChange={(event) => {
                const picked = QUEUE_MODES.find((each) => each === event.currentTarget.value);
                // R6371000: All random starts on the device's Format pick; the other modes take none.
                if (picked !== undefined) onChange({ mode: picked, ...(picked === "random" ? cardFormatField(readPlayFormat()) : {}) });
              }}
            >
              {QUEUE_MODES.map((each) => (
                <option key={each} value={each}>
                  {t("1v1 · {mode}", { mode: t(MODE_LABEL[each]) })}
                </option>
              ))}
            </select>
          ) : (
            <output id={id} data-testid={lobbyTestid.settings}>
              {t("1v1 · {mode}", { mode: t(MODE_LABEL[mode]) })}
            </output>
          )}
        </div>
        {mode === "random" ? (
          // R6371000: the host's pick, everyone's to see; the guest's picker is read-only.
          <FormatPicker
            testid={lobbyTestid.cardFormat}
            label={t("Card format")}
            value={cardFormatOf(view)}
            disabled={!host || disabled}
            onChange={(pick) => {
              writePlayFormat(pick);
              onChange({ mode, ...cardFormatField(pick) });
            }}
          />
        ) : null}
      </>
    );
  }
  const difficulty = view.settings.difficulty;
  return (
    <div className="lobby__setting">
      <label htmlFor={id}>{t("Co-op against the AI team")}</label>
      {host ? (
        <select
          id={id}
          className="lobby-select"
          data-testid={lobbyTestid.settings}
          value={difficulty}
          disabled={disabled}
          onChange={(event) => {
            const picked = DIFFICULTIES.find((each) => each === event.currentTarget.value);
            if (picked !== undefined) onChange({ difficulty: picked });
          }}
        >
          {DIFFICULTIES.map((each) => (
            <option key={each} value={each}>
              {t(DIFFICULTY_LABEL[each])}
            </option>
          ))}
        </select>
      ) : (
        <output id={id} data-testid={lobbyTestid.settings}>
          {t(DIFFICULTY_LABEL[difficulty])}
        </output>
      )}
    </div>
  );
}

/** R6371000: the lobby's Format pick, the host's `cardFormat` ("all" when absent). */
function cardFormatOf(view: LobbyView): FormatPick {
  return view.settings.format === "duel" ? (view.settings.cardFormat ?? FORMAT_ALL) : FORMAT_ALL;
}

/** What the member has picked here: a deck, a trio, or a random deck with its lean. */
type LocalPick = { deckId: string | null; trioId: string | null; random: boolean; lean: LeanPick | null };

/**
 * The pick the screen starts on: the server's when the member made one, else the defaults, which in
 * co-op and a 2v2 start on the device's last co-op pick (R2094000 as R3730006 amends it; R3731000).
 */
function startingPick(view: LobbyView, data: LobbyData | null): LocalPick {
  const sent = view.yourPick;
  const decks = data?.decks ?? [];
  const lean = sent?.mode === "random" ? (sent.leanSet ?? null) : readPlayLean();
  const fallback = view.settings.format !== "duel" && sent === null ? coopStartingDeck(decks) : firstDeck(decks);
  const deckId = sent?.mode === "bo1" ? sent.deckId : (fallback?.id ?? null);
  const trioId = sent?.mode === "bo3" ? sent.trioId : (firstTrio(data?.trios ?? [])?.id ?? null);
  const random = view.settings.format === "duel" ? view.settings.mode === "random" : sent?.mode === "random" || (sent === null && deckId === null);
  return { deckId, trioId, random, lean };
}

/** The request a local pick sends: the queue's choice in a duel, a co-op room's in co-op and a 2v2 (R3731000). */
function pickBody(view: LobbyView, pick: LocalPick, data: LobbyData | null): ModeChoice | CoopPick | null {
  if (view.settings.format !== "duel") {
    if (pick.random || pick.deckId === null) return pick.lean === null ? { random: true } : { random: true, leanSet: pick.lean };
    return { deckId: pick.deckId };
  }
  const deck = data?.decks.find((each) => each.id === pick.deckId) ?? null;
  const trio = data?.trios.find((each) => each.id === pick.trioId) ?? null;
  // R6371000: a lean outside the lobby's format is left out; the lobby's format itself is the host's setting, not the pick's.
  return choiceOf(view.settings.mode, deck?.id ?? null, trio?.id ?? null, leanInFormat(pick.lean, cardFormatOf(view)));
}

/** A co-op pick, a 2v2's among them, is remembered on the device (R2094000); a duel's is not. */
function remember(body: ModeChoice | CoopPick): void {
  if (!("mode" in body)) rememberCoopPick(body);
}

/** Whether `body` is what the server already holds as the member's pick. */
function samePick(view: LobbyView, body: ModeChoice | CoopPick): boolean {
  const sent = view.yourPick;
  if (sent === null) return false;
  if ("random" in body) return sent.mode === "random" && (sent.leanSet ?? null) === (body.leanSet ?? null);
  if ("deckId" in body && !("mode" in body)) return sent.mode === "bo1" && sent.deckId === body.deckId;
  return JSON.stringify(sent) === JSON.stringify(body);
}

/** R3730001: the member's own deck, trio or random deck, with the validator's verdict, and Ready. */
function YourDeck({
  token,
  view,
  busy,
  run,
  readySlot,
}: {
  token: string;
  view: LobbyView;
  busy: boolean;
  run: (work: () => Promise<unknown>, onRefused?: () => void) => void;
  readySlot: HTMLElement | null;
}): ReactElement {
  const id = useId();
  const [load, retryLoad] = useLobbyData(token);
  const data = load.kind === "ready" ? load.data : null;
  const [pick, setPick] = useState<LocalPick>(() => startingPick(view, data));
  // The defaults settle once the decks arrive, and again when the host's change takes the pick off.
  const settled = useRef<string | null>(null);
  const settleKey = `${data === null ? "-" : "data"}:${JSON.stringify(view.settings)}:${view.yourPick === null ? "none" : "sent"}`;
  useEffect(() => {
    if (settled.current === settleKey) return;
    settled.current = settleKey;
    setPick(startingPick(view, data));
  }, [settleKey, view, data]);

  const mine = view.seats.find((seat) => seat.role === view.you) ?? null;
  const ready = mine?.state === "ready";
  const body = pickBody(view, pick, data);
  const duelMode = view.settings.format === "duel" ? view.settings.mode : null;
  const deck = data?.decks.find((each) => each.id === pick.deckId) ?? null;
  const trio = data?.trios.find((each) => each.id === pick.trioId) ?? null;
  const verdict =
    data === null || pick.random ? null : verdictFor(duelMode ?? "bo1", duelMode === "bo3" ? null : deck, trio, data);

  const send = (next: LocalPick): void => {
    setPick(next);
    const nextBody = pickBody(view, next, data);
    if (nextBody === null) return;
    remember(nextBody);
    run(
      () => pickLobby(view.code, nextBody),
      () => {
        // R5801001: a refused pick is not the one the server holds; the next view settles the picker again.
        settled.current = null;
      },
    );
  };

  const readyButton = (
    <button
      type="button"
      className="button-secondary lobby__ready"
      data-testid={lobbyTestid.ready}
      data-ready={ready ? "true" : "false"}
      aria-pressed={ready}
      disabled={busy || (!ready && body === null)}
      onClick={() => {
        run(async () => {
          if (ready) {
            await readyLobby(view.code, false);
            return;
          }
          if (body === null) return;
          remember(body);
          // A pick shown here that the server does not hold yet is sent first (R3730001).
          if (!samePick(view, body)) await pickLobby(view.code, body);
          await readyLobby(view.code, true);
        });
      }}
    >
      {ready ? t("Not ready") : t("Ready")}
    </button>
  );

  return (
    <div className="lobby__deck">
      <label htmlFor={id}>{t("Your deck")}</label>
      {duelMode === "bo3" ? (
        <select
          id={id}
          className="lobby-select"
          data-testid={lobbyTestid.trioSelect}
          value={pick.trioId ?? ""}
          disabled={busy || data === null}
          onChange={(event) => {
            send({ ...pick, trioId: event.currentTarget.value });
          }}
        >
          {(data?.trios ?? []).map((saved) => (
            <option key={saved.id} value={saved.id}>
              {saved.name}
            </option>
          ))}
        </select>
      ) : duelMode === "random" ? (
        <p className="lobby-note">{t("No deck needed: the server deals both of you one when the game starts.")}</p>
      ) : (
        <select
          id={id}
          className="lobby-select"
          data-testid={lobbyTestid.deckSelect}
          value={pick.random ? RANDOM : (pick.deckId ?? "")}
          disabled={busy || data === null}
          onChange={(event) => {
            const value = event.currentTarget.value;
            send(value === RANDOM ? { ...pick, random: true } : { ...pick, random: false, deckId: value });
          }}
        >
          {view.settings.format === "duel" ? null : <option value={RANDOM}>{t("A random deck")}</option>}
          {(data?.decks ?? []).map((saved: SavedDeck) => (
            <option key={saved.id} value={saved.id}>
              {saved.name}
            </option>
          ))}
        </select>
      )}
      {pick.random ? (
        <LeanSetPicker
          testid={lobbyTestid.lean}
          value={pick.lean}
          format={cardFormatOf(view)}
          disabled={busy}
          onChange={(lean) => {
            writePlayLean(lean);
            send({ ...pick, lean });
          }}
        />
      ) : null}
      {load.kind === "failed" && duelMode !== "random" ? <DecksFailed message={load.message} retry={retryLoad} /> : null}
      <Verdict result={verdict} />
      {readySlot === null ? null : createPortal(readyButton, readySlot)}
    </div>
  );
}

/** #1568: decks that could not be read say why, with Try again, which the alert describes. */
function DecksFailed({ message, retry }: { message: string; retry: () => void }): ReactElement {
  const id = useId();
  return (
    <div className="lobby__failed">
      <p id={id} className="lobby__error" role="alert">
        {t("Your decks could not be loaded: {message}", { message: t(message) })}
      </p>
      <button type="button" className="button-secondary" data-testid={lobbyTestid.decksRetry} aria-describedby={id} onClick={retry}>
        {t("Try again")}
      </button>
    </div>
  );
}

/** R5801000: a friends read that failed says so, with Try again, which the alert describes. */
function FriendsFailed({ message, retry }: { message: string; retry: () => void }): ReactElement {
  const id = useId();
  return (
    <div className="lobby__failed">
      <p id={id} className="lobby__error" role="alert">
        {t("Your friends could not be loaded: {message}", { message: t(message) })}
      </p>
      <button type="button" className="button-secondary" data-testid={lobbyTestid.friendsRetry} aria-describedby={id} onClick={retry}>
        {t("Try again")}
      </button>
    </div>
  );
}

/** R5801000: not read yet, read (a list, possibly empty), or failed with the server's message. */
type FriendsRead =
  | { kind: "loading" }
  | { kind: "ready"; friends: readonly Friend[] }
  | { kind: "failed"; message: string };

/** R3730005: the member's friends, online first, each one Invite away from the empty seat. */
function InviteList({
  code,
  heading,
  run,
}: {
  code: string;
  heading: RefObject<HTMLHeadingElement | null>;
  run: (work: () => Promise<unknown>) => void;
}): ReactElement {
  const [read, setRead] = useState<FriendsRead>({ kind: "loading" });
  const [round, setRound] = useState(0);
  const [sent, setSent] = useState<ReadonlySet<string>>(() => new Set());
  useEffect(() => {
    let canceled = false;
    attempt(() => getFriends()).then(
      (answer) => {
        if (!canceled) setRead({ kind: "ready", friends: answer.friends });
      },
      (cause: unknown) => {
        // R5801000: a list already shown survives a failed re-read; only a first failure is recorded.
        if (!canceled) setRead((before) => (before.kind === "ready" ? before : { kind: "failed", message: messageOf(cause) }));
      },
    );
    return () => {
      canceled = true;
    };
  }, [round]);
  useEffect(() => onFriendsPush(() => {
    setRound((before) => before + 1);
  }), []);
  const order = { online: 0, inMatch: 1, offline: 2 } as const;
  const listed = [...(read.kind === "ready" ? read.friends : [])].sort((a, b) => order[a.status] - order[b.status]);
  return (
    <div className="lobby__invites">
      <h2 className="lobby__subhead" tabIndex={-1} ref={heading}>
        {t("Invite")}
      </h2>
      {read.kind === "loading" ? null : read.kind === "failed" ? (
        <FriendsFailed
          message={read.message}
          retry={() => {
            setRound((before) => before + 1);
          }}
        />
      ) : listed.length === 0 ? (
        <p className="lobby-note">{t("Add friends on Play together to invite them here, or share the code.")}</p>
      ) : (
        <ul className="lobby__friends">
          {listed.map((friend) => (
            <li key={friend.profileId} className="lobby__friend" data-status={friend.status}>
              <span className="lobby__friend-name">{friend.username}</span>
              <span className="lobby__friend-status">{t(STATUS_WORDS[friend.status])}</span>
              {friend.status === "offline" ? null : (
                <button
                  type="button"
                  className="button-secondary"
                  data-testid={lobbyTestid.inviteFriend}
                  disabled={sent.has(friend.profileId)}
                  onClick={() => {
                    run(async () => {
                      await inviteToLobby(code, friend.profileId);
                      setSent((before) => new Set(before).add(friend.profileId));
                    });
                  }}
                >
                  {sent.has(friend.profileId) ? t("Invited") : t("Invite")}
                </button>
              )}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

/** R3730002: the countdown from the moment this screen saw the Start, then the board. */
function Countdown({ view }: { view: LobbyView }): ReactElement {
  const [seenAt] = useState(() => Date.now());
  const [now, setNow] = useState(seenAt);
  const board = boardOf(view);
  const left = Math.max(0, Math.ceil((seenAt + LOBBY_START_COUNTDOWN_SECONDS * MS_PER_SECOND - now) / MS_PER_SECOND));
  useEffect(() => {
    const timer = window.setInterval(() => {
      setNow(Date.now());
    }, LOBBY_COUNTDOWN_TICK_MS);
    return () => {
      window.clearInterval(timer);
    };
  }, []);
  // Replaced, not pushed: a started lobby stays readable to its members, so Back from the board to it
  // would count down and open the board again.
  useEffect(() => {
    if (left === 0 && board !== null) navigate(board, { replace: true, force: true });
  }, [left, board]);
  let countdownText: string;
  if (board === null || left <= 0) {
    countdownText = t("Starting…");
  } else if (left === 1) {
    countdownText = t("The game starts in {seconds} second…", { seconds: formatNumber(left) });
  } else {
    countdownText = t("The game starts in {seconds} seconds…", { seconds: formatNumber(left) });
  }
  return (
    <p className="lobby__countdown" role="status" data-testid={lobbyTestid.countdown}>
      {countdownText}
    </p>
  );
}

/** R3730006: the classic room under the code, joined at once with a pick for its mode. */
function RoomJoinCard({ token, room }: { token: string; room: RoomView | CoopRoomView }): ReactElement {
  const id = useId();
  const [load, retryLoad] = useLobbyData(token);
  const data = load.kind === "ready" ? load.data : null;
  const [deckId, setDeckId] = useState<string | null>(null);
  const [trioId, setTrioId] = useState<string | null>(null);
  const [lean, setLean] = useState<LeanPick | null>(readPlayLean);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const mode: QueueMode = room.kind === "room" ? room.mode : "bo1";
  // `deckId` is the select's value once touched (RANDOM for a random deal); untouched, the default.
  const decks = data?.decks ?? [];
  const deck =
    deckId === RANDOM ? null : (decks.find((each) => each.id === deckId) ?? (room.kind === "room" ? firstDeck(decks) : coopStartingDeck(decks)));
  const trio = data?.trios.find((each) => each.id === trioId) ?? firstTrio(data?.trios ?? []);
  const random = room.kind === "coopRoom" ? deck === null : mode === "random";
  // R6371000: the room plays its host's format; a lean outside it is left out, and the join sends no format of its own.
  const roomFormat = room.kind === "room" ? (room.format ?? FORMAT_ALL) : FORMAT_ALL;

  const join = (event: FormEvent): void => {
    event.preventDefault();
    setBusy(true);
    setError(null);
    attempt(async () => {
      if (room.kind === "coopRoom") {
        const pick: CoopPick = deck === null ? { random: true, ...(lean === null ? {} : { leanSet: lean }) } : { deckId: deck.id };
        rememberCoopPick(pick);
        const joined = await joinDuosRoom(room.code, pick);
        navigate(paths.duos(joined.matchId), { force: true });
        return;
      }
      const choice = choiceOf(mode, deck?.id ?? null, trio?.id ?? null, leanInFormat(lean, roomFormat));
      // The English sentence is kept and worded when drawn, so a later language switch rewords it.
      if (choice === null) throw new Error("Pick a deck first.");
      const joined = await joinRoom(token, room.code, choice);
      const board = joined.seriesId !== null ? paths.series(joined.seriesId) : joined.matchId !== null ? paths.match(joined.matchId) : paths.play;
      navigate(board, { force: true });
    }).then(
      () => undefined,
      (cause: unknown) => {
        setBusy(false);
        // The English sentence is kept and worded when drawn, so a later language switch rewords it.
        setError(messageOf(cause));
      },
    );
  };

  return (
    <form className="lobby-card lobby-join-card" data-testid={lobbyTestid.joinCard} onSubmit={join}>
      <h2 className="lobby__title">
        {room.kind === "room"
          ? t("{name}'s room · {mode}", { name: room.host.username, mode: t(MODE_LABEL[mode]) })
          : t("{name}'s co-op room · {difficulty}", { name: room.host.username, difficulty: t(DIFFICULTY_LABEL[room.difficulty]) })}
      </h2>
      <p className="lobby-note">{t("This room starts the moment you join it.")}</p>
      {room.kind === "room" && mode === "bo3" ? (
        <>
          <label htmlFor={id}>{t("Your trio")}</label>
          <select id={id} className="lobby-select" data-testid={lobbyTestid.trioSelect} value={trio?.id ?? ""} disabled={busy} onChange={(event) => {
            setTrioId(event.currentTarget.value);
            setError(null);
          }}>
            {(data?.trios ?? []).map((saved) => (
              <option key={saved.id} value={saved.id}>
                {saved.name}
              </option>
            ))}
          </select>
        </>
      ) : room.kind === "room" && mode === "random" ? null : (
        <>
          <label htmlFor={id}>{t("Your deck")}</label>
          <select id={id} className="lobby-select" data-testid={lobbyTestid.deckSelect} value={deck?.id ?? RANDOM} disabled={busy} onChange={(event) => {
            setDeckId(event.currentTarget.value);
            setError(null);
          }}>
            {room.kind === "coopRoom" ? <option value={RANDOM}>{t("A random deck")}</option> : null}
            {(data?.decks ?? []).map((saved) => (
              <option key={saved.id} value={saved.id}>
                {saved.name}
              </option>
            ))}
          </select>
        </>
      )}
      {load.kind === "failed" && !(room.kind === "room" && mode === "random") ? <DecksFailed message={load.message} retry={retryLoad} /> : null}
      {room.kind === "room" && mode === "random" && roomFormat !== FORMAT_ALL ? (
        <FormatPicker testid={lobbyTestid.cardFormat} label={t("Card format")} value={roomFormat} disabled onChange={() => undefined} />
      ) : null}
      {random ? <LeanSetPicker testid={lobbyTestid.lean} value={lean} format={roomFormat} disabled={busy} onChange={(pick) => {
        setLean(pick);
        writePlayLean(pick);
        setError(null);
      }} /> : null}
      {error === null ? null : (
        <p className="lobby__error" role="alert" data-testid={lobbyTestid.error}>
          {t(error)}
        </p>
      )}
      <button type="submit" className="button-primary" data-testid={lobbyTestid.joinRoom} disabled={busy}>
        {t("Join")}
      </button>
    </form>
  );
}

export default LobbyScreen;
