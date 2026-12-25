import type { ReactElement } from "react";
import { t, useLocale } from "../i18n/i18n.ts";
import type { PublicCardWindow } from "../net/api.ts";
import { statsTestid } from "./testids.ts";
import "./fromBefore.css";

/** R9151000: whether a card's figures are an earlier window's, its own holding too few games yet. */
export function isFromBefore(window: PublicCardWindow | undefined): boolean {
  return window?.source === "previousProvisional";
}

/** R9151000: the mark such figures wear. */
export function FromBefore(): ReactElement {
  useLocale();
  return (
    <span className="stats-from-before" data-testid={statsTestid.fromBefore}>
      {t("From before its last update")}
    </span>
  );
}
