// What stands in a Jlards entry's slot while its chunk loads, or once it failed (#10510). The slots' rules load with the
// board (slots.css, and purse.css whole, as a purse's size is its words'), and the purse holds the entry's own words
// unseen, so an entry that arrives moves nothing. The shop's button is the board's own, so no chunk loads to draw it
// (#10802). Board.jlardsLazy.test.tsx holds them to the entries.

import type { ReactElement, RefObject } from "react";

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
      {seat.prophet === undefined ? null : (
        <span className="jl-chip" data-kind="prophet">
          <small>{t("Prophet")}</small> {formatNumber(seat.prophet)}
        </span>
      )}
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

/** What the shop's button says: the word, and the mana and Buys there are. */
function ToggleWords({ mana, buys }: { mana: string; buys: string }): ReactElement {
  return (
    <>
      <span className="jl-shop-toggle-word">{t("Shop")}</span>
      <span className="jl-shop-toggle-mana">{mana}</span>
      <span className="jl-shop-toggle-buys">{buys}</span>
    </>
  );
}

/** The control bar's button for the shop's sheet (Shop.tsx, `ShopSheet`). */
export function ShopToggle({
  view,
  jlards,
  open,
  onOpenChange,
  sheetId,
  ref,
}: Omit<SlotProps, "failure"> & { open: boolean; onOpenChange: (open: boolean) => void; sheetId: string; ref: RefObject<HTMLButtonElement | null> }): ReactElement {
  useLocale();
  const mana = manaWords(view.you);
  const buys = formatNumber(jlards.you.buys);
  return (
    <button
      ref={ref}
      type="button"
      className="jl-shop-toggle"
      data-testid={jlardsTestid.toggle}
      aria-expanded={open}
      aria-controls={sheetId}
      aria-label={t("Shop: {mana} mana, {buys} Buys", { mana, buys })}
      onClick={() => {
        onOpenChange(!open);
      }}
    >
      <ToggleWords mana={mana} buys={buys} />
    </button>
  );
}

/** In the button's place once the sheet's chunk failed: pressing it asks again. */
export function ToggleSlot({ view, jlards, failure }: Omit<SlotProps, "failure"> & { failure: PanelFailure }): ReactElement {
  useLocale();
  return (
    <span className="jl-slot-alert" role="alert">
      <button type="button" className="jl-shop-toggle jl-slot" data-testid={jlardsTestid.toggle} disabled={failure.busy} onClick={failure.retry}>
        <ToggleWords mana={manaWords(view.you)} buys={formatNumber(jlards.you.buys)} />
        <span className="jl-slot-retry">{t("Try again")}</span>
      </button>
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
