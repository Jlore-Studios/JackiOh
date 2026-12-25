// `/daily` (#3727): daily games, a move every few days, in `order.ts`'s sections; "New daily game"; and the
// notifications: email, and push on this device (`push.ts`). The tab says "Your move (n)" while n games wait.
//
// The list is the server's (`GET /api/daily`), read again after this screen's own changes, when `dailyWaiting`
// changes, and every `DAILY_REREAD_MS` while the tab shows and when it shows again (R3840000: a game can end
// with the count unchanged). Rule 7: moves, deadlines and refusals are the server's; rule 9: the numbers are
// `dailyConstants`. A deleted opponent is "a deleted account" (R4621000).

import { useEffect, useRef, useState, type ReactElement } from "react";

import { FORMAT_ALL, isFormatPick, type PortraitId } from "@jackioh/shared";

import Username from "../auth/Username.tsx";
import { PortraitArt } from "../emotes/PortraitArt.tsx";
import { portraitDefs } from "../emotes/portraits.ts";
import { EmptyState } from "../empty/EmptyState.tsx";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { Dialog } from "../game/Dialog.tsx";
import { FormatBadge } from "../game/FormatPicker.tsx";
import { useVisibleNow } from "../game/visibleNow.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import {
  acceptDailyChallenge,
  cancelDailyChallenge,
  cancelDailySeek,
  declineDailyChallenge,
  getDaily,
  type DailyGameSummary,
  type DailyInvite,
} from "../net/daily.ts";
import { attempt, messageOf } from "../net/errors.ts";
import { SITE_NAME, documentTitleFor, registerTitleOverride } from "../net/head.ts";
import { navigate, paths } from "../net/navigate.ts";
import { BackLink, followInApp } from "../routes/nav.tsx";
import { playerName } from "../routes/replayWords.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { choiceOf, rememberChallengeChoice } from "../together/challengeChoice.ts";
import { usePolled } from "../together/session.ts";
import { notificationAnswered, useSocialPoll } from "../together/socialPoll.ts";
import { MODE_WORDS, Named } from "../together/words.tsx";
import { DailyFields, acceptBodyOf, useDailyPick, type DailyPick } from "./DailyFields.tsx";
import { resultLine } from "./DailyClockPill.tsx";
import { DAILY_REREAD_MS, DAILY_TICK_MS } from "./config.ts";
import { NewDailyDialog } from "./NewDailyDialog.tsx";
import { dailySections, isUrgent, moveLine, perMoveRowText, yourMoveTitle, type DailySections } from "./order.ts";
import { NotificationSettings } from "./NotificationSettings.tsx";
import { dailyTestid } from "./testids.ts";
import { useAct } from "./useAct.ts";

import "../auth/tavern.css";
import "../routes/lobby.css";
import "./daily.css";

type SectionName = keyof DailySections;

/** In the order the screen shows them; wrapped in `t()` where shown. */
const SECTION_HEADINGS: readonly (readonly [SectionName, string])[] = [
  ["yourMove", "Your move"],
  ["theirMove", "Their move"],
  ["incoming", "Challenges for you"],
  ["outgoing", "Challenges you sent"],
  ["seeks", "Looking for an opponent"],
  ["finished", "Finished"],
];

function isPortrait(value: string): value is PortraitId {
  return Object.hasOwn(portraitDefs(), value);
}

/** A row's mode and time: "All random · 3 days per move". */
function modeLine(entry: { mode: DailyGameSummary["mode"]; perMoveDays: number }): string {
  return `${t(MODE_WORDS[entry.mode])} · ${perMoveRowText(entry.perMoveDays)}`;
}

function GameRow({ game, now }: { game: DailyGameSummary; now: number }): ReactElement {
  const href = paths.dailyGame(game.matchId);
  const left = game.deadline === null ? null : game.deadline - now;
  const urgent = game.hasMove && left !== null && isUrgent(left);
  return (
    <li
      className="daily-row"
      data-testid={dailyTestid.gameRow}
      data-match-id={game.matchId}
      data-has-move={game.hasMove ? "true" : "false"}
      data-over={game.over ? "true" : "false"}
    >
      <a className="daily-row__open" href={href} onClick={followInApp(href)}>
        {isPortrait(game.portraits.them) ? (
          <span className="daily-row__portrait">
            <PortraitArt portrait={game.portraits.them} />
          </span>
        ) : null}
        <span className="daily-row__who">
          <span className="daily-row__name">
            <Username name={playerName(game.opponent.username)} />
          </span>
          <span className="daily-row__meta">
            {modeLine(game)} · {t("Turn {n}", { n: formatNumber(game.turn) })}
          </span>
          <span className="daily-row__life">{t("You {me} – {them} Opponent", { me: formatNumber(game.life.me), them: formatNumber(game.life.them) })}</span>
        </span>
        <span className="daily-row__state" data-testid={dailyTestid.timeLeft} data-urgent={urgent ? "true" : "false"}>
          {game.over ? resultLine(game) : left === null ? null : moveLine(game.hasMove, left)}
        </span>
      </a>
    </li>
  );
}

function InviteRow({
  invite,
  direction,
  busy,
  onAccept,
  onDecline,
  onCancel,
}: {
  invite: DailyInvite;
  direction: "incoming" | "outgoing" | "seek";
  busy: boolean;
  onAccept: () => void;
  onDecline: () => void;
  onCancel: () => void;
}): ReactElement {
  return (
    <li
      className="daily-row"
      data-testid={dailyTestid.inviteRow}
      data-invite-id={invite.id}
      data-kind={invite.kind}
      data-direction={direction}
    >
      <span className="daily-row__who">
        <span className="daily-row__name">
          {direction === "incoming" ? <Named text={t("{name} challenged you")} name={invite.from.username} /> : null}
          {direction === "outgoing" ? <Named text={t("Waiting for {name}")} name={invite.to?.username ?? ""} /> : null}
          {direction === "seek" ? t("Waiting for an opponent") : null}
        </span>
        <span className="daily-row__meta">
          {modeLine(invite)} <FormatBadge format={invite.format} testid={dailyTestid.inviteFormat} />
        </span>
      </span>
      <span className="daily-row__actions">
        {direction === "incoming" ? (
          <>
            <button type="button" className="button-primary" data-testid={dailyTestid.accept} disabled={busy} onClick={onAccept}>
              {t("Accept")}
            </button>
            <button type="button" data-testid={dailyTestid.decline} disabled={busy} onClick={onDecline}>
              {t("Decline")}
            </button>
          </>
        ) : (
          <button type="button" data-testid={dailyTestid.cancel} disabled={busy} onClick={onCancel}>
            {t("Cancel")}
          </button>
        )}
      </span>
    </li>
  );
}

/**
 * Accept with a deck (Best of 1) or a lean (All random), at the challenge's own mode, time and format.
 * R9176000: an accept the server takes keeps its deck, never its mode.
 */
function AcceptDialog({ invite, onClose }: { invite: DailyInvite; onClose: () => void }): ReactElement {
  // R9175000: the challenger's format, never this device's; one this build does not know reads as All sets.
  const format = isFormatPick(invite.format) ? invite.format : FORMAT_ALL;
  const pick = useDailyPick(invite.mode, true, null, format);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const body = acceptBodyOf(pick);
  // A refusal answers the deck or lean as sent: picking another drops it.
  const editable: DailyPick = {
    ...pick,
    setDeckId: (id) => {
      pick.setDeckId(id);
      setError(null);
    },
    setLean: (next) => {
      pick.setLean(next);
      setError(null);
    },
  };
  const accept = (): void => {
    if (body === null || sending) return;
    setSending(true);
    setError(null);
    attempt(() => acceptDailyChallenge(invite.id, body))
      .then(
        (answer) => {
          const taken = choiceOf(pick.mode, pick.deckId, null);
          if (taken !== null) rememberChallengeChoice(taken, false);
          notificationAnswered("dailyChallenge", invite.id);
          navigate(paths.dailyGame(answer.matchId));
        },
        (cause: unknown) => {
          setError(messageOf(cause));
        },
      )
      .finally(() => {
        setSending(false);
      });
  };
  return (
    <Dialog
      role="alertdialog"
      title={<Named text={t("Daily game with {name}")} name={invite.from.username} />}
      description={modeLine(invite)}
      onClose={onClose}
      cancel={{ label: t("Cancel"), kind: "secondary", testid: dailyTestid.acceptClose }}
      actions={[
        {
          label: t("Accept"),
          kind: "primary",
          onClick: accept,
          testid: dailyTestid.acceptSend,
          disabled: body === null || sending,
          busy: sending,
        },
      ]}
      testid={dailyTestid.acceptDialog}
      className="daily-dialog"
    >
      <DailyFields pick={editable} fixedMode fixedFormat={format !== FORMAT_ALL} withTime={false} disabled={sending} />
      {error === null ? null : (
        <p className="notice" data-testid={dailyTestid.dialogError} role="alert">
          {t(error)}
        </p>
      )}
    </Dialog>
  );
}

/**
 * In the reader's language: how many games wait on the player's move, or the page's own. Registered as the tab's
 * override (#6913, #6480) so the shell's rewrite on a language switch keeps it.
 */
function useDailyTitle(waiting: number): void {
  const locale = useLocale();
  useEffect(() => {
    if (waiting === 0) {
      document.title = documentTitleFor(paths.daily);
      return undefined;
    }
    const title = (): string => `${yourMoveTitle(waiting)} · ${SITE_NAME}`;
    document.title = title();
    return registerTitleOverride(title);
  }, [waiting, locale]);
}

export default function DailyRoute(): ReactElement {
  useLocale();
  const [list, reload] = usePolled(getDaily, DAILY_REREAD_MS);
  // A change is a move or an end to show.
  const { dailyWaiting } = useSocialPoll();
  const now = useVisibleNow(DAILY_TICK_MS);
  const [creating, setCreating] = useState(false);
  const [accepting, setAccepting] = useState<DailyInvite | null>(null);
  const { busy, error, act } = useAct(reload);
  const opener = useRef<HTMLButtonElement>(null);

  const waitingSeen = useRef(dailyWaiting);
  useEffect(() => {
    if (waitingSeen.current === dailyWaiting) return;
    waitingSeen.current = dailyWaiting;
    reload();
  }, [dailyWaiting, reload]);

  const sections = list.kind === "ready" ? dailySections(list.value, now) : null;
  const waiting = sections?.yourMove.length ?? 0;
  useDailyTitle(waiting);

  const closeNew = (): void => {
    setCreating(false);
    opener.current?.focus({ preventScroll: true });
  };

  const empty =
    sections !== null && Object.values(sections).every((entries: readonly unknown[]) => entries.length === 0);

  return (
    <div className="app-shell tavern lobby daily-screen one-screen" data-testid={dailyTestid.root}>
      <BackLink title={t("Daily games")} />

      <div className="one-screen__body one-screen__stack">
        <div className="daily-top">
          <p className="lobby-note">{t("A move every few days, on your own time. We'll tell you when it's your move.")}</p>
          <button
            ref={opener}
            type="button"
            className="button-primary"
            data-testid={dailyTestid.newGame}
            onClick={() => {
              setCreating(true);
            }}
          >
            {t("New daily game")}
          </button>
        </div>

        {error === null ? null : (
          <p className="notice" data-testid={dailyTestid.error} role="alert">
            {t(error)}
          </p>
        )}

        <div className="daily-layout">
          <div className="daily-panel">
            {list.kind === "loading" ? <Skeleton variant="rows" label={t("Loading your daily games…")} /> : null}
            {list.kind === "failed" ? (
              <LoadFailed
                what={t("Your daily games didn't load.")}
                failure={list}
                onRetry={reload}
                testId={dailyTestid.listError}
                retryTestId={dailyTestid.listRetry}
              />
            ) : null}
            {empty ? (
              <EmptyState text={t("No daily games yet. Start one, and play a move whenever you have a minute.")} testId={dailyTestid.empty} />
            ) : null}
            {sections === null
              ? null
              : SECTION_HEADINGS.map(([name, heading]) => {
                  const entries = sections[name];
                  if (entries.length === 0) return null;
                  const headingId = `daily-section-${name}`;
                  return (
                    <section key={name} className="lobby-card daily-panel" aria-labelledby={headingId} data-testid={dailyTestid.section} data-section={name}>
                      <h2 id={headingId} className="daily-panel__heading">
                        {t(heading)}
                      </h2>
                      <ul className="daily-list">
                        {name === "yourMove" || name === "theirMove" || name === "finished"
                          ? sections[name].map((game) => <GameRow key={game.matchId} game={game} now={now} />)
                          : sections[name].map((invite) => (
                              <InviteRow
                                key={invite.id}
                                invite={invite}
                                direction={name === "incoming" ? "incoming" : name === "outgoing" ? "outgoing" : "seek"}
                                busy={busy}
                                onAccept={() => {
                                  setAccepting(invite);
                                }}
                                onDecline={() => {
                                  act(() => declineDailyChallenge(invite.id).then(() => { notificationAnswered("dailyChallenge", invite.id); }));
                                }}
                                onCancel={() => {
                                  act(() => (name === "seeks" ? cancelDailySeek(invite.id) : cancelDailyChallenge(invite.id)));
                                }}
                              />
                            ))}
                      </ul>
                    </section>
                  );
                })}
          </div>
          <NotificationSettings />
        </div>
      </div>

      {creating ? (
        <NewDailyDialog
          onClose={closeNew}
          onDone={(matchId) => {
            setCreating(false);
            if (matchId !== null) navigate(paths.dailyGame(matchId));
            else reload();
          }}
        />
      ) : null}
      {accepting === null ? null : (
        <AcceptDialog
          invite={accepting}
          onClose={() => {
            setAccepting(null);
            reload();
          }}
        />
      )}
    </div>
  );
}
