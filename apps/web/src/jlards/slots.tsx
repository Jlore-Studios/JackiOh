// What stands in a Jlards entry's slot while its chunk loads, or once it failed (#10510). The slots' rules load with the
// board (slots.css, and purse.css whole, as a purse's size is its words'), and the purse and the toggle hold the entry's
// own words unseen, so an entry that arrives moves nothing. Board.jlardsLazy.test.tsx holds them to the entries.

import type { ReactElement } from "react";

import type { JlardsView, PlayerView } from "@jackioh/shared";

import type { PanelFailure } from "../failed/PanelErrorBoundary.tsx";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { Icon } from "../icons/Icon.tsx";
import { jlardsTestid } from "./testids.ts";
import "./slots.css";
import "./purse.css";

type SlotProps = {
  view: PlayerView;
  jlards: JlardsView;
  /** Set once the chunk failed: the slot then asks for it again. */
  failure?: PanelFailure;
};

function manaWords(player: PlayerView["you"] | PlayerView["opponent"]): string {
  return player.infiniteMana === true ? "∞" : formatNumber(player.mana.current);
}

/** A seat's purse (Purse.tsx). */
export function PurseSlot({ view, jlards, side, failure }: SlotProps & { side: "you" | "opponent" }): ReactElement {
  useLocale();
  const seat = jlards[side];
  return (
    <span className="mana jl-purse jl-slot" data-testid={`mana-${side}`} {...(failure === undefined ? { "aria-hidden": true } : { role: "alert" })}>
      <span className="jl-valor">
        <span className="jl-valor-track" />
        <span className="jl-valor-count">
          <Icon name="crown" size="sm" />
          {formatNumber(seat.valor)}
          <small>/{formatNumber(jlards.goal)}</small>
        </span>
      </span>
      <span className="jl-chip" data-kind="prophet">
        <small>{t("Prophet")}</small> {formatNumber(seat.prophet)}
      </span>
      <span className="jl-chip" data-kind="buys">
        <small>{t("Buys")}</small> {formatNumber(seat.buys)}
      </span>
      <span className="jl-mana">
        <small>{t("Mana")}</small> <span className="mana-text">{manaWords(view[side])}</span>
      </span>
      {failure === undefined ? null : (
        <button type="button" className="button-secondary jl-slot-retry" disabled={failure.busy} onClick={failure.retry}>
          {t("Try again")}
        </button>
      )}
    </span>
  );
}

/** The control bar's button for the shop's sheet (Shop.tsx, `ShopSheet`): once failed, the button asks again. */
export function ToggleSlot({ view, jlards, failure }: SlotProps): ReactElement {
  useLocale();
  const button = (
    <button
      type="button"
      className="jl-shop-toggle jl-slot"
      data-testid={jlardsTestid.toggle}
      aria-hidden={failure === undefined ? true : undefined}
      disabled={failure === undefined || failure.busy}
      onClick={failure?.retry}
    >
      <span className="jl-shop-toggle-word">{t("Shop")}</span>
      <span className="jl-shop-toggle-mana">{manaWords(view.you)}</span>
      <span className="jl-shop-toggle-buys">{formatNumber(jlards.you.buys)}</span>
      {failure === undefined ? null : <span className="jl-slot-retry">{t("Try again")}</span>}
    </button>
  );
  return failure === undefined ? (
    button
  ) : (
    <span className="jl-slot-alert" role="alert">
      {button}
    </span>
  );
}

/** Try again in a slot whose size is not its entry's: the dock, and the strip over the field. */
export function SlotRetry({ failure, className, testId }: { failure: PanelFailure; className: string; testId?: string }): ReactElement {
  useLocale();
  return (
    <div className={className} role="alert" {...(testId === undefined ? {} : { "data-testid": testId })}>
      <button type="button" className="button-secondary" disabled={failure.busy} onClick={failure.retry}>
        {t("Try again")}
      </button>
    </div>
  );
}

/** Try again where the queued moves' marks would have stood, over their card, zone or button. */
export function MarksRetry({ failure }: { failure: PanelFailure }): ReactElement {
  useLocale();
  return (
    <span className="jl-marks" role="alert">
      <button
        type="button"
        className="jl-mark"
        aria-label={t("Queued moves didn't load. Try again")}
        disabled={failure.busy}
        onClick={(event) => {
          // The card or zone under it is not pressed.
          event.stopPropagation();
          failure.retry();
        }}
      >
        <span className="jl-premove-n" aria-hidden="true">
          !
        </span>
      </button>
    </span>
  );
}
