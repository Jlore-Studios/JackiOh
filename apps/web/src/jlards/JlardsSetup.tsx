// A game of Jlore Jlards against the AI (#10376): its strength, its complexity level (R10807001), and Start. The mode
// deals both decks (R10376000), so there is nothing else to pick.

import { useId, useState, type FormEvent, type ReactElement } from "react";
import { createPortal } from "react-dom";

import { JLARDS_GOAL, type Difficulty } from "@jackioh/engine/config";

import { formatNumber, t } from "../i18n/i18n.ts";
import { practiceTestid } from "../practice/testids.ts";
import { TierPicker } from "../practice/TierPicker.tsx";
import { useToastClearance } from "../toast/Toast.tsx";
import { readComplexity, writeComplexity } from "./complexity.ts";
import { ComplexityPicker } from "./ComplexityPicker.tsx";
import "./door.css";

/** Both seats play by the same rules here, so a tier is how well the AI plays. */
export const JLARDS_TIER_TAGLINE: Readonly<Record<Difficulty, string>> = {
  easy: "The AI makes mistakes",
  medium: "The AI plays a steady game",
  hard: "The AI plays its best",
};

export function JlardsSetup({
  initial,
  complexity: asked,
  onStart,
  dock = null,
}: {
  initial: Difficulty;
  /** The level a link asks for; absent, the one this device picked last. */
  complexity?: number | undefined;
  onStart(difficulty: Difficulty, complexity: number): void;
  /** R7326001: the dock under the scrolling region, as practice's. */
  dock?: HTMLElement | null;
}): ReactElement {
  const [difficulty, setDifficulty] = useState<Difficulty>(initial);
  const [complexity, setComplexity] = useState(() => asked ?? readComplexity());
  const formId = `${useId()}-form`;
  const clearOfToasts = useToastClearance("bottom");

  function submit(event: FormEvent<HTMLFormElement>): void {
    event.preventDefault();
    writeComplexity(complexity);
    onStart(difficulty, complexity);
  }

  const start = (
    <button type="submit" form={formId} className="practice-play button-primary" data-testid={practiceTestid.start} ref={clearOfToasts}>
      {t("Start game")}
    </button>
  );
  return (
    <form id={formId} className="practice-setup" data-testid={practiceTestid.setup} onSubmit={submit}>
      <TierPicker difficulty={difficulty} onPick={setDifficulty} taglines={JLARDS_TIER_TAGLINE} />
      <div className="practice-setup__hint jl-setup__hint">
        <ComplexityPicker value={complexity} onChange={setComplexity} />
      </div>
      <p className="practice-setup__hint jl-setup__hint">
        {t("You both start with the same small deck and buy the rest from a shared shop as you play. First to {goal} Valor wins, or bring the enemy hero down.", {
          goal: formatNumber(JLARDS_GOAL),
        })}
      </p>
      {dock === null ? start : createPortal(start, dock)}
    </form>
  );
}
