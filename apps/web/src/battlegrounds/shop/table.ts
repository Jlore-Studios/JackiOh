// What the shop's parts share: the view, what is chosen or aimed, and the ways to act on it. `ShopScreen.tsx` fills it
// from `useShopTable` and each part reads it with `useShop`. The crate answers every action, a refusal in words.

import { createContext, useContext, useEffect, useState } from "react";

import type { BgAction, BgCardView, BgHero, BgRivalView, BgView } from "@jackioh/run";

import { FUSED_SHOWN_MS } from "../config.ts";
import { bgContent, bgEntry } from "../content.ts";
import {
  aimedAction,
  fusedInto,
  isFree,
  placeOf,
  placesOnto,
  planMove,
  rowsOf,
  sourceOf,
  type BgAim,
  type BgMove,
  type BgPlace,
  type BgRow,
  type BgSource,
} from "../moves.ts";
import { useBattlegrounds, type BgRefusal } from "../store.ts";
import { hintOf, type Hint } from "./hints.ts";

/** What a drag calls the hero power. */
export const POWER = "power";

/** A selected card, by where it was: once it has moved, nothing is selected. */
type Chosen = { uid: number; on: BgSource["on"] };

/** An aim is dropped with its round, its card, or the lane it was for. */
type Aiming = { aim: BgAim; round: number; powerUses: number };

export type CardSource = Exclude<BgSource, { on: "power" }>;

export type ShopTable = {
  view: BgView;
  own: BgView["own"];
  deadline: number | null;
  me: BgRivalView | undefined;
  hero: BgHero | undefined;
  /** The card chosen by a press. */
  carried: CardSource | null;
  /** What the open places glow for: the card a drag holds, else the chosen one. */
  held: BgSource | null;
  aim: BgAim | null;
  targets: readonly number[];
  /** The cards drawn lit: a lifted card's own, else `targets`. */
  lit: readonly number[];
  /** A spell from the hand is in the air, which the whole field takes (R10225000). */
  fieldLit: boolean;
  /** The Radiant copies just made, for a moment. */
  fused: readonly BgCardView[];
  hint: Hint;
  refused: BgRefusal | null;
  send: (action: BgAction) => void;
  make: (move: BgMove | null) => void;
  /** Puts down what is chosen or aimed. */
  put: () => void;
  /** Puts the refusal away, read in another place. */
  hush: () => void;
  /** A press on a card: the target being chosen, the place the chosen one goes, or the next one chosen. */
  press: (card: BgCardView) => void;
  lift: (what: string | null) => void;
  drop: (what: string, where: string) => void;
};

export const ShopContext = createContext<ShopTable | null>(null);

export function useShop(): ShopTable {
  const table = useContext(ShopContext);
  if (table === null) throw new Error("useShop() needs a ShopContext above it");
  return table;
}

/** `data-bg-drop`'s words back into a place: a row and its lane, the side they are on, or the tavern or hand and the card under the pointer, if any. */
function dropPlace(where: string): BgPlace {
  const [on, number] = where.split("-");
  if (on === "units" || on === "backrow") return { on, lane: Number(number) };
  if (on !== "tavern" && on !== "hand") return { on: "side" };
  return { on, ...(number === undefined ? {} : { uid: Number(number) }) };
}

function stillAims(view: BgView, aiming: Aiming | null): BgAim | null {
  if (aiming === null || aiming.round !== view.round) return null;
  const { aim } = aiming;
  if (aim.on === "power") return aiming.powerUses === view.own.powerUses && view.own.powerRefusal === undefined ? aim : null;
  const held = view.own.hand.some((card) => card.uid === aim.uid);
  return held && (aim.lane === undefined || isFree(view, aim.lane)) ? aim : null;
}

/** The cards `aim` may choose, wherever they are. */
function targetsOf(view: BgView, aim: BgAim): readonly number[] {
  if (aim.on === "power") return view.own.powerTargets ?? [];
  return view.own.hand.find((card) => card.uid === aim.uid)?.targets ?? [];
}

/** The Units a card chosen in hand goes onto: a spell's targets, or those an Equip card may join (R9252000). */
function joinedBy(card: BgCardView): readonly number[] {
  return (bgEntry(card.id ?? "")?.kind === "spell" ? card.targets : card.hosts) ?? [];
}

export function carriedBy(view: BgView, what: string): BgSource | null {
  return what === POWER ? { on: "power" } : sourceOf(view, Number(what));
}

/** The rows a dragged card from the hand may go to, none for anything else. */
export function heldRows(view: BgView, what: string): readonly BgRow[] {
  const source = carriedBy(view, what);
  return source?.on === "hand" ? rowsOf(view, source.card) : [];
}

export function useShopTable(): ShopTable {
  const { view, act, deadline, refusal, rewinds = 0 } = useBattlegrounds();
  const { own } = view;
  const [chosen, setChosen] = useState<Chosen | null>(null);
  const [aiming, setAiming] = useState<Aiming | null>(null);
  const [lifted, setLifted] = useState<string | null>(null);
  /** The refusal already read: choosing anything else puts it away. */
  const [heard, setHeard] = useState<BgRefusal | null>(null);
  const [seen, setSeen] = useState({ view, rewinds });
  const [fused, setFused] = useState<readonly BgCardView[]>([]);

  // R9260002: plain copies leave and a Radiant one comes, seen by the two views, whatever made it happen.
  if (seen.view !== view) {
    setSeen({ view, rewinds });
    const back = seen.rewinds !== rewinds;
    const made = back ? [] : fusedInto(seen.view, view);
    if (made.length > 0 || (back && fused.length > 0)) setFused(made);
    // R9974000: after a rewind a card's number may be another's.
    if (back) {
      setChosen(null);
      setAiming(null);
    }
  }
  useEffect(() => {
    if (fused.length === 0) return undefined;
    const timer = setTimeout(() => {
      setFused([]);
    }, FUSED_SHOWN_MS);
    return () => {
      clearTimeout(timer);
    };
  }, [fused]);

  const aim = stillAims(view, aiming);
  const found = chosen === null || aim !== null ? null : sourceOf(view, chosen.uid);
  const carried = found !== null && found.on !== "power" && found.on === chosen?.on ? found : null;
  const targets = aim !== null ? targetsOf(view, aim) : carried?.on === "hand" ? joinedBy(carried.card) : [];
  const me = view.seats[view.seat];
  const flying = lifted === null ? null : carriedBy(view, lifted);
  const flyingHand = flying?.on === "hand" ? flying.card : null;

  function put(): void {
    setChosen(null);
    setAiming(null);
    setHeard(refusal);
  }
  function send(action: BgAction): void {
    setAiming(null);
    act(action);
  }
  function make(move: BgMove | null): void {
    if (move === null) return;
    if (move.do === "act") {
      send(move.action);
      return;
    }
    put();
    setAiming({ aim: move.aim, round: view.round, powerUses: own.powerUses });
  }
  function press(card: BgCardView): void {
    const on = sourceOf(view, card.uid);
    if (on === null || on.on === "power") return;
    if (aim !== null && (on.on === "units" || (on.on === "backrow" && bgEntry(card.id ?? "")?.kind === "unit") || targets.includes(card.uid))) {
      send(aimedAction(view, aim, card.uid));
      return;
    }
    if (carried !== null && placesOnto(carried, on)) {
      make(planMove(view, carried, placeOf(on)));
      return;
    }
    const again = carried !== null && carried.card.uid === card.uid;
    put();
    if (!again) setChosen({ uid: card.uid, on: on.on });
  }

  return {
    view,
    own,
    deadline,
    me,
    hero: me?.hero === undefined ? undefined : bgContent().heroes[me.hero],
    carried,
    held: lifted === null ? carried : flying,
    aim,
    targets,
    lit: lifted === null ? targets : flyingHand === null ? [] : joinedBy(flyingHand),
    fieldLit: flyingHand !== null && bgEntry(flyingHand.id ?? "")?.kind === "spell",
    fused,
    hint: hintOf(view, carried, aim, targets, fused[0]),
    refused: refusal !== null && refusal !== heard ? refusal : null,
    send,
    make,
    put,
    hush: () => {
      setHeard(refusal);
    },
    press,
    lift: setLifted,
    drop: (what, where) => {
      const source = carriedBy(view, what);
      if (source !== null) make(planMove(view, source, dropPlace(where)));
    },
  };
}
