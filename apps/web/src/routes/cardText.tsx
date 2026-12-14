// R3838000: the Almanac's and the Statistics page's "Show card text" button, an on/off button in the Segmented's look
// (R3324003). While it is pressed every face on the page prints its normal face, its words on it (`FullArtAllowed`
// false, R1108000), whatever the Full-art cards setting or a pick says. It is the pages' own choice, one for both, kept
// on the device: it never writes the Full-art cards setting, so a game's faces are as they were. CLAUDE.md rule 7.
// R3939000: the Statistics page's card breakdown, a dialog that covers the header, holds it too, below View in Almanac.

import { useState, type ReactElement, type ReactNode } from "react";

import { FullArtAllowed } from "../cards/fullArt.ts";
import { t } from "../i18n/i18n.ts";
import { setStored } from "../net/storage.ts";
import { useKeptNotice } from "../settings/StorageNotice.tsx";

import "../tabs/tabs.css";

/** R3838000: the localStorage key that holds "1" while the Almanac and the Statistics page print every card's text. */
export const CARD_TEXT_KEY = "jackioh.cardText";

export const cardTextTestid = {
  /** R3838000: the button in the page's header. */
  toggle: "card-text-toggle",
  /** R3939000: the button in the Statistics breakdown, below View in Almanac. */
  dialog: "card-text-toggle-dialog",
} as const;

/**
 * R6984000: the choice storage refused to keep, with what storage held then (`undefined`
 * when it could not be read at all). Storage wins again as soon as it holds something else.
 */
let fallback: { value: boolean; raw: string | null | undefined } | null = null;

const listeners = new Set<() => void>();

function notify(): void {
  for (const listener of [...listeners]) listener();
}

function onStorage(event: StorageEvent): void {
  // A null key is another tab's `localStorage.clear()`; any other key is not ours.
  if (typeof event.key === "string" && event.key !== CARD_TEXT_KEY) return;
  notify();
}

/** What storage holds under the key: `null` when empty, `undefined` when storage is unusable. */
function readRaw(): string | null | undefined {
  try {
    return window.localStorage.getItem(CARD_TEXT_KEY);
  } catch {
    return undefined;
  }
}

/** R3838000: whether the pages print every card's text, as the device keeps it (off when it keeps nothing). */
export function readCardText(): boolean {
  const raw = readRaw();
  if (fallback !== null) {
    // A refused write holds for the page until storage holds something else.
    if (raw === undefined || raw === fallback.raw) return fallback.value;
    fallback = null;
  }
  return raw === "1";
}

/** R6984000: keeps the new choice on the device (in memory where it cannot), remembering a refusal. */
function persistCardText(next: boolean): void {
  fallback = setStored(CARD_TEXT_KEY, next ? "1" : "0") ? null : { value: next, raw: readRaw() };
  notify();
}

/** R3838000: the pages' choice and its toggle. */
export type CardText = { shown: boolean; toggle: () => void };

/** R3838000: the pages' choice and its toggle, which keeps the new choice on the device (in memory where it cannot). */
export function useCardText(): CardText {
  const [shown, setShown] = useState(readCardText);
  return {
    shown,
    toggle: () => {
      const next = !shown;
      // R6984000: the refusal is remembered, so the button that was pressed can say so.
      persistCardText(next);
      setShown(next);
    },
  };
}

/** R6984000: re-renders when the kept/refused state changes. */
export function subscribeCardText(listener: () => void): () => void {
  listeners.add(listener);
  // The DOM keeps one listener however many subscribe; it goes when the last one leaves.
  window.addEventListener("storage", onStorage);
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0) window.removeEventListener("storage", onStorage);
  };
}

/**
 * R6984000: whether the device refused to keep the in-memory choice. Reading heals a
 * refused write storage has since replaced, as `readCardText` does.
 */
export function isCardTextUnsaved(): boolean {
  readCardText();
  return fallback !== null;
}

/**
 * R6984000: keeps the refused choice again, never a reset to off; true when storage kept
 * it, so a refused write's Try again clears the notice, and false with storage still refusing.
 */
export function retryCardTextPersist(): boolean {
  if (!isCardTextUnsaved() || fallback === null) return true;
  if (setStored(CARD_TEXT_KEY, fallback.value ? "1" : "0")) fallback = null;
  notify();
  return fallback === null;
}

/** Test seam: drops a refused write and its listeners so the next read reloads storage. */
export function resetCardTextForTests(): void {
  fallback = null;
  listeners.clear();
  window.removeEventListener("storage", onStorage);
}

/**
 * R3838000: the button, pressed while every card prints its text, in the Segmented's look. R3939000: given a
 * `className`, the bare button wearing it, as the Statistics breakdown draws its other buttons.
 * R6984000: the kept-failed notice sits beside the button that was pressed, with Try again.
 */
export function CardTextButton({
  shown,
  onToggle,
  testid = cardTextTestid.toggle,
  className,
}: {
  shown: boolean;
  onToggle: () => void;
  testid?: string;
  className?: string;
}): ReactElement {
  // R6984000: the notice when the device refused to keep this button's flip, with Try again.
  const kept = useKeptNotice({
    subscribe: subscribeCardText,
    isUnsaved: isCardTextUnsaved,
    retryPersist: retryCardTextPersist,
    testId: `storage-notice-${testid}`,
    retryTestId: `storage-retry-${testid}`,
  });
  const press = (): void => {
    onToggle();
    kept.afterWrite();
  };
  const button = (
    <button
      type="button"
      className={className ?? `segmented__item ${shown ? "segmented__item--selected" : ""}`}
      data-testid={testid}
      aria-pressed={shown}
      title={t("Every card prints its text on its face, with no full art")}
      onClick={press}
    >
      {t("Show card text")}
    </button>
  );
  // R6984000: beside the pressed button, never inside the Segmented's look; nothing renders
  // until this button's own refused write arms it.
  if (className === undefined) {
    return (
      <>
        <div className="segmented">{button}</div>
        {kept.notice}
      </>
    );
  }
  return (
    <>
      {button}
      {kept.notice}
    </>
  );
}

/** R3838000: the faces below it print no full art while `shown`. */
export function CardTextFaces({ shown, children }: { shown: boolean; children?: ReactNode }): ReactElement {
  return <FullArtAllowed allowed={!shown}>{children}</FullArtAllowed>;
}
