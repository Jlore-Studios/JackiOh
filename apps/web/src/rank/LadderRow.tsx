// One row of a ladder (#8997), shared by `/leaderboard`, `/arena` and the puzzle leaderboards (#9174):
// the place (or crest) on the left, the player's name with its badge, a quiet second line, and a figure
// lined up on the right. It draws only what it is given: the order and the places are the server's
// (CLAUDE.md rule 7). The list it sits in is the caller's own `<ol>` or `<ul>` with the `ladder` class,
// which sets the left column's width (ladderRow.css).

import type { ReactElement, ReactNode } from "react";

import { t } from "../i18n/i18n.ts";

import "./ladderRow.css";

export type LadderRowProps = {
  /** The left cell: a place number or a crest. */
  place: ReactNode;
  /** The player or bot, in one line that is cut with an ellipsis when it must be. */
  name: ReactNode;
  /** What stands beside the name; under it on a phone. */
  badge?: ReactNode;
  /** A quiet second line. */
  note?: ReactNode;
  /** The right-hand column's parts: side by side with a "·" between, or stacked on a phone. */
  figure?: readonly string[];
  /** The viewer's own row: its ground, its edge and "(you)". */
  you?: boolean;
  testId?: string;
};

export function LadderRow({ place, name, badge, note, figure, you = false, testId }: LadderRowProps): ReactElement {
  return (
    <li className="ladder-row" data-you={you ? "you" : undefined} data-testid={testId}>
      <span className="ladder-row__place">{place}</span>
      <span className="ladder-row__who">
        <span className="ladder-row__head">
          <span className="ladder-row__name">{name}</span>
          {you ? <span className="ladder-row__you">{t("(you)")}</span> : null}
        </span>
        {badge === undefined ? null : <span className="ladder-row__badge">{badge}</span>}
        {note === undefined ? null : <span className="ladder-row__note">{note}</span>}
      </span>
      {figure === undefined ? null : (
        <span className="ladder-row__figure">
          {figure.map((part, at) => (
            <span key={at} className="ladder-row__part">
              {at === 0 ? null : (
                <span className="ladder-row__sep" aria-hidden="true">
                  ·
                </span>
              )}
              {part}
            </span>
          ))}
        </span>
      )}
    </li>
  );
}
