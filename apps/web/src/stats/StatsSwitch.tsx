// R7324002: /stats' on/off controls as switches, so none looks like a tab, a one-of choice or an action; still a
// button with `aria-pressed` (R3324003).

import type { ReactElement } from "react";

export function StatsSwitch({
  on,
  onToggle,
  label,
  testId,
  title,
}: {
  on: boolean;
  onToggle: () => void;
  label: string;
  testId?: string;
  title?: string;
}): ReactElement {
  return (
    <button type="button" className="stats-switch" data-testid={testId} aria-pressed={on} title={title} onClick={onToggle}>
      <span className="stats-switch__track" aria-hidden="true" />
      <span className="stats-switch__label">{label}</span>
    </button>
  );
}
