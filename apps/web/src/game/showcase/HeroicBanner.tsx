// R10019000: the pop-up of a Heroic card's ability: the card, the ability and what it does.
//
// It is display only: it takes no pointer event, is hidden from assistive tech (CardShowcase's
// `heroic-live` region says the same words) and asks for nothing. `still` is the copy shown where
// nothing animates, which holds the practice AI (`data-showcase`).

import type { CSSProperties, ReactElement } from "react";
import { createPortal } from "react-dom";

import { showcaseTestid } from "./constants.ts";
import type { HeroicWords } from "./heroic.ts";
import { t } from "../../i18n/i18n.ts";

export type HeroicBannerProps = {
  said: HeroicWords;
  option: string;
  seq: number;
  holdMs: number;
  still: boolean;
};

export default function HeroicBanner({ said, option, seq, holdMs, still }: HeroicBannerProps): ReactElement {
  const style = { pointerEvents: "none", "--heroic-ms": `${String(holdMs)}ms` } as CSSProperties;
  return createPortal(
    <div
      className="heroic-popup"
      data-testid={showcaseTestid.heroic}
      data-option={option}
      data-seq={seq}
      data-motion={still ? "reduce" : "full"}
      {...(still ? { "data-showcase": "heroic" } : {})}
      aria-hidden="true"
      style={style}
    >
      <span className="heroic-popup-card" data-testid={showcaseTestid.heroicCard}>
        {said.cardName}
        {said.mighty ? (
          <span className="heroic-popup-mighty" data-testid={showcaseTestid.heroicMighty}>
            {t("Mighty")}
          </span>
        ) : null}
      </span>
      <span className="heroic-popup-ability" data-testid={showcaseTestid.heroicAbility}>
        {said.abilityName}
      </span>
      <span className="heroic-popup-words" data-testid={showcaseTestid.heroicWords}>
        {said.words}
      </span>
    </div>,
    document.body,
  );
}
