import type { ReactElement } from "react";

import { t } from "../i18n/i18n.ts";
import type { PlayTier } from "../net/puzzles.ts";
import { Segmented } from "../tabs/Segmented.tsx";
import { puzzlesTestid, puzzleTierTestid } from "./testids.ts";
import { PLAY_TIERS, tierLine, tierName } from "./words.ts";

/** The tier the player picks, with what its puzzles ask for. */
export function TierPicker({ value, onChange }: { value: PlayTier; onChange: (tier: PlayTier) => void }): ReactElement {
  return (
    <div className="puzzles-tiers">
      <Segmented
        label={t("Difficulty")}
        testId={puzzlesTestid.tiers}
        value={value}
        onChange={onChange}
        options={PLAY_TIERS.map((tier) => ({ value: tier, label: tierName(tier), testId: puzzleTierTestid(tier) }))}
      />
      <p className="puzzles-dim">{tierLine(value)}</p>
    </div>
  );
}
