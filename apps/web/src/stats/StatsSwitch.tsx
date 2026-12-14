// R7324002: /stats' on/off controls (the 95% ranges, Plain text, the Columns, Past versions only) drawn as switches,
// a track and a knob beside the words, so an on/off control never looks like a tab, a one-of choice or an action.
// Still a button with `aria-pressed` (R3324003), the pressed state a toggle button announces.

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
