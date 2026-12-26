// Between two shops: whom the viewer fought and how it went, and at the end the place they took. The fight itself is
// drawn by a later part, from the `BgFight` the table already carries.

import type { ReactElement } from "react";

import type { BgResult, BgView } from "@jackioh/run";

import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { PageTitle } from "../routes/PageTitle.tsx";
import { HeroPortrait, Standings, seatName } from "./Standings.tsx";
import { useBattlegrounds } from "./store.ts";
import { bgTestid } from "./testids.ts";

function headline({ outcome }: BgResult): string {
  if (outcome === "won") return t("You won the fight");
  return outcome === "lost" ? t("You lost the fight") : t("The fight was a tie");
}

function damageLine(result: BgResult): string | null {
  const damage = formatNumber(result.damage);
  if (result.outcome === "lost") return t("You take {damage} damage.", { damage });
  if (result.outcome === "tied") return null;
  return result.foe.ghost ? t("It was a copy of their warband, so no one takes damage.") : t("They take {damage} damage.", { damage });
}

/** The viewer's fight of this round. */
function lastResult(view: BgView): BgResult | undefined {
  return view.seats[view.seat]?.results.findLast((result) => result.round === view.round);
}

export function FightResult(): ReactElement {
  useLocale();
  const { view, next } = useBattlegrounds();
  const result = lastResult(view);
  const damage = result === undefined ? null : damageLine(result);
  return (
    <div className="bg-between" data-testid={bgTestid.fight} data-outcome={result?.outcome}>
      <Standings view={view} />
      <div className="bg-between__card">
        <PageTitle>{result === undefined ? t("No fight this round") : headline(result)}</PageTitle>
        {result !== undefined && (
          <p>
            {result.foe.ghost
              ? t("Against a copy of {name}'s warband", { name: seatName(view, result.foe.seat) })
              : t("Against {name}", { name: seatName(view, result.foe.seat) })}
          </p>
        )}
        {damage !== null && <p>{damage}</p>}
        <button type="button" className="button-primary" data-testid={bgTestid.next} onClick={next}>
          {t("Continue")}
        </button>
      </div>
    </div>
  );
}

export function FinalPlace({ onAgain }: { onAgain?: () => void }): ReactElement {
  useLocale();
  const { view } = useBattlegrounds();
  const own = view.seats[view.seat];
  return (
    <div className="bg-between" data-testid={bgTestid.place}>
      <Standings view={view} />
      <div className="bg-between__card">
        <HeroPortrait hero={own?.hero} />
        <PageTitle>{t("Place {place} of {count}", { place: formatNumber(own?.place ?? 1), count: formatNumber(view.seats.length) })}</PageTitle>
        {onAgain !== undefined && (
          <button type="button" className="button-primary" data-testid={bgTestid.again} onClick={onAgain}>
            {t("New game")}
          </button>
        )}
      </div>
    </div>
  );
}
