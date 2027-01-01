// The challenge toast (#936, B57; #1831), mounted once in the shell (`main.tsx`), reads the open challenges
// every `SOCIAL_POLL_MS` (`socialPoll.ts`).
//
// AN INCOMING CHALLENGE is a toast with its mode and a deck (or trio) picker on the last one used
// (`challengeChoice.ts`); for All random, "More cards from" (R924000) on the device's online pick (R2031000),
// once the engine is in (#778). Accept joins the room by its code, which accepts the challenge (B49), in one
// press (R1831000); unsaved work asks first (R1754000). A refused join shows the server's words and "Open in
// lobby" (R3730006). R3729002: Later, the card's ✕, hides the toast alone; the challenge stays in the inbox.
// R7325000: each, and a refused answer, is a card of the one stack.
//
// AN OUTGOING CHALLENGE is followed: the challenger's game starts when the friend joins, wherever they are,
// so while one is open (`follow.ts`) each read asks `/api/auth/me` for a live game (R765).
//
// Nothing here is a rule (rule 7): whom one may challenge, which decks, and lapsing are the server's.

import { useCallback, useEffect, useRef, useState, type ReactElement } from "react";
import { JLARDS_COMPLEXITY_DEFAULT } from "@jackioh/engine/config";
import { FORMAT_ALL, isFormatPick, leanInFormat, type FormatPick, type LeanPick } from "@jackioh/shared";

import { ComplexityLine } from "../jlards/ComplexityPicker.tsx";
import { FormatPicker } from "../game/FormatPicker.tsx";
import { LeanSetPickerLazy } from "../game/LeanSetPickerLazy.tsx";
import { readPlayLean, writePlayLean } from "../game/playLean.ts";
import { t, useLocale } from "../i18n/i18n.ts";
import { getLobby } from "../lobby/api.ts";
import { bringsDeck, getDecks, getMe, joinRoom, type ModeChoice } from "../net/api.ts";
import { readFailureOf, withSession, type ReadFailure } from "../net/gate.ts";
import { liveGameOf, type LiveGame } from "../net/liveGame.ts";
import { currentPath, leaveFirst, navigate } from "../net/navigate.ts";
import { useFoundNavigation } from "../net/useFoundNavigation.ts";
import { lobbyLinkPath } from "../net/roomLink.ts";
import { declineChallenge, type Challenge } from "../net/social.ts";
import { QueueFound } from "../routes/GameBanner.tsx";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { Toast } from "../toast/Toast.tsx";
import {
  choiceOf,
  pickDeck,
  pickTrio,
  readChallengeChoice,
  rememberChallengeChoice,
} from "./challengeChoice.ts";
import { gameAfterJoin, type SavedPicks } from "./challengeAnswer.ts";
import { followingChallenge, stopFollowingChallenge } from "./follow.ts";
import { RushChallenges } from "./RushChallenges.tsx";
import { reloadSocial, useSocialPoll } from "./socialPoll.ts";
import { challengeToastTestid } from "./testids.ts";
import { MODE_WORDS, Named } from "./words.tsx";
import { AutomatedBadge } from "../bots/AutomatedBadge.tsx";
import { messageOf } from "../net/errors.ts";

import "./together.css";

/** What a challenge's room says its game plays; `complexity` is null where the room could not be read. */
type RoomSays = { format: FormatPick; complexity: number | null };

function including(ids: ReadonlySet<string>, id: string): ReadonlySet<string> {
  const next = new Set(ids);
  next.add(id);
  return next;
}

export function ChallengeToast(): ReactElement {
  useLocale();
  const social = useSocialPoll();
  /** Challenges this tab has answered: gone from the toast before the server's next read says so. */
  const [answered, setAnswered] = useState<ReadonlySet<string>>(() => new Set());
  /** R3729002: sent away with Later; the inbox still lists them. */
  const [hidden, setHidden] = useState<ReadonlySet<string>>(() => new Set());
  const [declining, setDeclining] = useState<string | null>(null);
  const [joining, setJoining] = useState<string | null>(null);
  /** The challenge whose join the server refused, whose `error` it is. */
  const [refusedId, setRefusedId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [found, setFound] = useState<LiveGame | null>(null);
  const [saved, setSaved] = useState<SavedPicks | "failed" | null>(null);
  /** Why the decks would not read, with any rate-limit wait: the failed state's while `saved` is `"failed"`. */
  const [decksFailure, setDecksFailure] = useState<ReadFailure | null>(null);
  /** Try again: each press reads the decks once more. */
  const [deckReads, setDeckReads] = useState(0);
  const [picks, setPicks] = useState<Readonly<Record<string, string>>>({});
  /** R2031000: the "More cards from" pick made in a toast, by challenge; until then the device's online pick. */
  const [leans, setLeans] = useState<Readonly<Record<string, LeanPick | null>>>({});
  /** What the challenger set, by challenge, read from its room; absent until read. */
  const [rooms, setRooms] = useState<Readonly<Record<string, RoomSays>>>({});
  /** The last read held an open challenge of the player's own. */
  const hadOutgoing = useRef(false);

  const shown = social.incoming.filter((challenge) => !answered.has(challenge.challengeId) && !hidden.has(challenge.challengeId));
  const needsDecks = shown.some((challenge) => bringsDeck(challenge.mode));
  // R6371000, R10807001: the format of each All random challenge shown and the level of each Jlore Jlards one, read once
  // from its room (`/api/social` names neither).
  const unread = shown
    .filter((challenge) => (challenge.mode === "random" || challenge.mode === "jlards") && rooms[challenge.challengeId] === undefined)
    .map((challenge) => `${challenge.challengeId}:${challenge.roomCode}`)
    .join(" ");
  useEffect(() => {
    let canceled = false;
    for (const entry of unread === "" ? [] : unread.split(" ")) {
      const [challengeId = "", roomCode = ""] = entry.split(":");
      const keep = (says: RoomSays): void => {
        if (!canceled) setRooms((before) => ({ ...before, [challengeId]: says }));
      };
      getLobby(roomCode).then(
        (room) => {
          const open = room.kind === "room" ? room : null;
          keep({
            format: open !== null && isFormatPick(open.format) ? open.format : FORMAT_ALL,
            complexity: open === null ? null : (open.complexity ?? JLARDS_COMPLEXITY_DEFAULT),
          });
        },
        // The server's read is its own; a room that cannot be read plays All sets as far as this toast knows.
        () => {
          keep({ format: FORMAT_ALL, complexity: null });
        },
      );
    }
    return () => {
      canceled = true;
    };
  }, [unread]);

  // A toast that needs a deck reads the player's decks as it appears, and again for the next one:
  // gone, it drops what it read.
  if (!needsDecks && saved !== null) setSaved(null);
  if (!needsDecks && decksFailure !== null) setDecksFailure(null);
  useEffect(() => {
    if (!needsDecks) return;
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
  }, [needsDecks, deckReads]);

  /** R1831000: Try again reads the decks once more; the remembered pick comes back with them. */
  const retryDecks = (): void => {
    setSaved(null);
    setDecksFailure(null);
    setDeckReads((reads) => reads + 1);
  };

  // While a challenge of the player's own is open or just sent, each read asks for a game the friend's join
  // may have started: an accepted challenge, or one sent since the last read, is not listed (`follow.ts`).
  useEffect(() => {
    if (social.challengeReads === 0 || social.refused) {
      hadOutgoing.current = false;
      return;
    }
    const ours = social.outgoing.length > 0;
    const watching = hadOutgoing.current || ours || followingChallenge();
    hadOutgoing.current = ours;
    if (!watching) return;
    let canceled = false;
    withSession(getMe).then(
      (me) => {
        if (canceled) return;
        const game = liveGameOf(me);
        if (game === null) return;
        stopFollowingChallenge();
        if (currentPath() === game.path) return;
        setFound((current) => current ?? game);
      },
      () => undefined,
    );
    return () => {
      canceled = true;
    };
  }, [social.challengeReads, social.outgoing, social.refused]);

  // The beat so the found game paints before the move (§9.4): one navigation per path.
  const clearFound = useCallback((): void => {
    setFound(null);
  }, []);
  useFoundNavigation(found?.path ?? null, clearFound);

  const pickedFor = (challenge: Challenge): string | null => {
    if (saved === null || saved === "failed" || !bringsDeck(challenge.mode)) return null;
    const remembered = readChallengeChoice();
    const chosen = picks[challenge.challengeId];
    if (challenge.mode === "bo3") return pickTrio(saved.trios, chosen ?? remembered.trioId)?.id ?? null;
    return pickDeck(saved.decks, chosen ?? remembered.deckId)?.id ?? null;
  };

  /** R2031000: the pick an All random `challenge` joins with, read afresh until one is made in its toast. */
  const leanFor = (challenge: Challenge): LeanPick | null => {
    const chosen = leans[challenge.challengeId];
    return chosen === undefined ? readPlayLean() : chosen;
  };

  /** R1831000: joins and takes the player to its game. */
  const join = (challenge: Challenge, choice: ModeChoice): void => {
    if (joining !== null) return;
    setJoining(challenge.challengeId);
    setError(null);
    setRefusedId(null);
    withSession((token) => joinRoom(token, challenge.roomCode, choice))
      .then(
        (answer) => {
          rememberChallengeChoice(choice, false);
          setAnswered((ids) => including(ids, challenge.challengeId));
          reloadSocial();
          // The player let any unsaved work go before the join (`leaveFirst`).
          navigate(gameAfterJoin(answer), { force: true });
        },
        (cause: unknown) => {
          setError(messageOf(cause));
          setRefusedId(challenge.challengeId);
        },
      )
      .finally(() => {
        setJoining(null);
      });
  };

  /** When the toast cannot join: the room's lobby screen joins with a pick (R3730006). */
  const openInLobby = (challenge: Challenge): void => {
    setError(null);
    setRefusedId(null);
    const target = lobbyLinkPath(challenge.roomCode);
    // R1754000: unsaved work may hold the move; until the player goes, the toast stays.
    if (navigate(target)) setAnswered((ids) => including(ids, challenge.challengeId));
  };

  const decline = (challenge: Challenge): void => {
    setDeclining(challenge.challengeId);
    setError(null);
    setRefusedId(null);
    declineChallenge(challenge.challengeId)
      .then(
        () => {
          setAnswered((ids) => including(ids, challenge.challengeId));
          reloadSocial();
        },
        (cause: unknown) => {
          setError(messageOf(cause));
        },
      )
      .finally(() => {
        setDeclining(null);
      });
  };

  return (
    <>
      {shown.map((challenge) => {
        const id = challenge.challengeId;
        const pick = pickedFor(challenge);
        const says = rooms[id];
        const format = says?.format ?? FORMAT_ALL;
        const complexity = says?.complexity ?? null;
        // R6371000: a lean outside the challenger's format is left out; Accept sends no format of its own (the room's host's plays).
        const lean = challenge.mode === "random" ? leanFor(challenge) : null;
        // R10807001: nobody accepts a game of Jlore Jlards without having been told its level: until its room says it there is
        // no Accept, and where it never does the lobby tells it.
        const untold = challenge.mode === "jlards" && complexity === null;
        const choice = untold ? null : choiceOf(challenge.mode, pick, pick, leanInFormat(lean, format));
        const list = saved === null || saved === "failed" ? [] : challenge.mode === "bo3" ? saved.trios : saved.decks;
        const busy = joining === id || declining === id;
        const lobby = refusedId === id || (untold && says !== undefined) || (bringsDeck(challenge.mode) && saved !== null && choice === null);
        return (
          <Toast
            key={id}
            kind="challenge"
            label={t("Challenge")}
            testid={challengeToastTestid.toast}
            data={{ "data-challenge-id": id, "data-room-code": challenge.roomCode, "data-mode": challenge.mode }}
            title={
              <>
                <Named text={t("{name} challenges you to {mode}.", { mode: t(MODE_WORDS[challenge.mode]) })} name={challenge.from.username} />
                {/* R7862008: accepting a bot's challenge is consent, so it says it is one. */}
                <AutomatedBadge automated={challenge.fromBot !== undefined} owner={challenge.fromBot?.ownerUsername} />
              </>
            }
            actions={
              <>
                {choice === null ? null : (
                  <button
                    type="button"
                    className="button-primary"
                    data-testid={challengeToastTestid.accept}
                    disabled={busy}
                    aria-busy={joining === id}
                    onClick={() => {
                      // R1754000: unsaved work may hold the join; until the player goes, the toast stays.
                      leaveFirst(() => {
                        join(challenge, choice);
                      });
                    }}
                  >
                    {t("Accept")}
                  </button>
                )}
                {lobby ? (
                  <button
                    type="button"
                    className={choice === null ? "button-primary" : "button-secondary"}
                    data-testid={challengeToastTestid.lobby}
                    data-route={lobbyLinkPath(challenge.roomCode)}
                    disabled={busy}
                    onClick={() => {
                      openInLobby(challenge);
                    }}
                  >
                    {t("Open in lobby")}
                  </button>
                ) : null}
                <button
                  type="button"
                  className="button-secondary"
                  data-testid={challengeToastTestid.decline}
                  disabled={busy}
                  aria-busy={declining === id}
                  onClick={() => {
                    decline(challenge);
                  }}
                >
                  {t("Decline")}
                </button>
              </>
            }
            // R3729002: the ✕ is Later: it sends the toast away alone, and the challenge stays in the inbox.
            dismissTestid={challengeToastTestid.later}
            busy={busy}
            onDismiss={() => {
              setHidden((ids) => including(ids, id));
            }}
          >
            {bringsDeck(challenge.mode) && saved === null ? <Skeleton variant="panel" label={t("Loading your decks…")} /> : null}
            {bringsDeck(challenge.mode) && saved === "failed" && decksFailure !== null ? (
              <LoadFailed
                compact
                what={t("Your decks didn't load.")}
                failure={decksFailure}
                testId={challengeToastTestid.decksFailed}
                retryTestId={challengeToastTestid.decksRetry}
                onRetry={retryDecks}
              />
            ) : null}
            {bringsDeck(challenge.mode) && list.length > 0 && pick !== null ? (
              <label className="challenge-toast__pick">
                {challenge.mode === "bo3" ? t("Your trio") : t("Your deck")}
                <select
                  className="lobby-select"
                  data-testid={challengeToastTestid.deck}
                  value={pick}
                  disabled={busy}
                  onChange={(event) => {
                    const value = event.target.value;
                    setPicks((before) => ({ ...before, [id]: value }));
                  }}
                >
                  {list.map((entry) => (
                    <option key={entry.id} value={entry.id}>
                      {entry.name}
                    </option>
                  ))}
                </select>
              </label>
            ) : null}
            {challenge.mode === "jlards" && complexity !== null ? <ComplexityLine complexity={complexity} /> : null}
            {challenge.mode === "random" && says !== undefined ? (
              <FormatPicker value={format} disabled testid={challengeToastTestid.format} onChange={() => undefined} />
            ) : null}
            {challenge.mode === "random" ? (
              <LeanSetPickerLazy
                value={lean}
                format={format}
                disabled={busy}
                testid={challengeToastTestid.lean}
                onChange={(next) => {
                  setLeans((before) => ({ ...before, [id]: next }));
                  writePlayLean(next);
                }}
              />
            ) : null}
            {refusedId === id && error !== null ? (
              <p className="challenge-toast__refusal" data-testid={challengeToastTestid.error} role="alert">
                {t(error)}
              </p>
            ) : null}
          </Toast>
        );
      })}
      {error === null || refusedId !== null || shown.length === 0 ? null : (
        <Toast
          kind="error"
          testid={challengeToastTestid.error}
          title={t(error)}
          onDismiss={() => {
            setError(null);
          }}
        />
      )}
      <RushChallenges social={social} />
      <QueueFound game={found} />
    </>
  );
}
