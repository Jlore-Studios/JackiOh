// Challenging a friend (#936, B48): the body `POST /api/rooms` takes plus the friend, sent as `POST
// /api/challenges`. The server makes the room as `/play` would and refuses a busy, offline or already
// challenged friend, in its own words. The shell takes the challenger to the game when the friend joins
// (`ChallengeToast.tsx`).
//
// Rule 7: whether a deck may be played is the server's, at the room.
//
// It opens on the last mode and deck (or trio) a challenge was sent with from this browser, live or daily
// (`challengeChoice.ts`, #1831, R9176000). R2031000: All random offers "More cards from" (R924000) on the device's
// online pick, once the engine is in (#778).
//
// R3221000: an alertdialog on the one Dialog, as the board's confirms are (R3220000): Cancel first, holding
// the focus, and Send last; the caller gives the focus back to the button that opened it.
//
// #3727: Live or Daily. Live is the room above, for a friend online and free while the player is free too
// (`liveRefusal` says why not, and the dialog opens on Daily then); Daily challenges any friend to a daily
// game (`daily/DailyFields.tsx`, `POST /api/daily/challenges`), which waits on the Daily screen.
//
// R8361002: while the puzzles are open, Puzzle Rush too: a live battle with nothing to pick.

import { useEffect, useState, type ReactElement } from "react";

import { Dialog } from "../game/Dialog.tsx";
import { readComplexity, writeComplexity } from "../jlards/complexity.ts";
import { ComplexityPicker } from "../jlards/ComplexityPicker.tsx";
import { FormatPicker } from "../game/FormatPicker.tsx";
import { readPlayFormat, writePlayFormat } from "../game/playFormat.ts";
import { LeanSetPickerLazy } from "../game/LeanSetPickerLazy.tsx";
import { readPlayLean, writePlayLean } from "../game/playLean.ts";
import { t, useLocale } from "../i18n/i18n.ts";
import { bringsDeck, getDecks, type QueueMode, type SavedDeck, type SavedTrio } from "../net/api.ts";
import { readFailureOf, withSession, type ReadFailure } from "../net/gate.ts";
import { paths } from "../net/navigate.ts";
import { offeredMode, useOfferedModes } from "../net/queueModes.ts";
import { createChallenge, createRushChallenge, type PlayerRef } from "../net/social.ts";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { followInApp } from "../routes/nav.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import {
  choiceOf,
  pickDeck,
  pickTrio,
  readChallengeChoice,
  rememberChallengeChoice,
} from "./challengeChoice.ts";
import { followChallenge } from "./follow.ts";
import { challengeKindTestid, challengeModeTestid, togetherTestid } from "./testids.ts";
import { MODE_WORDS, Named } from "./words.tsx";
import { attempt, messageOf } from "../net/errors.ts";
import { DailyFields, dailyChoiceOf, useDailyPick, type DailyPick } from "../daily/DailyFields.tsx";
import { createDailyChallenge } from "../net/daily.ts";
import { PUZZLES_OPEN } from "../puzzles/config.ts";
import { Segmented } from "../tabs/index.ts";

type Saved = { decks: readonly SavedDeck[]; trios: readonly SavedTrio[] };

export type ChallengeKind = "live" | "daily" | "rush";

export function ChallengeDialog({
  friend,
  onClose,
  onSent,
  onLeave,
  liveRefusal = null,
  initialKind,
}: {
  friend: PlayerRef;
  onClose: () => void;
  onSent: () => void;
  /** R9097000: closes the dialog as a link inside it moves; a page that unmounts with it passes none. */
  onLeave?: () => void;
  /** #3727: why a live game can't be played now, in a player's words (untranslated); null, it can. */
  liveRefusal?: string | null;
  /** R3732002: the kind a row's Daily opens on; Live when it can be played and none is asked for. */
  initialKind?: ChallengeKind;
}): ReactElement {
  useLocale();
  const [kind, setKind] = useState<ChallengeKind>(liveRefusal === null ? (initialKind ?? "live") : "daily");
  const dailyPick = useDailyPick(undefined, kind === "daily");
  // A refusal answers the picks as sent: changing any pick drops it (#6919), as the daily dialog does.
  const daily: DailyPick = {
    ...dailyPick,
    setMode: (mode) => {
      dailyPick.setMode(mode);
      setError(null);
    },
    setPerMoveDays: (days) => {
      dailyPick.setPerMoveDays(days);
      setError(null);
    },
    setDeckId: (id) => {
      dailyPick.setDeckId(id);
      setError(null);
    },
    setLean: (next) => {
      dailyPick.setLean(next);
      setError(null);
    },
    setFormat: (next) => {
      dailyPick.setFormat(next);
      setError(null);
    },
  };
  const [initial] = useState(readChallengeChoice);
  const modes = useOfferedModes();
  const [picked, setMode] = useState<QueueMode>(initial.mode);
  const mode = offeredMode(picked, modes);
  const [saved, setSaved] = useState<Saved | null>(null);
  const [loadFailure, setLoadFailure] = useState<ReadFailure | null>(null);
  const [deckReads, setDeckReads] = useState(0);
  const [deckId, setDeckId] = useState<string | null>(null);
  const [trioId, setTrioId] = useState<string | null>(null);
  const [lean, setLean] = useState(readPlayLean);
  const [format, setFormat] = useState(readPlayFormat);
  const [complexity, setComplexity] = useState(readComplexity);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let canceled = false;
    withSession(getDecks).then(
      (answer) => {
        if (canceled) return;
        setSaved({ decks: answer.decks, trios: answer.trios });
        setDeckId(pickDeck(answer.decks, initial.deckId)?.id ?? null);
        setTrioId(pickTrio(answer.trios, initial.trioId)?.id ?? null);
      },
      (cause: unknown) => {
        if (!canceled) setLoadFailure(readFailureOf(cause));
      },
    );
    return () => {
      canceled = true;
    };
  }, [deckReads, initial]);

  const choice = choiceOf(mode, deckId, trioId, lean, format, complexity);
  const dailyChoice = dailyChoiceOf(daily);
  const ready = kind === "daily" ? dailyChoice !== null : liveRefusal === null && (kind === "rush" || choice !== null);

  const send = (): void => {
    if (!ready || sending) return;
    setSending(true);
    setError(null);
    const sent =
      kind === "daily" && dailyChoice !== null
        ? // A daily challenge waits on the Daily screen: no room to follow.
          attempt(() => createDailyChallenge(friend.profileId, dailyChoice)).then(() => {
            rememberChallengeChoice(dailyChoice, true);
          })
        : kind === "rush"
          ? // The shell takes the challenger to the battle once the friend accepts (`RushChallenges.tsx`).
            attempt(() => createRushChallenge(friend.profileId)).then(() => {
              followChallenge();
            })
        : choice === null
          ? Promise.resolve()
          : attempt(() => createChallenge({ ...choice, friendId: friend.profileId })).then(() => {
              rememberChallengeChoice(choice, true);
              // The shell takes the challenger to the game once the friend joins (`follow.ts`).
              followChallenge();
            });
    sent
      .then(
        () => {
          onSent();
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
      title={<Named text={t("Challenge {name}")} name={friend.username} />}
      onClose={onClose}
      cancel={{ label: t("Cancel"), kind: "secondary", testid: togetherTestid.challengeClose }}
      actions={[
        {
          label: t("Send challenge"),
          kind: "primary",
          onClick: send,
          testid: togetherTestid.challengeSend,
          disabled: !ready || sending,
          busy: sending,
        },
      ]}
      testid={togetherTestid.challengeForm}
      className="together-dialog"
      data={{ "data-kind": kind }}
    >
      <Segmented
        label={t("How to play")}
        testId={togetherTestid.challengeKind}
        value={kind}
        disabled={sending}
        onChange={(next) => {
          setKind(next);
          setError(null);
        }}
        options={[
          {
            value: "live",
            label: t("Live"),
            testId: challengeKindTestid("live"),
            disabled: liveRefusal !== null,
            ...(liveRefusal === null ? {} : { title: t(liveRefusal) }),
          },
          { value: "daily", label: t("Daily"), testId: challengeKindTestid("daily") },
          ...(PUZZLES_OPEN
            ? [
                {
                  value: "rush" as const,
                  label: t("Puzzle Rush"),
                  testId: challengeKindTestid("rush"),
                  disabled: liveRefusal !== null,
                  ...(liveRefusal === null ? {} : { title: t(liveRefusal) }),
                },
              ]
            : []),
        ]}
      />
      {liveRefusal === null ? null : (
        <p className="lobby-note" data-testid={togetherTestid.challengeLiveRefusal}>
          {t(liveRefusal)}
        </p>
      )}
      {kind === "daily" ? (
        <>
          <p className="lobby-note">{t("A move every few days, on your own time. We'll tell you when it's your move.")}</p>
          <DailyFields pick={daily} disabled={sending} {...(onLeave === undefined ? {} : { onLeave })} />
        </>
      ) : null}
      {kind === "rush" ? <p className="lobby-note">{t("You both play the same Mixed Rush at the same time. The most solved wins. It moves no rating.")}</p> : null}
      {kind !== "live" ? null : (
        <fieldset className="lobby-modes">
          <legend className="lobby-modes__legend">{t("Mode")}</legend>
          {modes.map((option) => (
            <label key={option} className="lobby-mode" data-selected={option === mode ? "true" : "false"}>
              <input
                type="radio"
                name="together-challenge-mode"
                value={option}
                checked={option === mode}
                data-testid={challengeModeTestid(option)}
                onChange={() => {
                  setMode(option);
                  setError(null);
                }}
              />
              <span className="lobby-mode__text">
                <span className="lobby-mode__name">{t(MODE_WORDS[option])}</span>
              </span>
            </label>
          ))}
        </fieldset>
      )}

      {kind === "live" && mode === "jlards" ? (
        <>
          <p className="lobby-note">{t("No deck needed: you both start with the same small deck and buy the rest.")}</p>
          <ComplexityPicker
            value={complexity}
            disabled={sending}
            onChange={(picked) => {
              setComplexity(picked);
              writeComplexity(picked);
              setError(null);
            }}
          />
        </>
      ) : null}
      {kind === "live" && mode === "random" ? (
        <>
          <p className="lobby-note">{t("No deck needed: the server deals both of you one when the game starts.")}</p>
          <FormatPicker
            value={format}
            disabled={sending}
            testid={togetherTestid.challengeFormat}
            onChange={(pick) => {
              setFormat(pick);
              writePlayFormat(pick);
              setError(null);
            }}
          />
          <LeanSetPickerLazy
            value={lean}
            format={format}
            disabled={sending}
            testid={togetherTestid.challengeLean}
            onChange={(pick) => {
              setLean(pick);
              writePlayLean(pick);
              setError(null);
            }}
          />
        </>
      ) : null}
      {kind === "live" && bringsDeck(mode) && saved === null && loadFailure === null ? (
        <Skeleton variant="panel" label={t("Loading your decks…")} />
      ) : null}
      {kind === "live" && bringsDeck(mode) && loadFailure !== null ? (
        <LoadFailed
          compact
          alert
          what={t("Your decks didn't load.")}
          failure={loadFailure}
          retryTestId={togetherTestid.challengeDecksRetry}
          onRetry={() => {
            setLoadFailure(null);
            setDeckReads((before) => before + 1);
          }}
        />
      ) : null}
      {kind === "live" && mode === "bo1" && saved !== null ? (
        saved.decks.length === 0 ? (
          <p className="lobby-note">
            <a href={paths.decks} onClick={followInApp(paths.decks, onLeave)}>
              {t("Build a deck first")}
            </a>
          </p>
        ) : (
          <>
            <label className="together-pick">
              {t("Your deck")}
              <select
                className="lobby-select"
                data-testid={togetherTestid.challengeDeck}
                value={deckId ?? ""}
                onChange={(event) => {
                  setDeckId(event.target.value);
                  setError(null);
                }}
              >
                {saved.decks.map((deck) => (
                  <option key={deck.id} value={deck.id}>
                    {deck.name}
                  </option>
                ))}
              </select>
            </label>
          </>
        )
      ) : null}
      {kind === "live" && mode === "bo3" && saved !== null ? (
        saved.trios.length === 0 ? (
          <p className="lobby-note">
            <a href={paths.decks} onClick={followInApp(paths.decks, onLeave)}>
              {t("Build a trio first")}
            </a>
          </p>
        ) : (
          <>
            <label className="together-pick">
              {t("Your trio")}
              <select
                className="lobby-select"
                data-testid={togetherTestid.challengeTrio}
                value={trioId ?? ""}
                onChange={(event) => {
                  setTrioId(event.target.value);
                  setError(null);
                }}
              >
                {saved.trios.map((trio) => (
                  <option key={trio.id} value={trio.id}>
                    {trio.name}
                  </option>
                ))}
              </select>
            </label>
          </>
        )
      ) : null}

      {error === null ? null : (
        <p className="notice" data-testid={togetherTestid.challengeError} role="alert">
          {t(error)}
        </p>
      )}
    </Dialog>
  );
}
