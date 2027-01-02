// The tavern shelf both shops draw: the shop's own row and the watched row lay out the same
// gap, empty sign and frost, so one piece draws them and the two can never drift apart.

import type { CSSProperties, ReactElement, ReactNode } from "react";

import { t, useLocale } from "../../i18n/i18n.ts";
import { bgTestid } from "../testids.ts";
import "./shopRow.css";

type TavernShelfProps = {
  /** How many Unit cells the shelf holds, and how many ware cells follow them. */
  units: number;
  wares: number;
  closed: boolean;
  frozen: boolean;
  /** The bought-out words, already translated by the caller; the closed words stay shared here. */
  empty: string;
  /** Only the shop takes drops; a watched shop is read-only. */
  drop?: boolean;
  /** The Unit cells; the ware cells arrive in `wareCells` so the gap stands between them. */
  children: ReactNode;
  wareCells: ReactNode;
};

export function TavernShelf({ units, wares, closed, frozen, empty, drop = false, children, wareCells }: TavernShelfProps): ReactElement {
  useLocale();
  return (
    <section
      className="bg-tavern"
      aria-label={t("Tavern")}
      data-testid={bgTestid.tavern}
      data-bg-drop={drop ? "tavern" : undefined}
      data-frozen={frozen ? "true" : undefined}
      style={{ "--bg-units": units, "--bg-wares": wares } as CSSProperties}
    >
      {children}
      {/* A phone stands the wares on a line of their own where the Units leave none beside them. */}
      {units > 0 && wares > 0 && <span className="bg-tavern__gap" data-break={units <= 4 ? "true" : undefined} />}
      {wareCells}
      {units + wares === 0 && <p className="bg-empty" data-closed={closed ? "true" : undefined}>{closed ? t("The tavern is closed this round.") : empty}</p>}
      {frozen && (
        <svg className="bg-frost" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
          <path d="M0 0H100V3L97 9L94 2L88 4L85 12L82 3L74 2L70 7L66 2L58 4L54 10L51 3L43 2L39 6L35 2L27 4L23 11L20 3L12 2L8 7L5 3L2 13L0 5Z" />
          <path d="M0 100H100V95L96 98L91 94L86 98L77 96L71 99L62 95L55 98L46 96L38 99L30 95L22 98L13 96L6 98L0 93Z" />
        </svg>
      )}
    </section>
  );
}
