// The complexity level of a game of Jlore Jlards (R10807001): a radio a level, each with what it adds to the one below.
// It stands wherever such a game is made. The shell's challenge dialog and toast hold it before the engine's module is in,
// so it reads the generated constants alone.

import { useId, type ReactElement } from "react";

import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { COMPLEXITIES, complexityAdds, complexityName, FIRST_COMPLEXITY } from "./complexity.ts";
import { jlardsTestid } from "./testids.ts";
import "./complexity.css";

export function ComplexityPicker({
  value,
  onChange,
  disabled = false,
  hint = true,
}: {
  value: number;
  onChange(complexity: number): void;
  disabled?: boolean;
  /** The line that points a new player to the first level. */
  hint?: boolean;
}): ReactElement {
  useLocale();
  const id = useId();
  return (
    <fieldset className="jl-levels" data-testid={jlardsTestid.complexity} data-value={value} disabled={disabled}>
      <legend className="jl-levels__legend">{t("Complexity")}</legend>
      {hint ? <p className="jl-levels__hint">{t("New here? Start at level {level}.", { level: formatNumber(FIRST_COMPLEXITY) })}</p> : null}
      <div className="jl-levels__options">
        {COMPLEXITIES.map((complexity) => (
          <label key={complexity} className="jl-level" data-selected={complexity === value ? "true" : "false"}>
            <input
              type="radio"
              name={`${id}-complexity`}
              value={complexity}
              checked={complexity === value}
              aria-labelledby={`${id}-${String(complexity)}-name`}
              aria-describedby={`${id}-${String(complexity)}-adds`}
              data-testid={jlardsTestid.complexityLevel(complexity)}
              onChange={() => {
                onChange(complexity);
              }}
            />
            <span className="jl-level__text">
              <span className="jl-level__name" id={`${id}-${String(complexity)}-name`}>
                {complexityName(complexity)}
              </span>
              <span className="jl-level__adds" id={`${id}-${String(complexity)}-adds`}>
                {complexityAdds(complexity)}
              </span>
            </span>
          </label>
        ))}
      </div>
    </fieldset>
  );
}

/** The level of a game somebody else made, said before the player says yes to it. */
export function ComplexityLine({ complexity }: { complexity: number }): ReactElement {
  useLocale();
  return (
    <p className="jl-level-line" data-testid={jlardsTestid.complexityLine} data-value={complexity}>
      <strong>{t("Complexity: {level}", { level: complexityName(complexity) })}</strong> {complexityAdds(complexity)}
    </p>
  );
}
