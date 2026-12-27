// New daily game (#3727): challenge any friend or seek in the daily queue, which pairs at once on the same mode
// and time. A Rematch challenges that opponent at the game's mode and time, so only the deck or lean is picked (§9.13).
// R9176000: a send the server takes is remembered (`together/challengeChoice.ts`), a rematch without its mode.
//
// Rule 7: who may be challenged, game limits and refusals are the server's, in its words. R3221000: an
// alertdialog on the one Dialog, Cancel first and the send last. R9566000: a seek pressed again before an answer
// sends its key again, so the server makes one game of the two.

import { useEffect, useId, useRef, useState, type ReactElement } from "react";

import type { FormatPick } from "@jackioh/shared";

import { t, useLocale } from "../i18n/i18n.ts";
import { endsPress } from "../net/api.ts";
import { createDailyChallenge, createDailySeek } from "../net/daily.ts";
import { attempt, messageOf } from "../net/errors.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { paths } from "../net/navigate.ts";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import type { DailyChoice, DailyMode } from "../net/daily.ts";
import { getFriends, type PlayerRef } from "../net/social.ts";
import { Dialog } from "../game/Dialog.tsx";
import { followInApp } from "../routes/nav.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { Tabs } from "../tabs/index.ts";
import { rememberChallengeChoice } from "../together/challengeChoice.ts";
import { DailyFields, dailyChoiceOf, useDailyPick, type DailyPick } from "./DailyFields.tsx";
import { dailyKindTestid, dailyTestid } from "./testids.ts";

import "./daily.css";

export type NewDailyKind = "friend" | "queue";

/** A finished game's rematch: its opponent, its mode and its time per move. */
export type DailyRematch = { opponent: PlayerRef; mode: DailyMode; perMoveDays: number; format?: FormatPick };

export function NewDailyDialog({
  onClose,
  onDone,
  initialKind = "friend",
  rematch,
}: {
  onClose: () => void;
  /** Null: a challenge or a seek now waits. */
  onDone: (matchId: string | null) => void;
  initialKind?: NewDailyKind;
  /** A rematch: the challenge goes to its opponent at its mode and time; the server says if they are no friend. */
  rematch?: DailyRematch;
}): ReactElement {
  useLocale();
  const idPrefix = useId();
  const [kind, setKind] = useState<NewDailyKind>(rematch === undefined ? initialKind : "friend");
  const pick = useDailyPick(rematch?.mode, true, rematch?.perMoveDays ?? null, rematch?.format ?? null);
  const [friends, setFriends] = useState<readonly PlayerRef[] | null>(null);
  const [friendsFailure, setFriendsFailure] = useState<ReadFailure | null>(null);
  const [friendsRound, setFriendsRound] = useState(0);
  const [friendId, setFriendId] = useState<string | null>(rematch?.opponent.profileId ?? null);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  /** The seek not yet answered: what it asked for and its key. */
  const unanswered = useRef<{ asked: string; key: string } | null>(null);

  useEffect(() => {
    // A rematch names its friend: no list to pick from.
    if (rematch !== undefined) return undefined;
    let canceled = false;
    attempt(() => getFriends()).then(
      (answer) => {
        if (canceled) return;
        const all = answer.friends.map(({ profileId, username }) => ({ profileId, username }));
        setFriends(all);
        setFriendId((before) => before ?? all[0]?.profileId ?? null);
      },
      (cause: unknown) => {
        if (!canceled) setFriendsFailure(readFailureOf(cause));
      },
    );
    return () => {
      canceled = true;
    };
  }, [rematch, friendsRound]);

  // A refusal answers the request as it was sent: an edit of the pick, the friend or the tab drops it.
  const editable: DailyPick = {
    ...pick,
    setMode: (mode) => {
      pick.setMode(mode);
      setError(null);
    },
    setPerMoveDays: (days) => {
      pick.setPerMoveDays(days);
      setError(null);
    },
    setDeckId: (id) => {
      pick.setDeckId(id);
      setError(null);
    },
    setLean: (next) => {
      pick.setLean(next);
      setError(null);
    },
    setFormat: (next) => {
      pick.setFormat(next);
      setError(null);
    },
  };

  const choice = dailyChoiceOf(pick);
  const ready = choice !== null && (kind === "queue" || friendId !== null);

  const seek = async (wanted: DailyChoice): Promise<string | null> => {
    const asked = JSON.stringify(wanted);
    const key = unanswered.current?.asked === asked ? unanswered.current.key : globalThis.crypto.randomUUID();
    unanswered.current = { asked, key };
    try {
      const answer = await createDailySeek(wanted, key);
      unanswered.current = null;
      return answer.matchId ?? null;
    } catch (cause) {
      if (endsPress(cause)) unanswered.current = null;
      throw cause;
    }
  };

  const send = (): void => {
    if (choice === null || sending || !ready) return;
    setSending(true);
    setError(null);
    const made =
      kind === "friend" && friendId !== null
        ? attempt(() => createDailyChallenge(friendId, choice)).then(() => null)
        : attempt(() => seek(choice));
    made
      .then(
        (matchId) => {
          // R9176000: before `onDone`, so a dialog opened next reads it; a rematch's mode is its game's.
          rememberChallengeChoice(choice, rematch === undefined);
          onDone(matchId);
        },
        (cause: unknown) => {
          setError(messageOf(cause));
        },
      )
      .finally(() => {
        setSending(false);
      });
  };

  const friendPanel = (
    <>
      {friends === null && friendsFailure === null ? <Skeleton variant="rows" label={t("Loading your friends…")} /> : null}
      {friendsFailure === null ? null : (
        <LoadFailed
          compact
          alert
          what={t("Your friends didn't load.")}
          failure={friendsFailure}
          testId={dailyTestid.friendsError}
          retryTestId={dailyTestid.friendsRetry}
          onRetry={() => {
            setFriendsFailure(null);
            setFriendsRound((before) => before + 1);
          }}
        />
      )}
      {friends !== null && friends.length === 0 ? (
        <p className="lobby-note" data-testid={dailyTestid.noFriends}>
          {t("No friends yet.")}{" "}
          <a href={paths.together} onClick={followInApp(paths.together)}>
            {t("Add a friend")}
          </a>
        </p>
      ) : null}
      {friends !== null && friends.length > 0 ? (
        <label className="daily-field">
          <span className="daily-field__label">{t("Friend")}</span>
          <select
            className="lobby-select"
            data-testid={dailyTestid.friend}
            value={friendId ?? ""}
            disabled={sending}
            onChange={(event) => {
              setFriendId(event.target.value);
              setError(null);
            }}
          >
            {friends.map((friend) => (
              <option key={friend.profileId} value={friend.profileId}>
                {friend.username}
              </option>
            ))}
          </select>
        </label>
      ) : null}
    </>
  );

  if (rematch !== undefined) {
    return (
      <Dialog
        role="alertdialog"
        title={t("Rematch")}
        description={t("A new daily challenge to {name}, at the same mode and time per move.", { name: rematch.opponent.username })}
        onClose={onClose}
        cancel={{ label: t("Cancel"), kind: "secondary", testid: dailyTestid.close }}
        actions={[
          {
            label: t("Send challenge"),
            kind: "primary",
            onClick: send,
            testid: dailyTestid.send,
            disabled: !ready || sending,
            busy: sending,
          },
        ]}
        testid={dailyTestid.dialog}
        className="daily-dialog"
      >
        <DailyFields pick={editable} fixedMode fixedFormat withTime={false} disabled={sending} />
        {error === null ? null : (
          <p className="notice" data-testid={dailyTestid.dialogError} role="alert">
            {t(error)}
          </p>
        )}
      </Dialog>
    );
  }

  return (
    <Dialog
      role="alertdialog"
      title={t("New daily game")}
      description={t("A move every few days, on your own time. We'll tell you when it's your move.")}
      onClose={onClose}
      cancel={{ label: t("Cancel"), kind: "secondary", testid: dailyTestid.close }}
      actions={[
        {
          label: kind === "friend" ? t("Send challenge") : t("Find an opponent"),
          kind: "primary",
          onClick: send,
          testid: dailyTestid.send,
          disabled: !ready || sending,
          busy: sending,
        },
      ]}
      testid={dailyTestid.dialog}
      className="daily-dialog"
    >
      <Tabs
        label={t("Who you play")}
        idPrefix={idPrefix}
        testId={dailyTestid.dialogKind}
        value={kind}
        onChange={(next) => {
          setKind(next);
          setError(null);
        }}
        items={[
          { id: "friend", label: t("Challenge a friend"), testId: dailyKindTestid("friend"), panel: friendPanel },
          {
            id: "queue",
            label: t("Find an opponent"),
            testId: dailyKindTestid("queue"),
            panel: <p className="lobby-note">{t("We'll pair you with the next player who picks the same mode and time.")}</p>,
          },
        ]}
      />
      <DailyFields pick={editable} disabled={sending} />
      {error === null ? null : (
        <p className="notice" data-testid={dailyTestid.dialogError} role="alert">
          {t(error)}
        </p>
      )}
    </Dialog>
  );
}
