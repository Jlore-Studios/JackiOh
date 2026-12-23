// The hooks that pace the AI at a practice table (§9.9), a dungeon fight (§15, #2925) and an Infinite
// Assault fight (all call `usePacedTable`): the AI's next step waits on `data-animating`, `data-showcase`
// and `data-speaking`.

import { useEffect, useState, useSyncExternalStore } from "react";

import { PRACTICE_SHOWCASE_HOLD_MAX_MS, PRACTICE_VOICE_HOLD_MAX_MS } from "./config.ts";
import { PRACTICE_IDLE_STATE, type PracticeController, type PracticeControllerState } from "./controller.ts";

/** BUILD M5-T4; `cy.settled()` waits on it too. */
export function useBoardBusy(root: HTMLElement | null, controller: PracticeController | null): void {
  useEffect(() => {
    if (controller === null || root === null || typeof MutationObserver !== "function") return;
    const report = (): void => {
      controller.setBoardBusy(root.querySelector("[data-animating]") !== null);
    };
    const observer = new MutationObserver(report);
    observer.observe(root, { subtree: true, childList: true, attributes: true, attributeFilter: ["data-animating"] });
    report();
    return () => {
      observer.disconnect();
    };
  }, [root, controller]);
}

/**
 * At most `maxMs` per mark under `root` (§9.9: AI turns are paced so the player can follow them), so a stuck mark
 * never stops the game. A null root (board not mounted) holds nothing: no page fallback.
 */
export function useMarkHold(
  controller: PracticeController | null,
  reason: string,
  attribute: string,
  maxMs: number,
  root: HTMLElement | null,
): void {
  useEffect(() => {
    if (controller === null || root === null || typeof MutationObserver !== "function") return;
    const selector = `[${attribute}]`;
    let cap: ReturnType<typeof setTimeout> | null = null;
    /** Ignored until the subtree drops it. */
    let expired = false;
    const release = (): void => {
      if (cap !== null) clearTimeout(cap);
      cap = null;
      controller.setHold(reason, false);
    };
    const report = (): void => {
      const marked = root.matches(selector) || root.querySelector(selector) !== null;
      if (!marked) {
        expired = false;
        release();
        return;
      }
      if (expired || cap !== null) return;
      controller.setHold(reason, true);
      cap = setTimeout(() => {
        expired = true;
        release();
      }, maxMs);
    };
    const observer = new MutationObserver(report);
    observer.observe(root, { subtree: true, childList: true, attributes: true, attributeFilter: [attribute] });
    report();
    return () => {
      observer.disconnect();
      release();
    };
  }, [controller, reason, attribute, maxMs, root]);
}

/**
 * Polish task 2. The mark lives on the board's `Game` root, so only that subtree holds the step; the showcase
 * portals to `document.body`, so it stays page-wide.
 */
export function useVoiceHold(controller: PracticeController | null, boardRoot: HTMLElement | null): void {
  useMarkHold(controller, "voice", "data-speaking", PRACTICE_VOICE_HOLD_MAX_MS, boardRoot);
}

/** So the AI never plays over its last card. */
export function useShowcaseHold(controller: PracticeController | null): void {
  useMarkHold(controller, "showcase", "data-showcase", PRACTICE_SHOWCASE_HOLD_MAX_MS, document.documentElement);
}

/**
 * Pace the AI at a table: its next step waits while the board animates, while its last card is held up and
 * while a voice line plays (the three waits above, so a table cannot drop one). `held` is the controller the
 * voice and showcase holds go to; it defaults to `controller`, and a table passes `null` to skip the holds
 * (practice's `?pace=fast`) while the board watch stays.
 */
export function usePacedTable(
  boardRoot: HTMLElement | null,
  controller: PracticeController | null,
  held: PracticeController | null = controller,
): void {
  useBoardBusy(boardRoot, controller);
  useVoiceHold(held, boardRoot);
  useShowcaseHold(held);
}

/**
 * Whether the board under `root` carries `data-animating`. A voice line (`data-speaking`) is left
 * out on purpose, so the victory line never holds the result dialog back.
 */
export function useBoardAnimating(root: HTMLElement | null): boolean {
  const [animating, setAnimating] = useState(false);
  useEffect(() => {
    if (root === null || typeof MutationObserver !== "function") return;
    const report = (): void => {
      setAnimating(root.querySelector("[data-animating]") !== null);
    };
    const observer = new MutationObserver(report);
    observer.observe(root, { subtree: true, childList: true, attributes: true, attributeFilter: ["data-animating"] });
    report();
    return () => {
      observer.disconnect();
    };
  }, [root]);
  return animating;
}

const noSubscribe = (): (() => void) => () => {};
const idleState = (): PracticeControllerState => PRACTICE_IDLE_STATE;

export function useControllerState(controller: PracticeController | null): PracticeControllerState {
  return useSyncExternalStore(
    controller === null ? noSubscribe : controller.subscribe,
    controller === null ? idleState : controller.getState,
    controller === null ? idleState : controller.getState,
  );
}
