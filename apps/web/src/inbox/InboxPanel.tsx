// The inbox's panel (R3729002): everything waiting on the player in one list, each row with its answer inline.
// A live challenge (Accept, Decline; Open in lobby when there is no deck to join with) shows its time left,
// ticking; a lobby invite (Join, Dismiss); a daily game on the player's move (Play); a daily challenge (Open,
// which leads to the Daily screen where accepting asks for a deck; Decline); a friend request (Accept, Decline);
// a replay a friend shared (Watch). The order and the lists are `order.ts`'s and `store.ts`'s.
//
// Rule 7: the panel sends intent and shows what the server answered. Whether a challenge can be joined, a request
// accepted or a deck played is the server's, and every refusal is shown in its words, in the panel's one alert.
// Opening the panel reads the lists again; any answer reads them and the social read again. Opening it also marks
// the shared replays it lists as seen, so the bell stops counting them.
// R4039001: under what waits ("Waiting on you") is what happened ("Recent", `RecentSection.tsx`): the notification
// feed the server keeps, which opening the panel marks read.

import { useEffect, useState, type ReactElement, type ReactNode } from "react";

import { TryAgainButton } from "../auth/AccountError.tsx";
import Username from "../auth/Username.tsx";
import { isUrgent, moveLine, perMoveRowText } from "../daily/order.ts";
import { EmptyState } from "../empty/EmptyState.tsx";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { Dialog } from "../game/Dialog.tsx";
import { FormatBadge } from "../game/FormatPicker.tsx";
import { formatList, t, useLocale } from "../i18n/i18n.ts";
import { declineDailyChallenge } from "../net/daily.ts";
import { attempt, messageOf } from "../net/errors.ts";
import { getDecks, joinRoom } from "../net/api.ts";
import { readFailureOf, withSession, type ReadFailure } from "../net/gate.ts";
import { leaveFirst, navigate, paths, rushBattlePath } from "../net/navigate.ts";
import { lobbyLinkPath } from "../net/roomLink.ts";
import { acceptFriendRequest, acceptRushChallenge, declineChallenge, declineFriendRequest, declineRushChallenge } from "../net/social.ts";
import { followInApp } from "../routes/nav.tsx";
import { gameAfterJoin, rememberedChoice, type SavedPicks } from "../together/challengeAnswer.ts";
import { rememberChallengeChoice } from "../together/challengeChoice.ts";
import { notificationAnswered, reloadSocial } from "../together/socialPoll.ts";
import { sharedWithMePath } from "../together/anchors.ts";
import { MODE_WORDS, Named } from "../together/words.tsx";
import { AutomatedBadge } from "../bots/AutomatedBadge.tsx";
import { useEngineReady } from "../wasm/useEngineReady.ts";
import { dropInvite } from "./invites.ts";
import { challengeLeftText, type InboxItem } from "./order.ts";
import { RecentSection } from "./RecentSection.tsx";
import { markSeen, refreshInbox, type InboxSource } from "./store.ts";
import { inboxTestid } from "./testids.ts";

import "../auth/tavern.css";
import "../routes/lobby.css";
import "../together/together.css";
import "./inbox.css";

type Item<K extends InboxItem["kind"]> = Extract<InboxItem, { kind: K }>;

function including(keys: ReadonlySet<string>, key: string): ReadonlySet<string> {
  const next = new Set(keys);
  next.add(key);
  return next;
}

type Answering = {
  /** The key of the row whose answer is out, if any: every row waits on it. */
  busy: string | null;
  /** The key of the row the server refused, whose Open in lobby shows. */
  refused: string | null;
  answer: (key: string, work: () => Promise<unknown>) => void;
  onClose: () => void;
};

function Row({ item, children }: { item: InboxItem; children: ReactNode }): ReactElement {
  return (
    <li className="together-row inbox-row" data-testid={inboxTestid.item} data-kind={item.kind} data-key={item.key}>
      {children}
    </li>
  );
}

function ChallengeRow({
  item,
  now,
  saved,
  decksFailure,
  onRetryDecks,
  panel,
}: {
  item: Item<"challenge">;
  now: number;
  saved: SavedPicks | "failed" | null;
  /** Why the decks would not read, while `saved` is `"failed"`. */
  decksFailure: ReadFailure | null;
  onRetryDecks: () => void;
  panel: Answering;
}): ReactElement {
  const { challenge } = item;
  const { busy, refused, answer, onClose } = panel;
  const choice = rememberedChoice(challenge.mode, saved === "failed" ? null : saved);
  const waiting = busy !== null;
  // Nothing to join with (no deck or trio saved, or the decks would not read), or the join was refused: the room's lobby.
  const lobby = refused === item.key || (challenge.mode !== "random" && saved !== null && choice === null);
  return (
    <Row item={item}>
      <span className="inbox-row__text">
        <span>
          <Named text={t("{name} challenges you to {mode}.", { mode: t(MODE_WORDS[challenge.mode]) })} name={challenge.from.username} />
          {/* R7862008: a challenge one of the friend's bot tokens made. */}
          <AutomatedBadge automated={challenge.fromBot !== undefined} owner={challenge.fromBot?.ownerUsername} />
        </span>
        {Number.isFinite(item.expiresAt) ? (
          <span className="inbox-row__meta" data-testid={inboxTestid.left}>
            {challengeLeftText(item.expiresAt - now)}
          </span>
        ) : null}
        {challenge.mode !== "random" && saved === null ? <span className="inbox-row__meta">{t("Loading your decks…")}</span> : null}
        {challenge.mode !== "random" && saved === "failed" && decksFailure !== null ? (
          <span className="inbox-row__meta" data-testid={inboxTestid.decksFailed} role="alert">
            {t("Your decks could not be loaded: {message}", { message: t(decksFailure.message) })}
          </span>
        ) : null}
      </span>
      <span className="together-row__actions">
        {choice === null ? null : (
          <button
            type="button"
            className="button-primary"
            data-testid={inboxTestid.accept}
            disabled={waiting}
            aria-busy={busy === item.key}
            onClick={() => {
              // R1754000: unsaved work may hold the join; until the player goes, the row stays.
              leaveFirst(() => {
                answer(item.key, async () => {
                  const joined = await withSession((token) => joinRoom(token, challenge.roomCode, choice));
                  rememberChallengeChoice(choice, false);
                  onClose();
                  // The player let any unsaved work go before the join (`leaveFirst`).
                  navigate(gameAfterJoin(joined), { force: true });
                });
              });
            }}
          >
            {t("Accept")}
          </button>
        )}
        {challenge.mode !== "random" && saved === "failed" && decksFailure !== null ? (
          <TryAgainButton retryAfterMs={decksFailure.retryAfterMs} onRetry={onRetryDecks} testId={inboxTestid.decksRetry} />
        ) : null}
        {lobby ? (
          <button
            type="button"
            data-testid={inboxTestid.lobby}
            data-route={lobbyLinkPath(challenge.roomCode)}
            disabled={waiting}
            onClick={() => {
              // R3730006: the room's lobby screen joins it with a pick; a guarded page may hold the move.
              if (navigate(lobbyLinkPath(challenge.roomCode))) onClose();
            }}
          >
            {t("Open in lobby")}
          </button>
        ) : null}
        <button
          type="button"
          data-testid={inboxTestid.decline}
          disabled={waiting}
          aria-busy={busy === item.key}
          onClick={() => {
            answer(item.key, () => declineChallenge(challenge.challengeId));
          }}
        >
          {t("Decline")}
        </button>
      </span>
    </Row>
  );
}

/** R8361002: no room and no deck, so Accept goes straight to the battle. */
function RushChallengeRow({ item, now, panel }: { item: Item<"rushChallenge">; now: number; panel: Answering }): ReactElement {
  const { challenge } = item;
  const { busy, answer, onClose } = panel;
  return (
    <Row item={item}>
      <span className="inbox-row__text">
        <Named text={t("{name} challenges you to a Rush battle.")} name={challenge.from.username} />
        {Number.isFinite(item.expiresAt) ? (
          <span className="inbox-row__meta" data-testid={inboxTestid.left}>
            {challengeLeftText(item.expiresAt - now)}
          </span>
        ) : null}
      </span>
      <span className="together-row__actions">
        <button
          type="button"
          className="button-primary"
          data-testid={inboxTestid.accept}
          disabled={busy !== null}
          aria-busy={busy === item.key}
          onClick={() => {
            leaveFirst(() => {
              answer(item.key, async () => {
                const { battleId } = await acceptRushChallenge(challenge.challengeId);
                onClose();
                navigate(rushBattlePath(battleId), { force: true });
              });
            });
          }}
        >
          {t("Accept")}
        </button>
        <button
          type="button"
          data-testid={inboxTestid.decline}
          disabled={busy !== null}
          onClick={() => {
            answer(item.key, () => declineRushChallenge(challenge.challengeId));
          }}
        >
          {t("Decline")}
        </button>
      </span>
    </Row>
  );
}

function InviteRow({ item, onClose }: { item: Item<"invite">; onClose: () => void }): ReactElement {
  const { invite } = item;
  const sentence =
    invite.format === "coop"
      ? t("{name} invites you to a co-op lobby")
      : invite.format === "2v2"
        ? t("{name} invites you to a 2v2 lobby")
        : t("{name} invites you to a 1v1 lobby");
  return (
    <Row item={item}>
      <span className="inbox-row__text">
        <span>
          <Named text={sentence} name={invite.from.username} />
        </span>
      </span>
      <span className="together-row__actions">
        <button
          type="button"
          className="button-primary"
          data-testid={inboxTestid.join}
          onClick={() => {
            // The lobby's own screen enters it; a guarded page may hold the move, and the invite stays until it goes.
            if (navigate(paths.lobby(invite.code))) {
              dropInvite(invite.code);
              onClose();
            }
          }}
        >
          {t("Join")}
        </button>
        <button
          type="button"
          data-testid={inboxTestid.dismiss}
          onClick={() => {
            dropInvite(invite.code);
          }}
        >
          {t("Dismiss")}
        </button>
      </span>
    </Row>
  );
}

function DailyMoveRow({ item, now, onClose }: { item: Item<"dailyMove">; now: number; onClose: () => void }): ReactElement {
  const { game } = item;
  // A time left is worked out by the engine (`dailyConstants`); a screen that opens before it is in says only whose move it is.
  const engineReady = useEngineReady();
  const left = game.deadline === null ? null : game.deadline - now;
  const href = paths.dailyGame(game.matchId);
  return (
    <Row item={item}>
      <span className="inbox-row__text">
        <span>
          <Username name={game.opponent.username} />
        </span>
        <span className="inbox-row__meta" data-urgent={engineReady && left !== null && isUrgent(left) ? "true" : "false"}>
          {engineReady && left !== null ? moveLine(true, left) : t("Your move")}
        </span>
      </span>
      <span className="together-row__actions">
        <a
          href={href}
          className="button-primary"
          data-testid={inboxTestid.play}
          onClick={(event) => {
            onClose();
            followInApp(href)(event);
          }}
        >
          {t("Play")}
        </a>
      </span>
    </Row>
  );
}

function DailyChallengeRow({ item, panel }: { item: Item<"dailyChallenge">; panel: Answering }): ReactElement {
  const { invite } = item;
  const { busy, answer, onClose } = panel;
  return (
    <Row item={item}>
      <span className="inbox-row__text">
        <span>
          <Named text={t("{name} challenged you")} name={invite.from.username} />
        </span>
        <span className="inbox-row__meta">
          {`${t(MODE_WORDS[invite.mode])} · ${perMoveRowText(invite.perMoveDays)}`}{" "}
          <FormatBadge format={invite.format} testid={inboxTestid.format} />
        </span>
      </span>
      <span className="together-row__actions">
        {/* Accepting asks for a deck, so it happens on the Daily screen (its Accept dialog). */}
        <a
          href={paths.daily}
          className="button-primary"
          data-testid={inboxTestid.open}
          onClick={(event) => {
            onClose();
            followInApp(paths.daily)(event);
          }}
        >
          {t("Open")}
        </a>
        <button
          type="button"
          data-testid={inboxTestid.decline}
          disabled={busy !== null}
          aria-busy={busy === item.key}
          onClick={() => {
            answer(item.key, () => declineDailyChallenge(invite.id).then(() => { notificationAnswered("dailyChallenge", invite.id); }));
          }}
        >
          {t("Decline")}
        </button>
      </span>
    </Row>
  );
}

function RequestRow({ item, panel }: { item: Item<"request">; panel: Answering }): ReactElement {
  const { request } = item;
  const { busy, answer } = panel;
  return (
    <Row item={item}>
      <span className="inbox-row__text">
        <span>
          <Named text={t("{name} wants to be friends")} name={request.from.username} />
        </span>
      </span>
      <span className="together-row__actions">
        <button
          type="button"
          className="button-primary"
          data-testid={inboxTestid.accept}
          disabled={busy !== null}
          aria-busy={busy === item.key}
          onClick={() => {
            answer(item.key, () => acceptFriendRequest(request.requestId).then(() => { notificationAnswered("friendRequest", request.requestId); }));
          }}
        >
          {t("Accept")}
        </button>
        <button
          type="button"
          data-testid={inboxTestid.decline}
          disabled={busy !== null}
          onClick={() => {
            answer(item.key, () => declineFriendRequest(request.requestId).then(() => { notificationAnswered("friendRequest", request.requestId); }));
          }}
        >
          {t("Decline")}
        </button>
      </span>
    </Row>
  );
}

function ReplayRow({ item, onClose }: { item: Item<"replay">; onClose: () => void }): ReactElement {
  const { replay } = item;
  return (
    <Row item={item}>
      <span className="inbox-row__text">
        <span>
          <Named text={t("Shared by {name}")} name={replay.sharer.username} />
        </span>
      </span>
      <span className="together-row__actions">
        <button
          type="button"
          className="button-primary"
          data-testid={inboxTestid.watch}
          onClick={() => {
            onClose();
            navigate(sharedWithMePath(replay.matchId));
          }}
        >
          {t("Watch")}
        </button>
      </span>
    </Row>
  );
}

export type InboxPanelProps = {
  id: string;
  items: readonly InboxItem[];
  now: number;
  /** R5857000: a list still on its first read, and the lists never answered whose read failed (`inboxStatus`). */
  status: { checking: boolean; unchecked: readonly InboxSource[] };
  onClose: () => void;
};

function sourceWords(source: InboxSource): string {
  switch (source) {
    case "daily":
      return t("your daily games");
    case "friends":
      return t("your friend requests");
    case "shared":
      return t("your shared replays");
  }
}

/** R5857000: the lists the inbox could not check, named in one sentence, with Try again (R7364000). */
function UncheckedNotice({ unchecked }: { unchecked: readonly InboxSource[] }): ReactElement {
  const lists = formatList(unchecked.map(sourceWords));
  return (
    <LoadFailed
      compact
      alert
      what={t("Could not check {lists}.", { lists })}
      testId={inboxTestid.unchecked}
      retryTestId={inboxTestid.retry}
      onRetry={() => {
        void refreshInbox(true);
      }}
    />
  );
}

export function InboxPanel({ id, items, now, status, onClose }: InboxPanelProps): ReactElement {
  useLocale();
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [refused, setRefused] = useState<string | null>(null);
  /** Rows answered here: gone before the next read says so. */
  const [gone, setGone] = useState<ReadonlySet<string>>(() => new Set());
  /** The player's decks and trios, read once a Best of 1 or Conquest challenge is listed; null until read. */
  const [saved, setSaved] = useState<SavedPicks | "failed" | null>(null);
  /** Why the decks would not read, with any rate-limit wait: the rows' notice while `saved` is `"failed"`. */
  const [decksFailure, setDecksFailure] = useState<ReadFailure | null>(null);

  const shown = items.filter((item) => !gone.has(item.key));
  const needsDecks = shown.some((item) => item.kind === "challenge" && item.challenge.mode !== "random");
  const replayKeys = shown.filter((item) => item.kind === "replay").map((item) => item.key);
  const seen = replayKeys.join("\n");

  useEffect(() => {
    void refreshInbox(true);
  }, []);

  useEffect(() => {
    markSeen(seen === "" ? [] : seen.split("\n"));
  }, [seen]);

  useEffect(() => {
    if (!needsDecks || saved !== null) return undefined;
    let canceled = false;
    withSession(getDecks).then(
      (answer) => {
        if (!canceled) setSaved({ decks: answer.decks, trios: answer.trios });
      },
      (cause: unknown) => {
        if (canceled) return;
        setDecksFailure(readFailureOf(cause));
        setSaved("failed");
      },
    );
    return () => {
      canceled = true;
    };
  }, [needsDecks, saved]);

  /** R3729002: Try again on a challenge row reads the decks once more (the effect above re-fires on null); the lists' own retry is `UncheckedNotice`'s. */
  const retryDecks = (): void => {
    setSaved(null);
    setDecksFailure(null);
  };

  const answer = (key: string, work: () => Promise<unknown>): void => {
    if (busy !== null) return;
    setBusy(key);
    setError(null);
    setRefused(null);
    attempt(work)
      .then(
        () => {
          setGone((keys) => including(keys, key));
        },
        (cause: unknown) => {
          setError(messageOf(cause));
          setRefused(key);
        },
      )
      .finally(() => {
        setBusy(null);
        void refreshInbox(true);
        reloadSocial();
      });
  };

  const panel: Answering = { busy, refused, answer, onClose };

  return (
    <Dialog role="dialog" sheet id={id} title={t("Inbox")} onClose={onClose} actions={[]} testid={inboxTestid.panel} closeTestid={inboxTestid.close} className="inbox-panel">
      {error === null ? null : (
        <p className="notice" data-testid={inboxTestid.error} role="alert">
          {t(error)}
        </p>
      )}
      <h3 className="inbox-panel__heading">{t("Waiting on you")}</h3>
      {status.unchecked.length === 0 ? null : <UncheckedNotice unchecked={status.unchecked} />}
      {status.checking ? (
        <p className="inbox-recent__empty" data-testid={inboxTestid.checking} role="status">
          {t("Checking…")}
        </p>
      ) : null}
      {shown.length === 0 ? (
        // R5857000: nothing is waiting only once every list has answered.
        status.checking || status.unchecked.length > 0 ? null : <EmptyState text={t("Nothing is waiting for you.")} testId={inboxTestid.empty} />
      ) : (
        <ul className="together-list">
          {shown.map((item) => {
            switch (item.kind) {
              case "challenge":
                return <ChallengeRow key={item.key} item={item} now={now} saved={saved} decksFailure={decksFailure} onRetryDecks={retryDecks} panel={panel} />;
              case "rushChallenge":
                return <RushChallengeRow key={item.key} item={item} now={now} panel={panel} />;
              case "invite":
                return <InviteRow key={item.key} item={item} onClose={onClose} />;
              case "dailyMove":
                return <DailyMoveRow key={item.key} item={item} now={now} onClose={onClose} />;
              case "dailyChallenge":
                return <DailyChallengeRow key={item.key} item={item} panel={panel} />;
              case "request":
                return <RequestRow key={item.key} item={item} panel={panel} />;
              case "replay":
                return <ReplayRow key={item.key} item={item} onClose={onClose} />;
            }
          })}
        </ul>
      )}
      <h3 className="inbox-panel__heading">{t("Recent")}</h3>
      <RecentSection now={now} onClose={onClose} />
    </Dialog>
  );
}
