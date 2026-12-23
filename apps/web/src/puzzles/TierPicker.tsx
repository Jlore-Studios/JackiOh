// Easy, Medium or Hard (#8360).

import type { ReactElement } from "react";

import { t } from "../i18n/i18n.ts";
import { Segmented } from "../tabs/Segmented.tsx";
import { PICKED_TIERS, type PickedTier } from "./config.ts";
import { puzzlesTestid } from "./testids.ts";
import { tierName } from "./words.ts";

export function TierPicker({ tier, onPick }: { tier: PickedTier; onPick: (tier: PickedTier) => void }): ReactElement {
  return (
    <Segmented
      label={t("Difficulty")}
      value={tier}
      onChange={onPick}
      options={PICKED_TIERS.map((value) => ({ value, label: tierName(value), testId: puzzlesTestid.tier(value) }))}
    />
  );
}

/** `?tier=`, or Easy for none or another word. */
export function tierOf(search: string): PickedTier {
  const asked = new URLSearchParams(search).get("tier");
  return PICKED_TIERS.find((tier) => tier === asked) ?? "easy";
}
