// Easy, Medium or Hard (#8360). A pick is kept on the device, and the hub opens on it (R9113000).

import type { ReactElement } from "react";

import { t } from "../i18n/i18n.ts";
import { readStoredJson, setStored } from "../net/storage.ts";
import { Segmented } from "../tabs/Segmented.tsx";
import { PICKED_TIERS, PUZZLE_TIER_KEY, type PickedTier } from "./config.ts";
import { puzzlesTestid } from "./testids.ts";
import { tierName } from "./words.ts";

export function TierPicker({ tier, onPick }: { tier: PickedTier; onPick: (tier: PickedTier) => void }): ReactElement {
  return (
    <div className="puzzles-tier">
      <span className="puzzles-tier__label">{t("Difficulty")}</span>
      <Segmented
        label={t("Difficulty")}
        className="puzzles-tier__switch"
        value={tier}
        onChange={(picked) => {
          setStored(PUZZLE_TIER_KEY, JSON.stringify({ tier: picked }));
          onPick(picked);
        }}
        options={PICKED_TIERS.map((value) => ({ value, label: tierName(value), testId: puzzlesTestid.tier(value) }))}
      />
    </div>
  );
}

function tierNamed(word: unknown): PickedTier {
  return PICKED_TIERS.find((tier) => tier === word) ?? "easy";
}

/** `?tier=`, or Easy for none or another word. */
export function tierOf(search: string): PickedTier {
  return tierNamed(new URLSearchParams(search).get("tier"));
}

/** R9113000: the difficulty last picked on this device, or Easy when none can be read. */
export function storedTier(): PickedTier {
  return readStoredJson<PickedTier>(PUZZLE_TIER_KEY, (parsed) => tierNamed(parsed.tier), () => "easy");
}
