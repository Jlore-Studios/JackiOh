// R2127000: Back closes the topmost dismissable overlay first (never a prompt or the mulligan). With
// `CloseWatcher` the top layer holds one; elsewhere the first layer pushes a copy of the history entry.
// None reaches the leave guard (R1754000) or a view transition (R2117000). Nothing reads the window at
// load: Vite's config loader imports `navigate.ts`, which imports this.

import { useCallback, useLayoutEffect, useRef, useSyncExternalStore } from "react";

/** Marks the layers' entry; holds the address under it. */
const BACK_ENTRY = "jackiohBackEntry";

/** lib.dom does not declare `CloseWatcher`. */
type Watcher = { onclose: ((event: Event) => void) | null; destroy(): void };
type WatcherClass = new () => Watcher;
type Layer = { close: () => void; closable: () => boolean };

const layers: Layer[] = [];
/** `useTopBackLayer`'s listeners. */
const watchers = new Set<() => void>();
let held: { layer: Layer; watcher: Watcher } | null = null;
/** The layers' entry while current: its address and the one under it. */
let entry: { at: string; under: string } | null = null;
/** The next `popstate` is our own step off a copied entry. */
let skipNext = false;
let listening = false;
/** Each `popstate`'s answer, decided by whichever listener runs first. */
const answered = new WeakMap<Event, boolean>();

function here(): string {
  return window.location.href;
}

function underOf(state: unknown): string | null {
  if (typeof state !== "object" || state === null) return null;
  const under: unknown = Reflect.get(state, BACK_ENTRY);
  return typeof under === "string" ? under : null;
}

function watcherClass(): WatcherClass | null {
  const found: unknown = Reflect.get(globalThis, "CloseWatcher");
  return typeof found === "function" ? (found as WatcherClass) : null;
}

function sync(): void {
  const top = layers.at(-1);
  const Made = watcherClass();
  if (Made !== null) {
    if (held !== null && held.layer !== top) {
      held.watcher.destroy();
      held = null;
    }
    if (top === undefined || held !== null) return;
    const watcher = new Made();
    watcher.onclose = () => {
      if (held?.watcher === watcher) held = null;
      answer(top);
    };
    held = { layer: top, watcher };
    return;
  }
  const under = underOf(window.history.state);
  // Something else replaced the entry (a room link read off the address, a test's `at`).
  if (entry !== null && under === null) entry = null;
  if (top === undefined) return;
  // A spent entry is reused.
  if (under !== null) {
    entry ??= { at: here(), under };
    return;
  }
  const at = here();
  window.history.pushState({ [BACK_ENTRY]: at }, "", at);
  entry = { at, under: at };
}

/** One Back: the layer closes, or stays while it cannot (the pack scene's open is out). */
function answer(layer: Layer): void {
  if (layers.at(-1) !== layer) return;
  if (layer.closable()) layer.close();
  else sync();
}

function answerPop(): boolean {
  if (skipNext) {
    // After a Back from a later page this is a move the leave guard may hold.
    skipNext = false;
    return false;
  }
  const landed = underOf(window.history.state);
  if (landed !== null) {
    // Landed on a layers' entry: step off a copy, so an overlay the address opens never reopens; a
    // taken-over one is that page's own entry.
    entry = null;
    if (here() === landed) {
      skipNext = true;
      window.history.back();
      return true;
    }
    entry = { at: here(), under: landed };
    return false;
  }
  if (entry === null) return false;
  const { at, under } = entry;
  entry = null;
  // A Back of more than one step.
  if (here() !== under && here() !== at) return false;
  // A replacing move took the entry over: its page takes back the entry under it.
  if (at !== under) window.history.replaceState(null, "", at);
  const top = layers.at(-1);
  if (top === undefined) window.history.back(); // a spent entry: on past the address it copied
  else answer(top);
  return true;
}

/** R2127000: whether a `popstate` was the layers' own; `navigate.ts` tells no screen of one. */
export function popBackLayer(event: Event): boolean {
  const known = answered.get(event);
  if (known !== undefined) return known;
  const mine = answerPop();
  answered.set(event, mine);
  return mine;
}

/** R2127000: a `navigate` from the layers' entry; a replacing move takes it over. True when it moved. */
export function moveOverBackEntry(path: string, replace: boolean): boolean {
  const under = underOf(window.history.state);
  entry = null;
  if (under === null) return false;
  if (replace) {
    window.history.replaceState({ [BACK_ENTRY]: under }, "", path);
    entry = { at: here(), under };
    return true;
  }
  if (here() !== under) return false;
  window.history.replaceState(null, "", path);
  return true;
}

/** Escape is left to the layers' own keys, so one Escape never closes two. */
function keepEscape(event: KeyboardEvent): void {
  if (event.key === "Escape" && held !== null) event.preventDefault();
}

function openLayer(layer: Layer): () => void {
  if (!listening) {
    window.addEventListener("popstate", popBackLayer);
    window.addEventListener("keydown", keepEscape, true);
    listening = true;
  }
  layers.push(layer);
  sync();
  tell();
  return () => {
    const at = layers.indexOf(layer);
    if (at !== -1) layers.splice(at, 1);
    sync();
    tell();
  };
}

function tell(): void {
  for (const watcher of [...watchers]) watcher();
}

function watchLayers(watcher: () => void): () => void {
  watchers.add(watcher);
  return () => {
    watchers.delete(watcher);
  };
}

/**
 * R2127000: Back calls `close`, as the Close button does, so focus goes back. R3221000: returns whether
 * this is the top layer, so Escape and Tab go to the top one alone.
 */
export function useBackLayer(close: () => void, closable = true): () => boolean {
  return useLayer(close, closable).isTop;
}

/**
 * R3221000: `useBackLayer` with on-top as state, for an overlay drawn over dialogs only while on top. On
 * top from its first render, so it never opens under the dialog it opens from.
 */
export function useTopBackLayer(close: () => void, closable = true): { isTop: () => boolean; onTop: boolean } {
  const { isTop, mine } = useLayer(close, closable);
  const onTop = useSyncExternalStore(watchLayers, () => mine.current === null || layers.at(-1) === mine.current);
  return { isTop, onTop };
}

function useLayer(close: () => void, closable: boolean): { isTop: () => boolean; mine: { readonly current: Layer | null } } {
  const latest = useRef({ close, closable });
  const mine = useRef<Layer | null>(null);
  useLayoutEffect(() => {
    latest.current = { close, closable };
  });
  // A layout effect, so an Escape `useModalOverlay` reads at once finds it on top.
  useLayoutEffect(() => {
    const layer: Layer = {
      close: () => {
        latest.current.close();
      },
      closable: () => latest.current.closable,
    };
    mine.current = layer;
    const shut = openLayer(layer);
    return () => {
      mine.current = null;
      shut();
    };
  }, []);
  const isTop = useCallback(() => mine.current !== null && layers.at(-1) === mine.current, []);
  return { isTop, mine };
}

/** R2127000: `useBackLayer` as an element, mounted with an inline overlay. */
export function BackLayer({ onClose }: { onClose: () => void }): null {
  useBackLayer(onClose);
  return null;
}
