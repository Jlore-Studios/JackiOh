// The tower (#8350): the day's levels as floors, level 1 at the foot and the last at the summit, with the climber on
// the floor the player stands on. It renders what the day, the record and the store answer and adds no rule (rule 7).

import { useEffect, useRef, type ReactElement } from "react";

import type { AssaultConstants, AssaultContent, AssaultDay, AssaultRecord } from "@jackioh/run";

import { formatNumber, t, useLocale } from "../../i18n/i18n.ts";
import { useReducedMotion } from "../../economy/FillBar.tsx";
import { assaultTestid } from "../testids.ts";

export type TowerProps = {
  day: AssaultDay;
  content: AssaultContent;
  constants: AssaultConstants;
  record: AssaultRecord;
  /** The floor the climber stands on; 0 is the foot of the tower (`climberFloor`). */
  climber: number;
  /** The floor the climber came from, after a won level: the climber then climbs in rather than stands. */
  climbedFrom?: number;
  /** The floor Try again starts from, marked on it. */
  restartAt?: number;
};

function Flag(): ReactElement {
  return (
    <svg className="assault-flag" viewBox="0 0 16 16" aria-hidden="true" focusable="false">
      <path d="M3 15V1" />
      <path d="M3 2h10l-3 3 3 3H3z" />
    </svg>
  );
}

function Climber({ motion }: { motion: "climb" | "still" }): ReactElement {
  return (
    <span className="assault-climber" role="img" aria-label={t("You are here")} data-motion={motion} data-testid={assaultTestid.climber}>
      <svg viewBox="0 0 16 16" aria-hidden="true" focusable="false">
        <circle cx="8" cy="3.5" r="2.5" />
        <path d="M8 6v6M4 9l4-2 4 2M5 15l3-3 3 3" />
      </svg>
    </span>
  );
}

function Battlements(): ReactElement {
  return (
    <svg className="assault-battlements" viewBox="0 0 80 8" preserveAspectRatio="none" aria-hidden="true" focusable="false">
      <path d="M0 8V0h10v4h10V0h10v4h10V0h10v4h10V0h10v4h10V0h0v8z" />
    </svg>
  );
}

export function Tower({ day, content, constants, record, climber, climbedFrom, restartAt }: TowerProps): ReactElement {
  useLocale();
  const reduced = useReducedMotion();
  const motion = climbedFrom !== undefined && climbedFrom !== climber && !reduced ? "climb" : "still";
  const list = useRef<HTMLOListElement | null>(null);
  useEffect(() => {
    // #8812: only the list is scrolled. `scrollIntoView` also scrolls every ancestor, the page included.
    const tower = list.current;
    if (tower === null) return;
    const here = tower.querySelector('[data-standing="true"]');
    if (here === null) {
      tower.scrollTop = tower.scrollHeight;
      return;
    }
    const view = tower.getBoundingClientRect();
    // A floor's edges from the top of the list's content. By rectangles: the list is not the floors' offset parent.
    const edges = (floor: Element): { top: number; bottom: number } => {
      const rect = floor.getBoundingClientRect();
      return { top: rect.top - view.top + tower.scrollTop, bottom: rect.bottom - view.top + tower.scrollTop };
    };
    const standing = edges(here);
    let scroll = (standing.top + standing.bottom - view.height) / 2;
    const restart = tower.querySelector('[data-restart="true"]');
    if (restart !== null) {
      const other = edges(restart);
      const top = Math.min(standing.top, other.top);
      const bottom = Math.max(standing.bottom, other.bottom);
      // Both floors in view where they fit together; otherwise the climber's floor stays centred.
      if (bottom - top <= view.height) scroll = Math.min(Math.max(scroll, bottom - view.height), top);
    }
    tower.scrollTop = scroll;
  }, [climber, restartAt]);
  // Top floor first, so a reader hears the tower from its summit down, as it is drawn.
  const floors = [...day.levels].sort((a, b) => b.level - a.level);

  return (
    <div className="assault-tower-wrap">
      <p className="assault-tower-height" data-testid={assaultTestid.towerHeight}>
        {climber === 0
          ? t("At the foot of the tower")
          : t("Floor {floor} of {total}", { floor: formatNumber(climber), total: formatNumber(constants.levels) })}
      </p>
      <div className="assault-tower-frame">
        <Battlements />
        <ol ref={list} className="assault-tower" data-testid={assaultTestid.tower}>
          {floors.map((level) => {
            const doctrine = content.doctrines.find((candidate) => candidate.id === level.doctrine);
            const beaten = level.level <= record.best;
            const commander = constants.commanderLevels.includes(level.level);
            const checkpoint = constants.checkpoints.includes(level.level);
            const summit = level.level === constants.levels;
            const here = level.level === climber;
            return (
              <li
                key={level.level}
                className="assault-floor"
                data-testid={assaultTestid.level(level.level)}
                data-beaten={beaten ? "true" : undefined}
                data-next={level.level === record.best + 1 ? "true" : undefined}
                data-commander={commander ? "true" : undefined}
                data-checkpoint={checkpoint ? "true" : undefined}
                data-summit={summit ? "true" : undefined}
                data-standing={here ? "true" : undefined}
                data-restart={level.level === restartAt ? "true" : undefined}
              >
                <span className="assault-floor__name">
                  {t("Level {level}: {enemy}", { level: formatNumber(level.level), enemy: t(level.enemy) })}
                </span>
                {doctrine === undefined ? null : <span>{t(doctrine.name)}</span>}
                {commander ? <span className="assault-floor__badge">{t("Commander")}</span> : null}
                {checkpoint ? (
                  <span className="assault-floor__flag">
                    <Flag />
                    {t("Checkpoint")}
                  </span>
                ) : null}
                {summit ? <span className="assault-floor__badge">{t("Summit")}</span> : null}
                {beaten ? <span>{t("Beaten")}</span> : null}
                {level.level === restartAt ? <span>{t("Try again starts here")}</span> : null}
                {here ? <Climber motion={motion} /> : null}
              </li>
            );
          })}
        </ol>
      </div>
    </div>
  );
}
