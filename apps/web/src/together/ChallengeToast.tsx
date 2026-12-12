// The challenge toast (#936, B57; #1831): mounted once in the shell (`main.tsx`), it reads the open
// challenges every `SOCIAL_POLL_MS` while the tab holds a session (`socialPoll.ts`, the one read the
// Friends button's badge and Play together share).
//
// AN INCOMING CHALLENGE is a toast with its mode and a picker of the player's deck (or trio), starting on the
// last one used (`challengeChoice.ts`); for All random, "More cards from" (R924000) on the device's online
// pick (R2031000), shown once the engine is in (#778). Accept joins the room by its code, which accepts the
// challenge (B49), in one press (R1831000). A screen holding unsaved work asks first (R1754000). A
// refused join is shown in the server's words, with "Open in lobby", which opens the room's `/lobby/:code` (R3730006).
// R3729002: "Later" hides the toast alone; the challenge stays in the bell's inbox (`inbox/`) until it is
// answered or lapses, and the toast comes back for a challenge only when it is a new one.
//
// AN OUTGOING CHALLENGE is followed: a challenge is a room, so the challenger's game starts when the
// friend joins it, wherever the challenger is. While one is open (`follow.ts`), each read also asks
// `/api/auth/me` for a live game, and the toast announces it as a pairing is announced (R765).
//
// Nothing here is a rule (CLAUDE.md rule 7): whom a player may challenge, whether a deck may be played,
// and when a challenge lapses are the server's. A session the server refuses outright is not asked again
// until the tab holds another one.

import { useEffect, useRef, useState, type ReactElement } from "react";

import { MATCH_FOUND_NAV_DELAY_MS } from "@jackioh/server-config";
import { FORMAT_ALL, isFormatPick, leanInFormat, type FormatPick, type LeanPick } from "@jackioh/shared";

import { FormatPicker } from "../game/FormatPicker.tsx";
import { LeanSetPickerLazy } from "../game/LeanSetPickerLazy.tsx";
import { readPlayLean, writePlayLean } from "../game/playLean.ts";
import { t, useLocale } from "../i18n/i18n.ts";
import { getLobby } from "../lobby/api.ts";
import { getDecks, getMe, joinRoom, type ModeChoice } from "../net/api.ts";
import { withSession } from "../net/gate.ts";
import { liveGameOf, type LiveGame } from "../net/liveGame.ts";
import { currentPath, leaveFirst, navigate } from "../net/navigate.ts";
import { lobbyLinkPath } from "../net/roomLink.ts";
import { declineChallenge, type Challenge } from "../net/social.ts";
import { QueueFound } from "../routes/GameBanner.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import {
  choiceOf,
  pickDeck,
  pickTrio,
  readChallengeChoice,
  rememberChallengeChoice,
} from "./challengeChoice.ts";
import { gameAfterJoin, type SavedPicks } from "./challengeAnswer.ts";
import { followingChallenge, stopFollowingChallenge } from "./follow.ts";
import { reloadSocial, useSocialPoll } from "./socialPoll.ts";
import { challengeToastTestid } from "./testids.ts";
import { MODE_WORDS, Named } from "./words.tsx";
import { messageOf } from "../net/errors.ts";

import "./together.css";

/** Adds `id` to a set without changing the one React holds. */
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
  /** R3729002: challenges whose toast the player sent away with Later; the inbox still lists them. */
  const [hidden, setHidden] = useState<ReadonlySet<string>>(() => new Set());
  const [declining, setDeclining] = useState<string | null>(null);
  const [joining, setJoining] = useState<string | null>(null);
  /** The challenge whose join the server refused, whose `error` it is. */
  const [refusedId, setRefusedId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [found, setFound] = useState<LiveGame | null>(null);
  /** The player's decks and trios; null until read. */
  const [saved, setSaved] = useState<SavedPicks | "failed" | null>(null);
  /** The deck or trio picked in a toast, by challenge; until then the one last used. */
  const [picks, setPicks] = useState<Readonly<Record<string, string>>>({});
  /** R2031000: the "More cards from" pick made in a toast, by challenge; until then the device's online pick. */
  const [leans, setLeans] = useState<Readonly<Record<string, LeanPick | null>>>({});
  /** R6371000: the challenger's Format pick, by challenge, read from its room; absent until read. */
  const [formats, setFormats] = useState<Readonly<Record<string, FormatPick>>>({});
  /** The last read held an open challenge of the player's own. */
  const hadOutgoing = useRef(false);

  const shown = social.incoming.filter((challenge) => !answered.has(challenge.challengeId) && !hidden.has(challenge.challengeId));
  const needsDecks = shown.some((challenge) => challenge.mode !== "random");
  // R6371000: the format of each All random challenge shown, read once from its room (`/api/social` names none).
  const unread = shown
    .filter((challenge) => challenge.mode === "random" && formats[challenge.challengeId] === undefined)
    .map((challenge) => `${challenge.challengeId}:${challenge.roomCode}`)
    .join(" ");
  useEffect(() => {
    let canceled = false;
    for (const entry of unread === "" ? [] : unread.split(" ")) {
      const [challengeId = "", roomCode = ""] = entry.split(":");
      const keep = (format: FormatPick): void => {
        if (!canceled) setFormats((before) => ({ ...before, [challengeId]: format }));
      };
      getLobby(roomCode).then(
        (room) => {
          keep(room.kind === "room" && isFormatPick(room.format) && room.format !== "random" ? room.format : FORMAT_ALL);
        },
        // The server's read is its own; a room that cannot be read plays All sets as far as this toast knows.
        () => {
          keep(FORMAT_ALL);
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
  useEffect(() => {
    if (!needsDecks) return;
    let canceled = false;
    withSession(getDecks).then(
      (answer) => {
        if (!canceled) setSaved({ decks: answer.decks, trios: answer.trios });
      },
      () => {
        if (!canceled) setSaved("failed");
      },
    );
    return () => {
      canceled = true;
    };
  }, [needsDecks]);

  // Each read of the challenges, while one of the player's own is open (or was just sent), asks for a
  // game the friend's join may have started. An accepted challenge is no longer open, so the read after
  // the join no longer lists it; one sent since the last read is not listed yet either (`follow.ts`).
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

  useEffect(() => {
    if (found === null) return;
    const timer = window.setTimeout(() => {
      setFound(null);
      navigate(found.path);
    }, MATCH_FOUND_NAV_DELAY_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [found]);

  /** The id of the deck (Best of 1) or trio (Conquest) picked for `challenge`, null while there is none to pick. */
  const pickedFor = (challenge: Challenge): string | null => {
    if (saved === null || saved === "failed" || challenge.mode === "random") return null;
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

  /** Joins with `choice` and takes the player to its game (R1831000). */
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

  /** The way in when the toast cannot join: the room's lobby screen, which joins it with a pick (R3730006). */
  const openInLobby = (challenge: Challenge): void => {
    setError(null);
    setRefusedId(null);
    const target = lobbyLinkPath(challenge.roomCode);
    // R1754000: a page holding unsaved work may hold the move; until the player goes, the toast stays to be accepted again.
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
      <div className="challenge-toasts" aria-live="polite">
        {shown.map((challenge) => {
          const id = challenge.challengeId;
          const pick = pickedFor(challenge);
          const format = formats[id] ?? FORMAT_ALL;
          // R6371000: a lean outside the challenger's format is left out; Accept sends no format of its own (the room's host's plays).
          const lean = challenge.mode === "random" ? leanFor(challenge) : null;
          const choice = choiceOf(challenge.mode, pick, pick, leanInFormat(lean, format));
          const list = saved === null || saved === "failed" ? [] : challenge.mode === "bo3" ? saved.trios : saved.decks;
          const busy = joining === id || declining === id;
          const lobby = refusedId === id || (challenge.mode !== "random" && saved !== null && choice === null);
          return (
            <section
              key={id}
              className="notice challenge-toast"
              data-testid={challengeToastTestid.toast}
              data-challenge-id={id}
              data-room-code={challenge.roomCode}
              data-mode={challenge.mode}
              aria-label={t("Challenge")}
            >
              <p className="challenge-toast__text">
                <Named
                  text={t("{name} challenges you to {mode}.", { mode: t(MODE_WORDS[challenge.mode]) })}
                  name={challenge.from.username}
                />
              </p>
              {challenge.mode !== "random" && saved === null ? (
                <Skeleton variant="panel" label={t("Loading your decks…")} />
              ) : null}
              {challenge.mode !== "random" && list.length > 0 && pick !== null ? (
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
              {challenge.mode === "random" && formats[id] !== undefined ? (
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
              <div className="challenge-toast__actions">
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
                  data-testid={challengeToastTestid.decline}
                  disabled={busy}
                  aria-busy={declining === id}
                  onClick={() => {
                    decline(challenge);
                  }}
                >
                  {t("Decline")}
                </button>
                <button
                  type="button"
                  className="link-button"
                  data-testid={challengeToastTestid.later}
                  disabled={busy}
                  onClick={() => {
                    setHidden((ids) => including(ids, id));
                  }}
                >
                  {t("Later")}
                </button>
              </div>
            </section>
          );
        })}
        {error === null || refusedId !== null || shown.length === 0 ? null : (
          <p className="notice challenge-toast challenge-toast--error" data-testid={challengeToastTestid.error} role="alert">
            {t(error)}
          </p>
        )}
      </div>
      <QueueFound game={found} />
    </>
  );
}
