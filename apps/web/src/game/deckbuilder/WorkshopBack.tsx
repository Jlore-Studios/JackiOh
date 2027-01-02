// The workshop's Back button, one control for the deck editor, the trio editor and the two
// import panels (R3230000: Back is `ArrowIcon` with the words "Back to decks").

import type { ReactElement } from "react";

import { ArrowIcon } from "../../routes/ArrowIcon.tsx";
import { t, useLocale } from "../../i18n/i18n.ts";
import { WORKSHOP_BACK } from "./testids.ts";

export type WorkshopBackProps = {
  onBack: () => void;
  /**
   * R3956000: the deck head's variant, whose words sit in `span.ws-back-label` so a phone shows
   * the arrow alone and the name field keeps the width. Every other head omits it and keeps
   * its words beside the arrow.
   */
  condensed?: boolean;
};

export function WorkshopBack({ onBack, condensed }: WorkshopBackProps): ReactElement {
  useLocale();
  return (
    <button type="button" className="ws-back" data-testid={WORKSHOP_BACK} onClick={onBack}>
      <ArrowIcon direction="back" />
      {/* R3956000: a phone shows the arrow alone, so the name field has the width; the words stay for a reader. */}
      {condensed === true ? <span className="ws-back-label">{t("Back to decks")}</span> : t("Back to decks")}
    </button>
  );
}
