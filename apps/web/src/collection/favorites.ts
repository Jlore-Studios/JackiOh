// R10043000: the heroes, playmats, backdrops and card backs an account marked as favorites, one of which the server draws
// for each game (`PUT /api/cosmetics/favorites`; `SeatPicks::draw` in crates/shared). The `cosmetics` settings group keeps
// its one pick a kind (cards/cosmetics.ts), and a kind's list counts only while that pick is on it, so a pick made where no
// favorites are known (an older tab, a pack's Equip) is worn every game. Nothing here draws: the client is told what a seat
// wears by its loadout (CLAUDE.md rule 7).

import { useCallback, useEffect, useRef, useState } from "react";

import { getFavorites, putFavorites } from "../net/api.ts";
import { attempt, messageOf } from "../net/errors.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { DECK_SLOT_KINDS, DEFAULT_CARD_COSMETICS, cosmeticsOf, writeCosmetics, type CardCosmetics } from "../cards/cosmetics.ts";

export const FAVORITE_KINDS = ["portrait", ...DECK_SLOT_KINDS] as const;
export type FavoriteKind = (typeof FAVORITE_KINDS)[number];

/** What the server answered, or what this screen has set since. */
export type FavoriteLists = Readonly<Record<string, readonly string[]>>;

/**
 * The ids of `kind` a game may bring, in the registry's order: its favorites while the pick is one of them, else the pick,
 * each owned; the kind's default where that leaves none, and no hero at all for an account that picked none.
 */
export function wornFavorites(kind: FavoriteKind, lists: FavoriteLists, picks: CardCosmetics, owns: (id: string) => boolean): readonly string[] {
  const pick = picks[kind];
  const marked = pick === undefined ? [] : lists[kind]?.includes(pick) === true ? lists[kind] : [pick];
  const worn = cosmeticsOf(kind).filter(({ id }) => marked.includes(id) && owns(id));
  if (worn.length > 0) return worn.map(({ id }) => id);
  return kind === "portrait" ? [] : [DEFAULT_CARD_COSMETICS[kind]];
}

/** `worn` with `id` marked, or let go; the last playmat, backdrop or card back let go is the default's place to take. */
export function toggledFavorite(kind: FavoriteKind, worn: readonly string[], id: string): readonly string[] {
  if (!worn.includes(id)) return [...worn, id];
  const left = worn.filter((one) => one !== id);
  return left.length > 0 || kind === "portrait" ? left : [DEFAULT_CARD_COSMETICS[kind]];
}

export type Favorites = {
  /** Null until the account's are read: nothing may be marked before, or a save would write over what is stored. */
  lists: FavoriteLists | null;
  failure: ReadFailure | null;
  retry: () => void;
  /** Wears `worn` of `kind`: one is worn every game, several are drawn from. */
  wear: (kind: FavoriteKind, worn: readonly string[], picks: CardCosmetics) => void;
  /** Why the last save was refused, in the server's words; the marks are then back as they were. */
  refusal: string | null;
};

const NONE: FavoriteLists = Object.freeze({});

/** The account's favorites; with no token (signed out) none, and none read. */
export function useFavorites(token: string | null): Favorites {
  const [held, setHeld] = useState<{ token: string; lists: FavoriteLists } | null>(null);
  const [failure, setFailure] = useState<ReadFailure | null>(null);
  const [refusal, setRefusal] = useState<string | null>(null);
  const [tries, setTries] = useState(0);
  /** What the server holds as far as this screen knows, and how many saves of a kind it still waits on. */
  const stored = useRef<FavoriteLists>(NONE);
  const waiting = useRef(new Map<FavoriteKind, number>());
  const queue = useRef<Promise<void>>(Promise.resolve());

  useEffect(() => {
    if (token === null) return undefined;
    let current = true;
    attempt(() => getFavorites(token)).then(
      ({ favorites }) => {
        if (!current) return;
        stored.current = favorites;
        setHeld({ token, lists: favorites });
        setFailure(null);
      },
      (cause: unknown) => {
        if (current) setFailure(readFailureOf(cause));
      },
    );
    return () => {
      current = false;
    };
  }, [token, tries]);

  const lists = token === null ? NONE : held !== null && held.token === token ? held.lists : null;

  const wear = useCallback(
    (kind: FavoriteKind, worn: readonly string[], picks: CardCosmetics): void => {
      if (token === null || lists === null) return;
      const pick = picks[kind];
      const next = pick !== undefined && worn.includes(pick) ? pick : (worn[0] ?? null);
      if (next !== (pick ?? null)) writeCosmetics({ [kind]: next });
      const ids = worn.length > 1 ? worn : [];
      const before = lists[kind] ?? [];
      if (ids.length === 0 && before.length === 0) return;
      setRefusal(null);
      setHeld({ token, lists: { ...lists, [kind]: ids } });
      waiting.current.set(kind, (waiting.current.get(kind) ?? 0) + 1);
      // One save at a time, in the order pressed, so the last press is what the account keeps.
      queue.current = queue.current
        .then(() => putFavorites(token, kind, ids))
        .then(
          () => {
            stored.current = { ...stored.current, [kind]: ids };
          },
          (cause: unknown) => {
            setRefusal(messageOf(cause));
          },
        )
        .then(() => {
          const left = (waiting.current.get(kind) ?? 1) - 1;
          waiting.current.set(kind, left);
          if (left > 0) return;
          const kept = stored.current[kind] ?? [];
          setHeld((now) => (now === null || now.token !== token ? now : { token, lists: { ...now.lists, [kind]: kept } }));
        });
    },
    [token, lists],
  );

  return {
    lists,
    failure: lists === null ? failure : null,
    retry: () => {
      setFailure(null);
      setTries((count) => count + 1);
    },
    wear,
    refusal,
  };
}
