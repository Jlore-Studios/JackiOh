// "Choose your opponent": one radio a tier of the AI. What a tier says of itself is the mode's: practice lists the
// handicap each brings, and Jlore Jlards, which has none, how well it plays.

import { useId, type ReactElement } from "react";

import { DIFFICULTIES, type Difficulty } from "@jackioh/engine/config";

import { t } from "../i18n/i18n.ts";
import { practiceTestid } from "./testids.ts";
import { DIFFICULTY_LABEL, TierCrest } from "./Tier.tsx";
import "./practice.css";

export type TierStat = { key: string; label: string; value: string; ahead: boolean };

export function TierPicker({
  difficulty,
  onPick,
  taglines,
  statsOf,
}: {
  difficulty: Difficulty;
  onPick(difficulty: Difficulty): void;
  taglines: Readonly<Record<Difficulty, string>>;
  statsOf?: (difficulty: Difficulty) => readonly TierStat[];
}): ReactElement {
  const baseId = useId();
  return (
    <fieldset className="practice-setup__difficulties">
      <legend className="practice-setup__legend">
        <h2 className="section-heading">{t("Choose your opponent")}</h2>
      </legend>
      <div className="practice-tiers">
        {DIFFICULTIES.map((d) => {
          const nameId = `${baseId}-${d}-name`;
          const taglineId = `${baseId}-${d}-tagline`;
          const statsId = `${baseId}-${d}-stats`;
          return (
            <label key={d} className="practice-tier" data-tier={d} data-selected={difficulty === d ? "true" : "false"}>
              <input
                className="practice-tier__radio"
                type="radio"
                name="practice-difficulty"
                value={d}
                checked={difficulty === d}
                onChange={() => {
                  onPick(d);
                }}
                aria-labelledby={nameId}
                aria-describedby={statsOf === undefined ? taglineId : statsId}
                data-testid={practiceTestid.difficulty(d)}
              />
              <span className="practice-tier__socket" aria-hidden="true" />
              <span className="practice-tier__crest">
                <TierCrest tier={d} />
              </span>
              <span className="practice-tier__heading">
                <span className="practice-tier__name" id={nameId}>
                  {t(DIFFICULTY_LABEL[d])}
                </span>
                <span className="practice-tier__tagline" id={taglineId}>
                  {t(taglines[d])}
                </span>
              </span>
              {statsOf === undefined ? null : (
                <span className="practice-tier__stats" id={statsId}>
                  {statsOf(d).map((stat) => (
                    <span key={stat.key} className="practice-tier__stat" data-ahead={stat.ahead ? "true" : "false"}>
                      <span className="practice-tier__stat-label">{stat.label}</span>{" "}
                      <span className="practice-tier__stat-value">{stat.value}</span>
                    </span>
                  ))}
                </span>
              )}
            </label>
          );
        })}
      </div>
    </fieldset>
  );
}
