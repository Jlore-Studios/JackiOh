// R3838000: the Almanac's and the Statistics page's "Show card text" button, an on/off button in the Segmented's look
// (R3324003). While it is pressed every face on the page prints its normal face, its words on it (`FullArtAllowed`
// false, R1108000), whatever the Full-art cards setting or a pick says. It is the pages' own choice, one for both, kept
// on the device: it never writes the Full-art cards setting, so a game's faces are as they were. CLAUDE.md rule 7.
// R3939000: the Statistics page's card breakdown, a dialog that covers the header, holds it too, below View in the Almanac.

import type { ReactElement, ReactNode } from "react";

import { FullArtAllowed } from "../cards/fullArt.ts";
import { t } from "../i18n/i18n.ts";
import { createDeviceFlag, useDeviceFlag } from "../settings/deviceFlag.ts";
import { useKeptNotice } from "../settings/StorageNotice.tsx";

import "../tabs/tabs.css";

/** R3838000: the localStorage key that holds "1" while the Almanac and the Statistics page print every card's text. */
export const CARD_TEXT_KEY = "jackioh.cardText";

export const cardTextTestid = {
  /** R3838000: the button in the page's header. */
  toggle: "card-text-toggle",
  /** R3939000: the button in the Statistics breakdown, below View in the Almanac. */
  dialog: "card-text-toggle-dialog",
} as const;

const flag = createDeviceFlag(CARD_TEXT_KEY);

/** R3838000: whether the pages print every card's text, as the device keeps it (off when it keeps nothing). */
export const readCardText = flag.read;
export const isCardTextUnsaved = flag.isUnsaved;
export const resetCardTextForTests = flag.resetForTests;

/** R3838000: the pages' choice and its toggle, which keeps the new choice on the device (in memory where it cannot). */
export type CardText = { shown: boolean; toggle: () => void };

export function useCardText(): CardText {
  return useDeviceFlag(flag);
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
    subscribe: flag.subscribe,
    isUnsaved: flag.isUnsaved,
    retryPersist: flag.retryPersist,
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
