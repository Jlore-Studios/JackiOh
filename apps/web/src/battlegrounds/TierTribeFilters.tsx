// The menus that narrow a list of the mode's content by tier and by tribe: the statistics' and the Almanac's (R10561002).

import type { ReactElement } from "react";

import { formatNumber, t } from "../i18n/i18n.ts";
import { augmentTierWord } from "./bgIcons.tsx";
import { tribeWord } from "./face.ts";
import { NO_TRIBE, tiersIn, tribesIn, type SaidLine, type StatFilter, type StatTier } from "./statsRows.ts";
import { bgTestid } from "./testids.ts";

export function tierWord(tier: StatTier): string {
  return typeof tier === "number" ? t("Tier {tier}", { tier: formatNumber(tier) }) : augmentTierWord(tier);
}

/** Only the menus its lines have something for. */
export function Filters({ lines, filter, onFilter }: { lines: readonly SaidLine[]; filter: StatFilter; onFilter: (filter: StatFilter) => void }): ReactElement {
  const tiers = tiersIn(lines);
  const tribes = tribesIn(lines);
  return (
    <>
      {tiers.length > 0 && (
        <select
          className="stats-select"
          data-testid={bgTestid.statsTier}
          aria-label={t("Filter by tier")}
          value={filter.tier}
          onChange={(event) => {
            onFilter({ ...filter, tier: event.currentTarget.value });
          }}
        >
          <option value="">{t("All tiers")}</option>
          {tiers.map((tier) => (
            <option key={tier} value={String(tier)}>
              {tierWord(tier)}
            </option>
          ))}
        </select>
      )}
      {tribes.length > 0 && (
        <select
          className="stats-select"
          data-testid={bgTestid.statsTribe}
          aria-label={t("Filter by tribe")}
          value={filter.tribe}
          onChange={(event) => {
            onFilter({ ...filter, tribe: event.currentTarget.value });
          }}
        >
          <option value="">{t("All tribes")}</option>
          {tribes.map((tribe) => (
            <option key={tribe} value={tribe}>
              {tribeWord(tribe)}
            </option>
          ))}
          <option value={NO_TRIBE}>{t("No tribe")}</option>
        </select>
      )}
    </>
  );
}
