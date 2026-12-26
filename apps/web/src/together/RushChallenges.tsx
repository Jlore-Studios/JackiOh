// Rush battles in the shell (#8361, R8361002): a friend's challenge as a toast, Accept going straight to the battle
// (it has no room and no deck), and the way to a battle the player is in from any other screen. The challenger is taken
// there once the friend accepts. Whom one may challenge, and lapsing, are the server's (rule 7).

import { useEffect, useRef, useState, type ReactElement } from "react";

import { t } from "../i18n/i18n.ts";
import { messageOf } from "../net/errors.ts";
import { leaveFirst, navigate, paths, rushBattlePath, usePathname, useSearch } from "../net/navigate.ts";
import { acceptRushChallenge, declineRushChallenge, type RushChallenge } from "../net/social.ts";
import { Toast } from "../toast/Toast.tsx";
import { followingChallenge, stopFollowingChallenge } from "./follow.ts";
import { reloadSocial, type SocialReads } from "./socialPoll.ts";
import { rushToastTestid } from "./testids.ts";
import { Named } from "./words.tsx";

function including(ids: ReadonlySet<string>, id: string): ReadonlySet<string> {
  return new Set([...ids, id]);
}

export function RushChallenges({ social }: { social: SocialReads }): ReactElement {
  const { rush, challengeReads } = social;
  const path = usePathname();
  const search = useSearch();
  const onBattlePage = path === paths.puzzlesBattle;
  /** Every battle has one path, so its `id` tells them apart. */
  const addressed = onBattlePage ? new URLSearchParams(search).get("id") : null;
  /** Answered here, or sent away with the ✕: the inbox still lists the latter. */
  const [gone, setGone] = useState<ReadonlySet<string>>(() => new Set());
  const [busy, setBusy] = useState<string | null>(null);
  const [refused, setRefused] = useState<{ id: string; message: string } | null>(null);
  const [dismissed, setDismissed] = useState<string | null>(null);

  /** The last read held a challenge of the player's own. */
  const hadOutgoing = useRef(false);
  /** The battle the last read held: a challenge sent since, a live one among them, did not start it. */
  const hadBattle = useRef<string | null>(null);
  const ours = rush.outgoing.length > 0;
  useEffect(() => {
    const watching = hadOutgoing.current || followingChallenge();
    hadOutgoing.current = ours;
    const started = rush.battle !== hadBattle.current;
    hadBattle.current = rush.battle;
    if (rush.battle === null || !started || !watching) return;
    stopFollowingChallenge();
    // R1754000: unsaved work may hold the move; the toast below stays then.
    if (addressed !== rush.battle) navigate(rushBattlePath(rush.battle));
  }, [challengeReads, ours, rush.battle, addressed]);

  const answer = (challenge: RushChallenge, work: () => Promise<void>): void => {
    if (busy !== null) return;
    setBusy(challenge.challengeId);
    setRefused(null);
    work()
      .then(
        () => {
          setGone((ids) => including(ids, challenge.challengeId));
          reloadSocial();
        },
        (cause: unknown) => {
          setRefused({ id: challenge.challengeId, message: messageOf(cause) });
        },
      )
      .finally(() => {
        setBusy(null);
      });
  };

  const { battle } = rush;
  // With no `id` the page is the queue's, which takes a matched player in itself.
  const noWayNeeded = battle === null || battle === dismissed || (onBattlePage && (addressed === null || addressed === battle));
  return (
    <>
      {rush.incoming
        .filter((challenge) => !gone.has(challenge.challengeId))
        .map((challenge) => (
          <Toast
            key={challenge.challengeId}
            kind="challenge"
            label={t("Challenge")}
            testid={rushToastTestid.toast}
            data={{ "data-challenge-id": challenge.challengeId }}
            title={<Named text={t("{name} challenges you to a Rush battle.")} name={challenge.from.username} />}
            busy={busy === challenge.challengeId}
            dismissTestid={rushToastTestid.later}
            onDismiss={() => {
              setGone((ids) => including(ids, challenge.challengeId));
            }}
            actions={
              <>
                <button
                  type="button"
                  className="button-primary"
                  data-testid={rushToastTestid.accept}
                  disabled={busy !== null}
                  aria-busy={busy === challenge.challengeId}
                  onClick={() => {
                    leaveFirst(() => {
                      answer(challenge, async () => {
                        const { battleId } = await acceptRushChallenge(challenge.challengeId);
                        // The player let any unsaved work go before the answer (`leaveFirst`).
                        navigate(rushBattlePath(battleId), { force: true });
                      });
                    });
                  }}
                >
                  {t("Accept")}
                </button>
                <button
                  type="button"
                  className="button-secondary"
                  data-testid={rushToastTestid.decline}
                  disabled={busy !== null}
                  onClick={() => {
                    answer(challenge, () => declineRushChallenge(challenge.challengeId));
                  }}
                >
                  {t("Decline")}
                </button>
              </>
            }
          >
            {refused?.id === challenge.challengeId ? (
              <p className="challenge-toast__refusal" role="alert" data-testid={rushToastTestid.error}>
                {t(refused.message)}
              </p>
            ) : null}
          </Toast>
        ))}
      {noWayNeeded ? null : (
        <Toast
          kind="challenge"
          label={t("Rush battle")}
          testid={rushToastTestid.battle}
          title={t("Your Rush battle is on.")}
          onDismiss={() => {
            setDismissed(battle);
          }}
          actions={
            <button type="button" className="button-primary" data-testid={rushToastTestid.go} data-route={rushBattlePath(battle)} onClick={() => navigate(rushBattlePath(battle))}>
              {t("Go to the battle")}
            </button>
          }
        />
      )}
    </>
  );
}
