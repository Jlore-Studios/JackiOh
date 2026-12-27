// The saved decks the practice and Assault deck pickers offer, read by one loader so the two agree on what a
// deck brings (R9486000), apart from `PracticeSetup.tsx` so the Assault takes no component or stylesheet of
// practice's setup screen.

import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";

import { deckCosmeticsOf } from "../cards/cosmetics.ts";
import { getDecks, type DecksResponse } from "../net/api.ts";
import { readFailureOf, type Account } from "../net/gate.ts";
import type { SavedDecks } from "./PracticeSetup.tsx";

/** From the decks last read for `token` (`loaded`, null until a read answers); `retry` reads them again. */
function savedDecksFor(
  account: Account,
  token: string | null,
  loaded: { token: string; saved: SavedDecks } | null,
  retry: () => void,
): SavedDecks {
  switch (account.kind) {
    case "loading":
      return { kind: "checking" };
    case "anonymous":
      return { kind: "anonymous" };
    case "error":
      return account.retry === undefined
        ? { kind: "unavailable" }
        : { kind: "unavailable", retry: account.retry, retryAfterMs: account.retryAfterMs };
    case "ready":
      if (token === null) return { kind: "inactive" };
      if (loaded === null || loaded.token !== token) return { kind: "checking" };
      return loaded.saved.kind === "unavailable" ? { ...loaded.saved, retry } : loaded.saved;
  }
}

/** An active account's saved decks (R250), or why there are none, so a signed-in player is never told to sign in. */
export function useSavedDecks(
  account: Account,
  loadDecks: (token: string) => Promise<DecksResponse> = getDecks,
): SavedDecks {
  const [loaded, setLoaded] = useState<{ token: string; saved: SavedDecks } | null>(null);
  const [attempt, setAttempt] = useState(0);
  const token = account.kind === "ready" && account.me.profile.status === "active" ? account.token : null;
  const load = useRef(loadDecks);
  useLayoutEffect(() => {
    load.current = loadDecks;
  }, [loadDecks]);

  useEffect(() => {
    if (token === null) return;
    let canceled = false;
    let pending: Promise<DecksResponse>;
    try {
      pending = load.current(token);
    } catch (cause) {
      pending = Promise.reject(cause instanceof Error ? cause : new Error(String(cause)));
    }
    pending.then(
      (response) => {
        if (canceled) return;
        const decks = response.decks;
        const saved: SavedDecks =
          Array.isArray(decks) && decks.length > 0
            ? {
                kind: "ready",
                // R1297000: a deck's own playmat, backdrop and card back ride with it.
                decks: decks.map((deck) => {
                  const cosmetics = deckCosmeticsOf(deck);
                  return {
                    id: deck.id,
                    name: deck.name,
                    cards: [...deck.cards],
                    portrait: deck.portrait ?? null,
                    ...(cosmetics === null ? {} : { cosmetics }),
                  };
                }),
              }
            : { kind: "none" };
        setLoaded({ token, saved });
      },
      (cause: unknown) => {
        // A failed read offers no saved decks, and says so; Try again reads them again (#1691).
        if (canceled) return;
        const { retryAfterMs } = readFailureOf(cause);
        setLoaded({
          token,
          saved: retryAfterMs === undefined ? { kind: "unavailable" } : { kind: "unavailable", retryAfterMs },
        });
      },
    );
    return () => {
      canceled = true;
    };
  }, [token, attempt]);

  const retry = useCallback((): void => {
    setLoaded(null);
    setAttempt((before) => before + 1);
  }, []);

  return savedDecksFor(account, token, loaded, retry);
}
