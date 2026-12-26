// The Friends page's tabs but its first (R3732002): Requests, Recently played (R3732000), Blocked and Shared
// with me. Each draws the server's answer; nothing here is a rule (rule 7), and every refusal is in the
// server's words.

import { useEffect, useLayoutEffect, useRef, useState, type ReactElement } from "react";

import Username from "../auth/Username.tsx";
import { EmptyState } from "../empty/EmptyState.tsx";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { formatDateTime, t, useLocale } from "../i18n/i18n.ts";
import { attempt, messageOf } from "../net/errors.ts";
import {
  acceptFriendRequest,
  cancelChallenge,
  cancelRushChallenge,
  cancelFriendRequest,
  declineFriendRequest,
  getRecentOpponents,
  cachedSharedReplays,
  getSharedReplays,
  sendFriendRequest,
  unblockPlayer,
  type Challenge,
  type RushChallenge,
  type FriendsList,
  type RecentOpponent,
  type SharedReplay,
} from "../net/social.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { SHARED_ANCHOR } from "./anchors.ts";
import { RequestRow } from "./FriendRows.tsx";
import { usePolled, type Polled } from "./session.ts";
import { notificationAnswered, onNotificationPush, reloadSocial } from "./socialPoll.ts";
import { togetherTestid } from "./testids.ts";
import type { FriendActions } from "./useFriendActions.ts";
import { MODE_WORDS, Named } from "./words.tsx";

function when(iso: string): string {
  const at = Date.parse(iso);
  return Number.isFinite(at) ? formatDateTime(at, { dateStyle: "medium", timeStyle: "short" }) : iso;
}

/**
 * R7364000: the page's friends read while it has no list, drawn alike on the Friends, Requests and Blocked
 * tabs: the skeleton, or what didn't load with Try again. Nothing once a list is read (R2125000).
 */
export function FriendsReadState({ friends, onRetry }: { friends: Polled<FriendsList>; onRetry: () => void }): ReactElement | null {
  useLocale();
  if (friends.kind === "loading") return <Skeleton variant="rows" label={t("Loading your friends…")} />;
  if (friends.kind === "ready") return null;
  return (
    <LoadFailed
      what={t("Your friends didn't load.")}
      failure={friends}
      onRetry={onRetry}
      testId={togetherTestid.friendsError}
      retryTestId={togetherTestid.friendsRetry}
    />
  );
}

export function RequestsTab({
  friends,
  reloadFriends,
  challenges,
  rush,
  actions,
}: {
  friends: Polled<FriendsList>;
  reloadFriends: () => void;
  challenges: readonly Challenge[];
  /** R8361002: the Rush battle challenges the player sent. */
  rush: readonly RushChallenge[];
  actions: FriendActions;
}): ReactElement {
  useLocale();
  const { busy, act } = actions;
  const list = friends.kind === "ready" ? friends.value : null;
  const incoming = Array.isArray(list?.incoming) ? list.incoming : [];
  const outgoing = Array.isArray(list?.outgoing) ? list.outgoing : [];
  return (
    <section className="lobby-card together-panel" aria-label={t("Friend requests")}>
      <FriendsReadState friends={friends} onRetry={reloadFriends} />
      {list !== null && incoming.length === 0 && outgoing.length === 0 && challenges.length === 0 && rush.length === 0 ? (
        <EmptyState text={t("No requests. Friend requests and the challenges you send are listed here.")} testId={togetherTestid.noRequests} />
      ) : null}
      {incoming.length === 0 && outgoing.length === 0 ? null : (
        <ul className="together-list">
          {incoming.map((request) => (
            <RequestRow
              key={request.requestId}
              request={request}
              direction="incoming"
              busy={busy}
              onAccept={() => {
                act(() => acceptFriendRequest(request.requestId).then(() => { notificationAnswered("friendRequest", request.requestId); }));
              }}
              onDecline={() => {
                act(() => declineFriendRequest(request.requestId).then(() => { notificationAnswered("friendRequest", request.requestId); }));
              }}
              onCancel={() => undefined}
              onBlock={() => {
                actions.block(request.from);
              }}
            />
          ))}
          {outgoing.map((request) => (
            <RequestRow
              key={request.requestId}
              request={request}
              direction="outgoing"
              busy={busy}
              onAccept={() => undefined}
              onDecline={() => undefined}
              onCancel={() => {
                act(() => cancelFriendRequest(request.requestId));
              }}
              onBlock={() => undefined}
            />
          ))}
        </ul>
      )}
      {challenges.length === 0 && rush.length === 0 ? null : (
        <>
          <h2 className="together-group__heading">{t("Your challenges")}</h2>
          <p className="lobby-note">{t("You'll be taken to the game as soon as your friend joins.")}</p>
          <ul className="together-list">
            {challenges.map((challenge) => (
              <li
                key={challenge.challengeId}
                className="together-row"
                data-testid={togetherTestid.outgoingChallenge}
                data-challenge-id={challenge.challengeId}
                data-room-code={challenge.roomCode}
              >
                <span className="together-row__who">
                  <Named
                    text={t("{mode} against {name}, lobby {code}", { mode: t(MODE_WORDS[challenge.mode]), code: challenge.roomCode })}
                    name={challenge.to.username}
                  />
                </span>
                <span className="together-row__actions">
                  <button
                    type="button"
                    data-testid={togetherTestid.cancelChallenge}
                    disabled={busy}
                    onClick={() => {
                      act(() => cancelChallenge(challenge.challengeId), reloadSocial);
                    }}
                  >
                    {t("Cancel")}
                  </button>
                </span>
              </li>
            ))}
            {rush.map((challenge) => (
              <li key={challenge.challengeId} className="together-row" data-testid={togetherTestid.outgoingRush} data-challenge-id={challenge.challengeId}>
                <span className="together-row__who">
                  <Named text={t("Rush battle against {name}")} name={challenge.to.username} />
                </span>
                <span className="together-row__actions">
                  <button
                    type="button"
                    data-testid={togetherTestid.cancelRush}
                    disabled={busy}
                    onClick={() => {
                      act(() => cancelRushChallenge(challenge.challengeId), reloadSocial);
                    }}
                  >
                    {t("Cancel")}
                  </button>
                </span>
              </li>
            ))}
          </ul>
        </>
      )}
    </section>
  );
}

function RecentRow({ opponent, onAdded }: { opponent: RecentOpponent; onAdded: () => void }): ReactElement {
  const [state, setState] = useState<"idle" | "sending" | "sent">("idle");
  const [error, setError] = useState<string | null>(null);
  const add = (): void => {
    if (state !== "idle") return;
    setState("sending");
    setError(null);
    attempt(() => sendFriendRequest(opponent.username)).then(
      () => {
        setState("sent");
        onAdded();
      },
      (cause: unknown) => {
        setState("idle");
        setError(messageOf(cause));
      },
    );
  };
  return (
    <li className="together-row" data-testid={togetherTestid.recentRow} data-profile-id={opponent.profileId}>
      <span className="together-row__who">
        <span className="together-row__name">
          <Username name={opponent.username} />
          <span className="together-row__status">{when(opponent.playedAt)}</span>
        </span>
      </span>
      <span className="together-row__actions">
        <button type="button" data-testid={togetherTestid.recentAdd} disabled={state !== "idle"} aria-busy={state === "sending"} onClick={add}>
          {state === "sent" ? t("Request sent") : t("Add friend")}
        </button>
      </span>
      {error === null ? null : (
        <p className="notice together-row__question" role="alert">
          {t(error)}
        </p>
      )}
    </li>
  );
}

/** R3732000, R8805000: who the player lately played an unranked game with, never for a bot's game. */
export function RecentTab({ onAdded }: { onAdded: () => void }): ReactElement {
  useLocale();
  const [recent, reload] = usePolled(getRecentOpponents, null);
  return (
    <section className="lobby-card together-panel" aria-label={t("Recently played")}>
      <p className="lobby-note">{t("People you played in a lobby, a challenge or a daily game.")}</p>
      {recent.kind === "loading" ? <Skeleton variant="rows" label={t("Loading…")} /> : null}
      {recent.kind === "failed" ? (
        <LoadFailed
          what={t("The players you played didn't load.")}
          failure={recent}
          onRetry={reload}
          testId={togetherTestid.recentError}
          retryTestId={togetherTestid.recentRetry}
        />
      ) : null}
      {recent.kind === "ready" && recent.value.recent.length === 0 ? (
        <EmptyState text={t("Nobody yet. The people you play with outside the ladder are listed here.")} testId={togetherTestid.noRecent} />
      ) : null}
      {recent.kind === "ready" && recent.value.recent.length > 0 ? (
        <ul className="together-list">
          {recent.value.recent.map((opponent) => (
            <RecentRow key={opponent.profileId} opponent={opponent} onAdded={onAdded} />
          ))}
        </ul>
      ) : null}
    </section>
  );
}

export function BlockedTab({
  friends,
  reloadFriends,
  actions,
}: {
  friends: Polled<FriendsList>;
  reloadFriends: () => void;
  actions: FriendActions;
}): ReactElement {
  useLocale();
  const list = friends.kind === "ready" ? friends.value : null;
  const blocked = Array.isArray(list?.blocked) ? list.blocked : [];
  return (
    <section className="lobby-card together-panel" aria-label={t("Blocked")}>
      <FriendsReadState friends={friends} onRetry={reloadFriends} />
      {list !== null && blocked.length === 0 ? (
        <EmptyState text={t("Nobody is blocked. Players you block are listed here, and you can unblock them.")} testId={togetherTestid.noBlocked} />
      ) : null}
      {blocked.length === 0 ? null : (
        <ul className="together-list">
          {blocked.map((player) => (
            <li key={player.profileId} className="together-row" data-testid={togetherTestid.blockedRow} data-profile-id={player.profileId}>
              <span className="together-row__who">
                <Username name={player.username} />
              </span>
              <span className="together-row__actions">
                <button
                  type="button"
                  data-testid={togetherTestid.unblock}
                  disabled={actions.busy}
                  onClick={() => {
                    actions.act(() => unblockPlayer(player.profileId));
                  }}
                >
                  {t("Unblock")}
                </button>
              </span>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

/**
 * "Shared with me": the replays friends have shared; `onOpen` takes the player to one. R3729002: `wanted`, the
 * match a link asked to watch, is opened from the list, as Watch on its row would, so a match the list does not
 * hold opens nothing. R9099000: an open tab reads the list again, once, for such a match, and on a
 * `replayShared` push.
 */
export function SharedTab({ onOpen, wanted = null }: { onOpen: (replay: SharedReplay) => void; wanted?: string | null }): ReactElement {
  useLocale();
  const [shared, reloadShared] = usePolled(getSharedReplays, null, cachedSharedReplays);
  const opened = useRef<string | null>(null);
  /** The mount's own read covers the match named then. */
  const reread = useRef(wanted);
  const open = useRef(onOpen);
  useLayoutEffect(() => {
    open.current = onOpen;
  });
  useEffect(() => {
    if (wanted === null) {
      opened.current = null;
      reread.current = null;
      return;
    }
    if (shared.kind !== "ready" || opened.current === wanted) return;
    const replay = shared.value.shared.find((entry) => entry.matchId === wanted);
    if (replay === undefined) {
      if (reread.current !== wanted) {
        reread.current = wanted;
        reloadShared();
      }
      return;
    }
    opened.current = wanted;
    open.current(replay);
  }, [wanted, shared, reloadShared]);
  useEffect(
    () =>
      onNotificationPush((notification) => {
        if (notification.kind === "replayShared") reloadShared();
      }),
    [reloadShared],
  );
  return (
    <section className="lobby-card together-panel" id={SHARED_ANCHOR} aria-label={t("Shared with me")}>
      {shared.kind === "loading" ? <Skeleton variant="rows" label={t("Loading…")} /> : null}
      {shared.kind === "failed" ? (
        <LoadFailed
          what={t("The replays shared with you didn't load.")}
          failure={shared}
          testId={togetherTestid.sharedError}
          retryTestId={togetherTestid.sharedRetry}
          onRetry={() => {
            reloadShared();
          }}
        />
      ) : null}
      {shared.kind === "ready" && shared.value.shared.length === 0 ? (
        <EmptyState text={t("When a friend shares a replay with you, it is listed here.")} testId={togetherTestid.noShared} />
      ) : null}
      {shared.kind === "ready" && shared.value.shared.length > 0 ? (
        <ul className="together-list">
          {shared.value.shared.map((replay) => (
            <li key={`${replay.matchId}-${replay.sharer.profileId}`} className="together-row" data-testid={togetherTestid.sharedRow} data-match-id={replay.matchId}>
              <span className="together-row__who">
                <Named text={t("Shared by {name}")} name={replay.sharer.username} />
                {replay.endedAt === null ? null : <span className="together-row__status">{when(replay.endedAt)}</span>}
              </span>
              <span className="together-row__actions">
                <button
                  type="button"
                  data-testid={togetherTestid.sharedOpen}
                  onClick={() => {
                    onOpen(replay);
                  }}
                >
                  {t("Watch")}
                </button>
              </span>
            </li>
          ))}
        </ul>
      ) : null}
    </section>
  );
}
