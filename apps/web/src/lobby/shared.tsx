// What every kind of private lobby shares: reading one and keeping it read, its code and link, its invites and the
// way in by code. `/lobby/:code` (`LobbyScreen.tsx`) and Battlegrounds' (`battlegrounds/CustomLobby.tsx`) draw the rest.
// Rule 7: who may enter, sit or be invited is the server's.

import { useCallback, useEffect, useId, useRef, useState, type FormEvent, type ReactElement, type RefObject } from "react";

import { ROOM_CODE_FORMAT, ROOM_CODE_LENGTH } from "@jackioh/server-config";
import { canonicalCode } from "@jackioh/shared";

import { LoadFailed } from "../failed/LoadFailed.tsx";
import { t, type Params } from "../i18n/i18n.ts";
import { ApiRequestError } from "../net/api.ts";
import { attempt, isAbort, messageOf } from "../net/errors.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { navigate } from "../net/navigate.ts";
import { sendRoomLink } from "../net/roomLinkShare.ts";
import { getFriends } from "../net/social.ts";
import { steadyInterval } from "../net/steadyInterval.ts";
import { FRIENDS_POLL_MS } from "../together/config.ts";
import { usePolled } from "../together/session.ts";
import { onFriendsPush, useSocialPoll } from "../together/socialPoll.ts";
import { STATUS_WORDS } from "../together/words.tsx";
import { LOBBY_POLL_MS } from "./config.ts";
import { lobbyTestid } from "./testids.ts";
import "./lobby.css";

/** Unit conversion, not configuration. */
const MS_PER_SECOND = 1000;

/** What a lobby's screen knows of it. */
export type LobbyReading<T> =
  | { kind: "loading" }
  | { kind: "ready"; value: T }
  | { kind: "closed" }
  | { kind: "failed"; failure: ReadFailure };

/** Where a kind of lobby is read, pushed and says when it closes. Constant: one for each kind. */
export type LobbySource<T> = {
  read: (code: string) => Promise<T>;
  onPush: (listener: (code: string) => void) => () => void;
  expiresAt: (value: T) => number | null;
};

/** Read again on `reload`, a push, a poll and its expiry. */
export function useLobbyRead<T>(code: string, source: LobbySource<T>): [LobbyReading<T>, () => void] {
  const [read, setRead] = useState<LobbyReading<T>>({ kind: "loading" });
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
    attempt(() => source.read(code)).then(
      (value) => {
        if (!canceled) setRead({ kind: "ready", value });
      },
      (cause: unknown) => {
        if (canceled) return;
        // R4021000: a non-404 re-read keeps a lobby already shown and schedules one retry.
        if (cause instanceof ApiRequestError && cause.status === 404) setRead({ kind: "closed" });
        else if (readRef.current.kind === "ready") setRetry((n) => n + 1);
        else setRead({ kind: "failed", failure: readFailureOf(cause) });
      },
    );
    return () => {
      canceled = true;
    };
  }, [code, round, source]);
  useEffect(
    () =>
      source.onPush((pushed) => {
        if (pushed === code) reload();
      }),
    [code, reload, source],
  );
  // R3730000: the server pushes only to a socket it holds when it writes, so whenever the socket comes up or
  // drops the lobby reads once, as the open chat does (R3214000).
  const lastLive = useRef<boolean | null>(null);
  useEffect(() => {
    if (lastLive.current !== null && lastLive.current !== social.live) reload();
    lastLive.current = social.live;
  }, [social.live, reload]);
  // Socket down: read at the lobby's pace, hidden tab or not (R3205000), so a Start (R3730002) reaches the board.
  // R8986000: on a worker's ticks, which hiding the tab does not slow; a closed lobby has nothing left to say.
  const closed = read.kind === "closed";
  useEffect(() => {
    if (social.live || closed) return undefined;
    return steadyInterval(reload, LOBBY_POLL_MS);
  }, [social.live, closed, reload]);
  // R4021000: retry a failed re-read once at the lobby's pace even while the socket is live.
  useEffect(() => {
    if (retry === 0) return undefined;
    const timer = window.setTimeout(reload, LOBBY_POLL_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [retry, reload]);
  // R3730004: an idle lobby closes at its expiry, so the screen reads it then.
  const expiresAt = read.kind === "ready" ? source.expiresAt(read.value) : null;
  useEffect(() => {
    if (expiresAt === null) return undefined;
    const timer = window.setTimeout(reload, Math.max(0, expiresAt - Date.now()) + MS_PER_SECOND);
    return () => {
      window.clearTimeout(timer);
    };
  }, [expiresAt, reload]);
  return [read, reload];
}

/** The note a refused or impossible code copy leaves, in the player's words. Raw, as the link's
 * errors are: the note below looks it up, so a later language switch re-reads it (#6465). */
const CODE_COPY_FAILED = "Copying the code didn't work. Copy it by hand.";

/** The lobby's code, and Copy for it and for its link. */
export function LobbyCode({ code, url }: { code: string; url: string }): ReactElement {
  const [copied, setCopied] = useState<"code" | "shared" | "copied" | null>(null);
  const [copyLinkError, setCopyLinkError] = useState<string | null>(null);
  const codeRef = useRef<HTMLElement | null>(null);
  /** The visible code is the fallback field: select it so it can be copied by hand. */
  const selectCode = useCallback((): void => {
    const node = codeRef.current;
    if (node === null) return;
    const range = document.createRange();
    range.selectNodeContents(node);
    const selection = window.getSelection();
    selection?.removeAllRanges();
    selection?.addRange(range);
  }, []);
  return (
    <div className="lobby__code">
      <span className="lobby__code-label">{t("Code")}</span>
      <code ref={codeRef} data-testid={lobbyTestid.code}>{code}</code>
      <button
        type="button"
        className="button-secondary"
        data-testid={lobbyTestid.copyCode}
        onClick={() => {
          // As the deck editors' always-visible field is theirs: with no clipboard API the visible code
          // is selected and the same worded note is left, unless the link's error is already showing.
          const clipboard = typeof navigator === "undefined" ? undefined : navigator.clipboard;
          if (clipboard === undefined || typeof clipboard.writeText !== "function") {
            selectCode();
            setCopyLinkError((before) => before ?? CODE_COPY_FAILED);
            return;
          }
          void attempt(() => clipboard.writeText(code)).then(
            () => {
              // #8814: the note draws the link's error first, so an earlier one would hide Copied.
              setCopyLinkError(null);
              setCopied("code");
            },
            () => {
              // A refused Copy says so in the player's words, unless the link's error is already
              // showing: the first error is not hidden. Functional, as the refusal resolves after the
              // click and a link error may have appeared in between.
              setCopyLinkError((before) => before ?? CODE_COPY_FAILED);
            },
          );
        }}
      >
        {t("Copy")}
      </button>
      <button
        type="button"
        className="button-secondary"
        data-testid={lobbyTestid.copyLink}
        onClick={() => {
          void attempt(() => sendRoomLink(url)).then(
            (result) => {
              setCopyLinkError(null);
              setCopied(result);
            },
            (cause: unknown) => {
              // A dismissed share sheet is the viewer's answer, not a failure.
              if (isAbort(cause)) return;
              setCopied(null);
              setCopyLinkError(messageOf(cause));
            },
          );
        }}
      >
        {t("Copy link")}
      </button>
      {copyLinkError !== null ? (
        <span className="lobby-note" role="status" data-testid={lobbyTestid.copyNote}>
          {t(copyLinkError)}
        </span>
      ) : copied === null ? null : (
        <span className="lobby-note" role="status">
          {copied === "shared" ? t("Link shared.") : t("Copied.")}
        </span>
      )}
    </div>
  );
}

/**
 * R3730005: the member's friends, online first, each one Invite away from the empty seat. R8891000: read
 * again every `FRIENDS_POLL_MS`, no status being pushed. R5801000: a list already shown survives a failed
 * re-read. No kept answer starts it (`cachedFriends`): its statuses would be old.
 * R9417000: "Invited" lasts until the friend is seen in a seat, and no invite goes while a request is out.
 */
export function InviteList({
  code,
  seated,
  busy,
  heading,
  run,
  invite,
}: {
  code: string;
  seated: readonly string[];
  busy: boolean;
  heading: RefObject<HTMLHeadingElement | null>;
  run: (work: () => Promise<unknown>) => void;
  invite: (code: string, profileId: string) => Promise<void>;
}): ReactElement {
  const [read, reload] = usePolled(getFriends, FRIENDS_POLL_MS);
  const [sent, setSent] = useState<ReadonlySet<string>>(() => new Set());
  useEffect(() => onFriendsPush(reload), [reload]);
  // Whoever is in both, not whoever has just sat: a friend can sit before their invite's answer arrives.
  if (seated.some((id) => sent.has(id))) setSent((before) => new Set([...before].filter((id) => !seated.includes(id))));
  const order = { online: 0, inMatch: 1, offline: 2 } as const;
  const listed = [...(read.kind === "ready" ? read.value.friends : [])].sort((a, b) => order[a.status] - order[b.status]);
  return (
    <div className="lobby__invites">
      <h2 className="lobby__subhead" tabIndex={-1} ref={heading}>
        {t("Invite")}
      </h2>
      {read.kind === "loading" ? null : read.kind === "failed" ? (
        <LoadFailed
          compact
          what={t("Your friends didn't load.")}
          failure={read}
          retryTestId={lobbyTestid.friendsRetry}
          onRetry={reload}
        />
      ) : listed.length === 0 ? (
        <p className="lobby-note">{t("Add friends on the Friends page to invite them here, or share the code.")}</p>
      ) : (
        <ul className="lobby__friends">
          {listed.map((friend) => (
            <li key={friend.profileId} className="lobby__friend" data-status={friend.status}>
              <span className="lobby__friend-name">{friend.username}</span>
              <span className="lobby__friend-status">{t(STATUS_WORDS[friend.status])}</span>
              {friend.status === "offline" || seated.includes(friend.profileId) ? null : (
                <button
                  type="button"
                  className="button-secondary"
                  data-testid={lobbyTestid.inviteFriend}
                  disabled={busy || sent.has(friend.profileId)}
                  onClick={() => {
                    run(async () => {
                      await invite(code, friend.profileId);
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

/** A panel's one alert (R3730006): an English sentence and what fills it. */
export type PanelError = { key: string; params?: Params };

/** `to` is the lobby's path for a code; `onError` hears of a bad code, and null once it is typed over. */
export function JoinByCode({ to, onError }: { to: (code: string) => string; onError: (error: PanelError | null) => void }): ReactElement {
  const joinId = useId();
  const [code, setCode] = useState("");

  const join = (event: FormEvent): void => {
    event.preventDefault();
    const canonical = canonicalCode(code, ROOM_CODE_FORMAT);
    if (canonical === null) {
      onError({ key: "A code is {length} letters and digits.", params: { length: String(ROOM_CODE_LENGTH) } });
      return;
    }
    navigate(to(canonical));
  };

  return (
    <form className="lobby-panel__join" data-testid={lobbyTestid.joinForm} onSubmit={join}>
      <label htmlFor={joinId}>{t("Join by code")}</label>
      <div className="lobby-panel__row">
        <input
          id={joinId}
          data-testid={lobbyTestid.joinInput}
          value={code}
          autoComplete="off"
          spellCheck={false}
          placeholder={t("Code")}
          onChange={(event) => {
            setCode(event.target.value);
            onError(null);
          }}
        />
        <button type="submit" className="button-secondary" data-testid={lobbyTestid.joinSubmit} disabled={code.trim() === ""}>
          {t("Join")}
        </button>
      </div>
    </form>
  );
}
