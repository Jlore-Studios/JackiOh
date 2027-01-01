// The round, its clock, and the way off the table; and the one press that ends the shop.

import type { ReactElement } from "react";

import { formatNumber, t, useLocale } from "../../i18n/i18n.ts";
import { PageTitle } from "../../routes/PageTitle.tsx";
import { ShopAlarm } from "../ShopAlarm.tsx";
import { ShopClock } from "../ShopClock.tsx";
import { WayOut } from "../WayOut.tsx";
import { bgTestid } from "../testids.ts";
import { useShop } from "./table.ts";

/** `titled`: the round is the page's title, where the screen has no other. */
export function ShopHead({ titled }: { titled: boolean }): ReactElement {
  useLocale();
  const { view, deadline } = useShop();
  const round = t("Round {round}", { round: formatNumber(view.round) });
  return (
    <header className="bg-head">
      {titled ? <PageTitle>{round}</PageTitle> : <p className="page-title">{round}</p>}
      <ShopClock deadline={deadline} />
      {/* Keyed: a view missed while the socket was down can go from one shop to the next, which warns afresh. */}
      <ShopAlarm key={view.round} deadline={deadline} />
      <WayOut />
    </header>
  );
}

/** `onOwed` opens the augment pick put aside, which comes before the end of the shop; null when none is. */
export function ReadyButton({ onOwed }: { onOwed: (() => void) | null }): ReactElement {
  useLocale();
  const { view, own, send } = useShop();
  return (
    <button
      type="button"
      className="button-primary bg-ready"
      data-testid={bgTestid.ready}
      disabled={own.ready}
      onClick={() => {
        if (onOwed === null) send({ type: "ready", round: view.round, phase: view.phase });
        else onOwed();
      }}
    >
      {own.ready ? t("Waiting") : t("Ready")}
    </button>
  );
}
