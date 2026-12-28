// UX support contract, which specs use rather than raw selectors (S6, S8, S9). Drag events use viewport
// coordinates and drops are hit-tested by `elementsFromPoint`, so Cypress scrolling stays disabled after a
// point is read; `isPrimary` and `pointerType` stay at their defaults.

import { routes, timeouts, type E2EAccount } from "./config.ts";
import { PROMPT_SUBMIT, promptOf, promptOptionId, ts } from "./testids.ts";
import { WORKSHOP } from "../../apps/web/src/game/deckbuilder/testids.ts";

// S9: Drag overlay

/** Overlay root; `data-kind="play" | "attack"`. */
export const DRAG_LAYER = "drag-layer";
/** Placed card; `data-instance-id`. */
export const DRAG_GHOST = "drag-ghost";
/** Targeting arrow; `data-from` and `data-valid="true" | "false"`. */
export const DRAG_ARROW = "drag-arrow";
/** Valid-target reticle; `data-target`. */
export const DRAG_RETICLE = "drag-reticle";

export const DRAG_KIND_ATTR = "data-kind";
export const DRAG_INSTANCE_ATTR = "data-instance-id";
export const DRAG_FROM_ATTR = "data-from";
export const DRAG_VALID_ATTR = "data-valid";
export const DRAG_TARGET_ATTR = "data-target";

export const DRAG_THRESHOLD_PX = 8;

// S6: Attributes

/** `"ready"` marks a legal card, zone, hero, power, or end turn. */
export const GLOW_ATTR = "data-glow";
export const GLOW_READY = "ready";
/** Board value: `"on" | "off"` from the Drag to play setting. */
export const DRAG_ATTR = "data-drag";
/** `<html>` value: `"play" | "attack"` while dragging. */
export const DRAGGING_ATTR = "data-dragging";
export const ROOT = "html";

/**
 * Whether a toggle is already chosen. A4: the client marks a picked option with `aria-pressed` (`Prompt.tsx`), the
 * board with `data-selected`; either counts, and it may sit on the clickable ancestor of an inner-label testid.
 */
export function isPicked($option: JQuery<HTMLElement>): boolean {
  const marked = $option.closest("[aria-pressed], [data-selected]");
  const element = marked.length > 0 ? marked : $option;
  return element.attr("aria-pressed") === "true" || element.attr("data-selected") === "true";
}

/** Any `prompt-option-<key>`, so a picker can be answered without naming a key. */
export const ANY_PROMPT_OPTION = `[data-testid^="${promptOptionId("")}"]`;

/**
 * R9: in the open mulligan, select every card not yet picked, then confirm. The mulligan is per-card toggles plus a
 * confirm, whatever its max (BUILD M5-T2); the answer names the cards kept.
 */
export function keepEveryCard(): void {
  cy.get(promptOf("mulligan")).within(() => {
    cy.get(ANY_PROMPT_OPTION).each(($option) => {
      if (isPicked($option)) return;
      cy.wrap($option, { log: false }).click();
    });
    cy.get(ts(PROMPT_SUBMIT)).click();
  });
}

// S8: Settings panel

export const SETTINGS_OPEN_GAME = "settings-open-game";
export const SETTINGS_OPEN_NAV = "settings-open-nav";
export const SETTINGS_PANEL = "settings-panel";
export const SETTINGS_CLOSE = "settings-close";
export const SETTINGS_RESET = "settings-reset";
export const SETTINGS_RESET_TAB = "settings-reset-tab";
export const SETTINGS_TABLIST = "settings-tablist";

export type SettingKey = "dragToPlay" | "confirmEndTurn" | "hoverPreviews" | "reduceMotion";
export type SettingsSection = "gameplay" | "visuals" | "audio" | "emotes" | "account";

export function settingId(key: SettingKey): string {
  return `setting-${key}`;
}

/** All tab panels stay mounted; only the open panel is shown. */
export function settingsSectionId(section: SettingsSection): string {
  return `settings-section-${section}`;
}

export function settingsTabId(section: SettingsSection): string {
  return `settings-tab-${section}`;
}

// Gesture

export type Point = { x: number; y: number };

const POINTER_ID = 1;

/** Twice the threshold guarantees that the first move starts a drag. */
const LIFT_PX = DRAG_THRESHOLD_PX * 2;

function centerOf(element: HTMLElement): Point {
  const win = element.ownerDocument.defaultView;
  let box = element.getBoundingClientRect();
  if (win !== null && (box.top < 0 || box.left < 0 || box.bottom > win.innerHeight || box.right > win.innerWidth)) {
    element.scrollIntoView({ block: "center", inline: "center" });
    box = element.getBoundingClientRect();
  }
  return { x: Math.round(box.left + box.width / 2), y: Math.round(box.top + box.height / 2) };
}

/** A point in `.app-shell--wide`'s left padding (apps/web/src/index.css), never under the board. */
function outsidePoint(win: Window): Point {
  return { x: 2, y: Math.round(win.innerHeight / 2) };
}

function pointer(at: Point, phase: "down" | "move" | "up") {
  return {
    eventConstructor: "PointerEvent",
    pointerId: POINTER_ID,
    clientX: at.x,
    clientY: at.y,
    button: 0,
    buttons: phase === "up" ? 0 : 1,
    bubbles: true,
    cancelable: true,
    force: true,
    scrollBehavior: false as const,
  };
}

function moveTo(at: Point): void {
  cy.get("body", { log: false }).trigger("pointermove", pointer(at, "move"));
}

export function pressAndLift(source: string): Cypress.Chainable<Point> {
  return cy
    .get(source, { timeout: timeouts.view })
    .should("be.visible")
    .then(($source) => {
      const element = $source[0] as HTMLElement;
      const from = centerOf(element);
      cy.wrap($source, { log: false }).trigger("pointerdown", pointer(from, "down"));
      const lifted = { x: from.x, y: from.y - LIFT_PX };
      moveTo(lifted);
      return cy.wrap(lifted, { log: false });
    });
}

export function hoverOver(target: string | "outside"): Cypress.Chainable<Point> {
  if (target === "outside") {
    return cy.window({ log: false }).then((win) => {
      const at = outsidePoint(win);
      moveTo(at);
      return cy.wrap(at, { log: false });
    });
  }
  return cy.get(target, { timeout: timeouts.view }).then(($target) => {
    const at = centerOf($target[0] as HTMLElement);
    // Avoid teleporting directly onto the target.
    moveTo({ x: at.x - 24, y: at.y + 24 });
    moveTo(at);
    return cy.wrap(at, { log: false });
  });
}

export function releaseOver(target: string | "outside"): void {
  if (target === "outside") {
    cy.window({ log: false }).then((win) => {
      cy.get("body", { log: false }).trigger("pointerup", pointer(outsidePoint(win), "up"));
    });
    return;
  }
  cy.get(target, { timeout: timeouts.view }).then(($target) => {
    const at = centerOf($target[0] as HTMLElement);
    cy.wrap($target, { log: false }).trigger("pointerup", pointer(at, "up"));
  });
}

export function dragTo(source: string, target: string | "outside"): void {
  pressAndLift(source);
  hoverOver(target);
  releaseOver(target);
  cy.settled();
}

export function openWorkshop(account: E2EAccount): void {
  cy.visitAs(account, routes.deckbuilder());
  cy.get(ts(WORKSHOP), { timeout: timeouts.view }).should("exist");
}

export function stored<T>(key: string): Cypress.Chainable<T | null> {
  return cy.window({ log: false }).then((win) => {
    const raw = win.localStorage.getItem(key);
    return cy.wrap<T | null>(raw === null ? null : (JSON.parse(raw) as T), { log: false });
  });
}
