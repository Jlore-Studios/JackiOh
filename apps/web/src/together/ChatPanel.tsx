// A conversation with one friend (#936, B53, B58): the newest page every `CHAT_POLL_MS` while open (a read
// marks it read), earlier pages by cursor (R1384000). R3214000: while the social socket is live there is no
// poll: the newest page is read on a pushed message and when the socket comes up or drops; a hidden tab
// holds that read until it shows (R3205000). Rule 7: `CHAT_MAX_CHARS` and no empty send are UX; what a
// message may say, the rate and the word filter are the server's. A message is drawn as text, never as
// markup. R3221000: a modal sheet (Escape, Back, ✕), focus in the box; R3732002: from the friends drawer or
// page, the Dialog's drawer instead (`drawer`). A new message scrolls into view only for a reader at the
// list's end (#8887); the player's own send always does. R9566000: a message has its id from when it is written
// and every try sends it, so a delivered one whose answer was lost is not sent twice.

import { useCallback, useEffect, useLayoutEffect, useRef, useState, type FormEvent, type ReactElement } from "react";

import { CHAT_MAX_CHARS, CHAT_POLL_MS } from "@jackioh/server-config";

import { TryAgainButton } from "../auth/AccountError.tsx";
import { Dialog } from "../game/Dialog.tsx";
import { pageWake, pollWhileVisible } from "../game/net.ts";
import { formatDateTime, t, useLocale } from "../i18n/i18n.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { navigate } from "../net/navigate.ts";
import { findRoomLinkInText } from "../net/roomLinkShare.ts";
import { getChat, reportMessage, sendChat, type ChatMessage, type PlayerRef } from "../net/social.ts";
import { CHAT_EARLIER_EDGE_PX, CHAT_PIN_TOLERANCE_PX } from "./config.ts";
import { onChatPush, useSocialReads } from "./socialPoll.ts";
import { chatTestid } from "./testids.ts";
import { Named } from "./words.tsx";
import { attempt, messageOf } from "../net/errors.ts";

import "./together.css";

const REPORT_REASONS = ["harassment", "spam", "other"] as const;
type ReportReason = (typeof REPORT_REASONS)[number];

const REPORT_WORDS: Readonly<Record<ReportReason, string>> = {
  harassment: "Harassment or hate",
  spam: "Spam",
  other: "Something else",
};

/** R8893000: the time alone for a message of today by the reader's own calendar, else its date and time. */
function sentAt(iso: string): string {
  const at = Date.parse(iso);
  if (!Number.isFinite(at)) return "";
  // `toDateString` is the local year, month and day.
  const today = new Date(at).toDateString() === new Date().toDateString();
  return formatDateTime(at, today ? { timeStyle: "short" } : { dateStyle: "medium", timeStyle: "short" });
}

/** By time sent, then id, so two reads draw alike. */
function byTime(a: ChatMessage, b: ChatMessage): number {
  const at = Date.parse(a.createdAt) - Date.parse(b.createdAt);
  if (at !== 0 && Number.isFinite(at)) return at;
  return a.id < b.id ? -1 : a.id > b.id ? 1 : 0;
}

/** The messages held so far with a page merged in; a message read twice is kept once, as last read. */
export function mergeMessages(held: readonly ChatMessage[], page: readonly ChatMessage[]): ChatMessage[] {
  const all = new Map<string, ChatMessage>();
  for (const message of held) all.set(message.id, message);
  for (const message of page) all.set(message.id, message);
  return [...all.values()].sort(byTime);
}

/** A send not yet answered (R2120000); `id` is the message's (R9566000). */
type Outgoing = { id: string; body: string } & ({ state: "sending" } | { state: "failed"; error: string });

export function ChatPanel({
  friend,
  onClose,
  onLeave,
  drawer = false,
}: {
  friend: PlayerRef;
  onClose: () => void;
  /** R9097000: closes the panel as a link inside it moves; a page that unmounts with it passes none. */
  onLeave?: () => void;
  /** R3732002: down the right edge, beside the screen over 1024 px (R3728001); a sheet otherwise. */
  drawer?: boolean;
}): ReactElement {
  useLocale();
  const [messages, setMessages] = useState<readonly ChatMessage[]>([]);
  /** A read of the newest page has answered: before one has, no messages is no empty conversation (#1898). */
  const [loaded, setLoaded] = useState(false);
  /** The cursor of the page before the oldest held (R1384000); null when nothing older is left. */
  const [earlier, setEarlier] = useState<string | null>(null);
  const [loadingEarlier, setLoadingEarlier] = useState(false);
  const [draft, setDraft] = useState("");
  const [outgoing, setOutgoing] = useState<readonly Outgoing[]>([]);
  const [error, setError] = useState<string | null>(null);
  /** The newest page's read failed and none has answered since (#1898); a refused send or report is `error`'s. */
  const [readFailure, setReadFailure] = useState<ReadFailure | null>(null);
  const [reporting, setReporting] = useState<string | null>(null);
  const [reason, setReason] = useState<ReportReason>("harassment");
  const [reported, setReported] = useState<ReadonlySet<string>>(() => new Set());
  const list = useRef<HTMLOListElement>(null);
  /** What the latest committed render holds, so a newest-page read judges reach against it (R1384000). */
  const latestHeld = useRef<readonly ChatMessage[]>(messages);
  useEffect(() => {
    latestHeld.current = messages;
  }, [messages]);
  const input = useRef<HTMLInputElement>(null);
  /** #4444: the gap above the oldest message when an earlier page answered. */
  const anchor = useRef<number | null>(null);
  /**
   * #8887: the reader is at the list's end, as of the last scroll. Never measured when a message arrives:
   * by then the new row is in `scrollHeight`, and a reader at the end would measure as scrolled up.
   */
  const pinned = useRef(true);
  /** The poll's read, for Try again to make at once (#1898). */
  const readNow = useRef<() => void>(() => undefined);
  /** Every id this panel sent, so a read tells the player's own messages it knows from the rest (R9566000). */
  const sentIds = useRef(new Set<string>());
  /** Each send waits for the one before, so the server stores them in order (R2120000). */
  const sendQueue = useRef<Promise<void>>(Promise.resolve());
  /** While any send is open, a read takes the friend's messages (R2120000) and those in `sentIds`. */
  const sendsOpen = useRef(0);
  const friendId = friend.profileId;
  const { live } = useSocialReads();
  /** Takes messages a read or an answer brought; one still waiting or failed here was delivered, so its row goes (R9566000). */
  const take = useCallback((page: readonly ChatMessage[], merge = true): void => {
    setMessages((held) => mergeMessages(merge ? held : [], page));
    const ids = new Set(page.map((message) => message.id));
    setOutgoing((sends) => (sends.some((send) => ids.has(send.id)) ? sends.filter((send) => !ids.has(send.id)) : sends));
  }, []);
  const lastLive = useRef<boolean | null>(null);
  /** R3205000: a read the socket asked for while the tab was hidden, made once when it shows. */
  const held = useRef(false);
  /** A hidden tab holds the read until it shows, since a read marks the page read. */
  const readWhenShown = useRef<() => void>(() => undefined);

  useEffect(() => {
    let canceled = false;
    let first = true;
    held.current = false;
    const read = (): void => {
      attempt(() => getChat(friendId)).then(
        (page) => {
          if (canceled) return;
          const wasFirst = first;
          first = false;
          // R1384000: a newest page that does not reach the held messages replaces them, so "Show earlier"
          // carries on under the page instead of under the old messages, which would skip the gap between.
          // Reach is judged on the page as answered, before the R2120000 filter below: a filtered page can
          // look short while the true page is full. The page reaches what is held when nothing is held, when
          // it is short (`nextCursor === null`, so nothing older exists), or when its oldest message is not
          // newer than the newest held one (`byTime`, the conversation's order).
          const heldNow = latestHeld.current;
          const answered = page.messages;
          let reaches = heldNow.length === 0 || page.nextCursor === null || answered.length === 0;
          if (!reaches) {
            const oldest = answered.reduce((a, b) => (byTime(a, b) <= 0 ? a : b));
            const newest = heldNow.reduce((a, b) => (byTime(a, b) >= 0 ? a : b));
            reaches = byTime(oldest, newest) <= 0;
          }
          // R2120000: while a send is open the player's own messages wait for the sends' answers, so a message a
          // read brings back before its send has answered is not drawn beside its pending copy. R9566000: but one
          // whose id this panel sent takes that copy's place, since its own answer may be lost.
          const fresh =
            sendsOpen.current === 0
              ? answered
              : answered.filter((message) => message.from === friendId || sentIds.current.has(message.id));
          if (reaches) {
            take(fresh);
            if (wasFirst) setEarlier(page.nextCursor);
          } else {
            // #8887: the rows being read are gone, so there is no place to keep.
            pinned.current = true;
            take(fresh, false);
            setEarlier(page.nextCursor);
          }
          setLoaded(true);
          setReadFailure(null);
        },
        (cause: unknown) => {
          if (canceled) return;
          // The first failure shown stays until a read answers, so a wait it stated is counted once.
          setReadFailure((shown) => shown ?? readFailureOf(cause));
        },
      );
    };
    readNow.current = read;
    readWhenShown.current = () => {
      if (document.visibilityState === "hidden") held.current = true;
      else read();
    };
    read();
    // R3214000: a message to or from this friend, pushed over the live social socket.
    const stopPushes = onChatPush((from) => {
      if (from === friendId) readWhenShown.current();
    });
    return () => {
      canceled = true;
      stopPushes();
    };
  }, [friendId, take]);

  useEffect(() => {
    // R3214000: the socket came up or dropped, so read what came between.
    if (lastLive.current !== null && lastLive.current !== live) readWhenShown.current();
    lastLive.current = live;
    // R3205000: a hidden tab reads once when it shows; live, only a read it held.
    if (live) {
      return pageWake(() => {
        // `pageWake` also wakes on the network's return, hidden or not.
        if (!held.current || document.visibilityState === "hidden") return;
        held.current = false;
        readNow.current();
      });
    }
    return pollWhileVisible(() => {
      held.current = false;
      readNow.current();
    }, CHAT_POLL_MS);
  }, [friendId, live]);

  const newest = messages.at(-1)?.id ?? null;
  const newestSend = outgoing.at(-1)?.id ?? null;
  // #8887: a layout effect, so no scroll event can measure the taller list before it has scrolled.
  useLayoutEffect(() => {
    const box = list.current;
    if (pinned.current && box !== null) box.scrollTop = box.scrollHeight;
  }, [newest, newestSend]);

  // #4444: an earlier page keeps the oldest message where it was.
  useLayoutEffect(() => {
    const box = list.current;
    if (anchor.current !== null && box !== null) {
      box.scrollTop = box.scrollHeight - anchor.current;
      anchor.current = null;
    }
  }, [messages]);

  const loadEarlier = useCallback((): void => {
    if (earlier === null || loadingEarlier) return;
    setLoadingEarlier(true);
    setError(null);
    attempt(() => getChat(friendId, earlier))
      .then(
        (page) => {
          // #8887: measured now, not when asked: a newest-page read that answered during the load
          // would use the gap up early.
          const box = list.current;
          if (box !== null) anchor.current = box.scrollHeight - box.scrollTop;
          take(page.messages);
          setEarlier(page.nextCursor);
          setError(null);
        },
        (cause: unknown) => {
          setError(messageOf(cause));
        },
      )
      .finally(() => {
        setLoadingEarlier(false);
      });
  }, [friendId, earlier, loadingEarlier, take]);

  const dispatch = (id: string, body: string): void => {
    sendsOpen.current += 1;
    sendQueue.current = sendQueue.current.then(() =>
      attempt(() => sendChat(friendId, body, id)).then(
        (answer) => {
          sendsOpen.current -= 1;
          take([answer.message]);
          // An older server names the message itself.
          setOutgoing((sends) => sends.filter((send) => send.id !== id));
        },
        (cause: unknown) => {
          sendsOpen.current -= 1;
          const error = messageOf(cause);
          setOutgoing((sends) => sends.map((send): Outgoing => (send.id === id ? { id, body, state: "failed", error } : send)));
        },
      ),
    );
  };

  const send = (event: FormEvent<HTMLFormElement>): void => {
    event.preventDefault();
    const body = draft.trim();
    if (body.length === 0) return;
    setError(null);
    const entry: Outgoing = { id: globalThis.crypto.randomUUID(), body, state: "sending" };
    sentIds.current.add(entry.id);
    setOutgoing((sends) => [...sends, entry]);
    setDraft("");
    // #8887: a player's own send shows, wherever they were reading.
    pinned.current = true;
    input.current?.focus({ preventScroll: true });
    dispatch(entry.id, body);
  };

  const retry = (id: string, body: string): void => {
    setOutgoing((sends) => sends.map((send): Outgoing => (send.id === id ? { id, body, state: "sending" } : send)));
    dispatch(id, body);
  };

  const discard = (id: string): void => {
    setOutgoing((sends) => sends.filter((send) => send.id !== id));
  };

  const report = (messageId: string): void => {
    setError(null);
    attempt(() => reportMessage(messageId, reason)).then(
      () => {
        setReported((ids) => new Set(ids).add(messageId));
        setReporting(null);
      },
      (cause: unknown) => {
        setError(messageOf(cause));
      },
    );
  };

  const retryRead = (): void => {
    setReadFailure(null);
    readNow.current();
  };

  // R2127000: Back closes it as ✕ does, and the board's own Escape does not reach the board (Dialog's keys).
  return (
    <Dialog
      role="dialog"
      sheet={!drawer}
      drawer={drawer}
      title={<Named text={t("Chat with {name}")} name={friend.username} />}
      onClose={onClose}
      actions={[]}
      testid={chatTestid.panel}
      data={{ "data-friend-id": friendId }}
      closeTestid={chatTestid.close}
      closeLabel={t("Close the chat")}
      className="chat-panel"
      focus={input}
    >
      <ol
        className="chat-panel__messages"
        ref={list}
        aria-live="polite"
        onScroll={() => {
          const box = list.current;
          if (box === null) return;
          pinned.current = box.scrollHeight - box.scrollTop - box.clientHeight <= CHAT_PIN_TOLERANCE_PX;
          if (box.scrollTop <= CHAT_EARLIER_EDGE_PX) loadEarlier();
        }}
      >
        {earlier !== null ? (
          <li className="chat-panel__earlier">
            <button type="button" className="link-button" data-testid={chatTestid.earlier} disabled={loadingEarlier} onClick={loadEarlier}>
              {loadingEarlier ? t("Loading…") : t("Show earlier messages")}
            </button>
          </li>
        ) : null}
        {loaded && readFailure === null && messages.length === 0 && outgoing.length === 0 ? <li className="chat-panel__empty">{t("No messages yet. Say hello!")}</li> : null}
        {messages.map((message) => {
          const yours = message.from !== friendId;
          // R2094000: the button is built from the parsed link, never from message markup.
          const link = findRoomLinkInText(message.body, window.location.origin);
          return (
            <li
              key={message.id}
              className="chat-message"
              data-testid={chatTestid.message}
              data-message-id={message.id}
              data-from={yours ? "you" : "friend"}
            >
              <p className="chat-message__body">{message.body}</p>
              {link === null ? null : (
                <button
                  type="button"
                  data-testid={chatTestid.join}
                  data-route={link.path}
                  onClick={() => {
                    onLeave?.();
                    navigate(link.path);
                  }}
                >
                  {t("Join")}
                </button>
              )}
              <p className="chat-message__meta">
                <time dateTime={message.createdAt}>{sentAt(message.createdAt)}</time>
                {yours ? null : reported.has(message.id) ? (
                  <span data-testid={chatTestid.reported}> · {t("Reported")}</span>
                ) : reporting === message.id ? (
                  <span className="chat-message__report">
                    {" "}
                    <select
                      data-testid={chatTestid.reportReason}
                      aria-label={t("Why are you reporting this message?")}
                      value={reason}
                      onChange={(event) => {
                        setReason(event.target.value as ReportReason);
                      }}
                    >
                      {REPORT_REASONS.map((option) => (
                        <option key={option} value={option}>
                          {t(REPORT_WORDS[option])}
                        </option>
                      ))}
                    </select>{" "}
                    <button
                      type="button"
                      className="link-button"
                      data-testid={chatTestid.reportSend}
                      onClick={() => {
                        report(message.id);
                      }}
                    >
                      {t("Send report")}
                    </button>{" "}
                    <button
                      type="button"
                      className="link-button"
                      onClick={() => {
                        setReporting(null);
                      }}
                    >
                      {t("Cancel")}
                    </button>
                  </span>
                ) : (
                  <>
                    {" · "}
                    <button
                      type="button"
                      className="link-button"
                      data-testid={chatTestid.report}
                      onClick={() => {
                        setReporting(message.id);
                      }}
                    >
                      {t("Report")}
                    </button>
                  </>
                )}
              </p>
            </li>
          );
        })}
        {outgoing.map((send) => (
          <li key={send.id} className="chat-message" data-testid={chatTestid.pending} data-from="you" data-state={send.state}>
            <p className="chat-message__body">{send.body}</p>
            {send.state === "sending" ? (
              <p className="chat-message__meta">{t("Sending…")}</p>
            ) : (
              <p className="chat-message__meta">
                {t(send.error)}
                {" · "}
                <button
                  type="button"
                  className="link-button"
                  data-testid={chatTestid.pendingRetry}
                  onClick={() => {
                    retry(send.id, send.body);
                  }}
                >
                  {t("Try again")}
                </button>
                {" · "}
                <button
                  type="button"
                  className="link-button"
                  data-testid={chatTestid.pendingDiscard}
                  onClick={() => {
                    discard(send.id);
                  }}
                >
                  {t("Discard")}
                </button>
              </p>
            )}
          </li>
        ))}
      </ol>

      {readFailure === null ? null : (
        <p className="notice chat-panel__error" data-testid={chatTestid.readError} role="alert">
          {t(readFailure.message)}{" "}
          <TryAgainButton retryAfterMs={readFailure.retryAfterMs} onRetry={retryRead} testId={chatTestid.retry} className="link-button" />
        </p>
      )}

      {error === null ? null : (
        <p className="notice chat-panel__error" data-testid={chatTestid.error} role="alert">
          {t(error)}
        </p>
      )}

      <form className="chat-panel__compose" onSubmit={send}>
        <input
          ref={input}
          data-testid={chatTestid.input}
          value={draft}
          maxLength={CHAT_MAX_CHARS}
          autoComplete="off"
          aria-label={t("Message")}
          placeholder={t("Write a message")}
          onChange={(event) => {
            setDraft(event.target.value);
          }}
        />
        <button type="submit" className="button-primary" data-testid={chatTestid.send} disabled={draft.trim().length === 0}>
          {t("Send")}
        </button>
      </form>
    </Dialog>
  );
}
