// The one "Time left" readout (#10812): the prompt clocks and the deadline clocks draw it, each
// with its own element, testid and time source.

import type { ReactElement } from "react";

import { t, useLocale } from "../i18n/i18n.ts";
import { minuteSecondText } from "./countWords.ts";

export function TimeLeft({
  as: Root,
  className,
  testid,
  seconds,
  dataSeconds,
  urgent,
}: {
  as: "p" | "span";
  className: string;
  testid: string;
  /** Whole seconds: the caller rounds, by its own clock. */
  seconds: number;
  dataSeconds?: number;
  urgent?: "true" | "false" | undefined;
}): ReactElement {
  useLocale();
  return (
    <Root className={className} role="timer" aria-label={t("Time left")} data-testid={testid} data-seconds={dataSeconds} data-urgent={urgent}>
      <span className={`${className}__label`} aria-hidden="true">
        {t("Time left")}
      </span>{" "}
      <span className={`${className}__value`}>{minuteSecondText(seconds)}</span>
    </Root>
  );
}
