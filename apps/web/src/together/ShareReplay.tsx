// "Share with a friend" (#936, B52, B59): a finished online match's replay, which the friend finds under
// "Shared with me" and watches from the sharer's seat. Who may share what is the server's (rule 7), and its
// refusal is shown as it says it. Opened, it reads who the replay is already shared with (R1435000), so a
// share made on any visit can be taken back here.

import { useEffect, useState, type ReactElement } from "react";

import Username from "../auth/Username.tsx";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { Icon } from "../icons/Icon.tsx";
import { t, useLocale } from "../i18n/i18n.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { paths } from "../net/navigate.ts";
import { getFriends, getReplayShares, shareReplay, unshareReplay, type Friend } from "../net/social.ts";
import { followInApp } from "../routes/nav.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { shareTestid } from "./testids.ts";
import { attempt, messageOf } from "../net/errors.ts";

import "./together.css";

export function ShareWithFriend({ matchId }: { matchId: string }): ReactElement {
  useLocale();
  const [open, setOpen] = useState(false);
  const [friends, setFriends] = useState<readonly Friend[] | null>(null);
  const [shared, setShared] = useState<ReadonlySet<string>>(() => new Set());
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  /** #1691: how many times Try again has asked, and the wait its failure stated (R192). */
  const [reads, setReads] = useState(0);
  const [readFailure, setReadFailure] = useState<ReadFailure | null>(null);

  useEffect(() => {
    if (!open || friends !== null) return;
    let canceled = false;
    Promise.all([attempt(() => getFriends({ keep: false })), attempt(() => getReplayShares(matchId))]).then(
      ([answer, shares]) => {
        if (canceled) return;
        setShared(new Set(shares.friendIds));
        setFriends(answer.friends);
        setError(null);
      },
      (cause: unknown) => {
        if (canceled) return;
        const failure = readFailureOf(cause);
        setError(failure.message);
        setReadFailure(failure);
      },
    );
    return () => {
      canceled = true;
    };
  }, [open, friends, matchId, reads]);

  const toggle = (friend: Friend): void => {
    if (busy !== null) return;
    const sharing = !shared.has(friend.profileId);
    setBusy(friend.profileId);
    setError(null);
    attempt(() => (sharing ? shareReplay(matchId, friend.profileId) : unshareReplay(matchId, friend.profileId)))
      .then(
        () => {
          setShared((ids) => {
            const next = new Set(ids);
            if (sharing) next.add(friend.profileId);
            else next.delete(friend.profileId);
            return next;
          });
        },
        (cause: unknown) => {
          setError(messageOf(cause));
        },
      )
      .finally(() => {
        setBusy(null);
      });
  };

  return (
    <div className="share-friend">
      <button
        type="button"
        data-testid={shareTestid.open}
        aria-expanded={open}
        onClick={() => {
          setOpen((shown) => !shown);
        }}
      >
        {t("Share with a friend")}
      </button>
      {open ? (
        <div className="share-friend__list">
          {friends === null && error === null ? <Skeleton variant="rows" label={t("Loading your friends…")} /> : null}
          {friends !== null && friends.length === 0 ? (
            <p data-testid={shareTestid.none}>
              {t("You have no friends to share with yet.")}{" "}
              <a href={paths.together} onClick={followInApp(paths.together)}>
                {t("Add one on the Friends page")}
              </a>
            </p>
          ) : null}
          {friends !== null && friends.length > 0 ? (
            <ul>
              {friends.map((friend) => {
                const isShared = shared.has(friend.profileId);
                return (
                  <li key={friend.profileId} className="share-friend__row">
                    <Username name={friend.username} />
                    <button
                      type="button"
                      data-testid={isShared ? shareTestid.unshare : shareTestid.option}
                      data-profile-id={friend.profileId}
                      data-shared={isShared ? "true" : "false"}
                      disabled={busy !== null}
                      aria-busy={busy === friend.profileId}
                      onClick={() => {
                        toggle(friend);
                      }}
                    >
                      {isShared ? (
                        <>
                          {t("Shared")} <Icon name="check" /> · {t("Stop sharing")}
                        </>
                      ) : (
                        t("Share")
                      )}
                    </button>
                  </li>
                );
              })}
            </ul>
          ) : null}
          {error === null ? null : friends === null ? (
            <LoadFailed
              compact
              alert
              what={t("Your friends didn't load.")}
              failure={readFailure}
              onRetry={() => {
                setError(null);
                setReads((count) => count + 1);
              }}
              testId={shareTestid.error}
              retryTestId={shareTestid.retry}
            />
          ) : (
            <p className="notice" data-testid={shareTestid.error} role="alert">
              {t(error)}
            </p>
          )}
        </div>
      ) : null}
    </div>
  );
}
