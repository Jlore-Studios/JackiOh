// R2388000: the rank a ranked match moved each seat to, drawn in the result panel as crests (#8996):
// the seat's name, its crest before, an arrow, its crest after and that rank's name. Presentation only
// (rule 7): it draws the ranks the server's read holds and works out none.

import type { ReactElement } from "react";

import Username from "../auth/Username.tsx";
import { t, useLocale } from "../i18n/i18n.ts";
import type { MatchRanksResponse, VisibleRank } from "../net/api.ts";
import { ProfileFace } from "../profile/ProfileFace.tsx";
import { rankCaption } from "./rank.ts";
import RankCrest from "./RankCrest.tsx";

import "./rankMoves.css";

export const rankMovesTestid = {
  /** One seat's rank before → after (`data-seat`). */
  move: "match-rank-move",
  /** The room kept, unseen, for the moves of a ranked result whose record has not landed yet. */
  waiting: "match-rank-moves-waiting",
  /** The two players of a result that moved no rank. */
  faces: "match-result-faces",
} as const;

export type RankMovesProps = {
  seats: MatchRanksResponse["seats"];
  /**
   * Keep the moves' room: the same lines, unseen, with each seat's present rank at both ends. No line's
   * height depends on which rank it holds (rankMoves.css), so nothing under it moves when the record lands.
   */
  waiting?: boolean;
};

type Move = { side: "p1" | "p2"; seat: MatchRanksResponse["seats"]["p1"]; before: VisibleRank; after: VisibleRank };

/** The viewer's move first, whichever seat they hold; a seat without both ends of one has none. */
function movesOf(seats: MatchRanksResponse["seats"], waiting: boolean): Move[] {
  return (["p1", "p2"] as const)
    .flatMap((side) => {
      const seat = seats[side];
      const before = waiting ? seat.rank : seat.rankBefore;
      const after = waiting ? seat.rank : seat.rankAfter;
      return before === undefined || after === undefined ? [] : [{ side, seat, before, after }];
    })
    .sort((one, other) => Number(other.seat.you) - Number(one.seat.you));
}

/** The result panel's seats (R10039002): their moves, or, with none (an unranked match, a series' earlier game), the two players alone. */
export function ResultSeats({ seats, waiting = false }: RankMovesProps): ReactElement {
  return movesOf(seats, waiting).length > 0 ? <RankMoves seats={seats} waiting={waiting} /> : <SeatFaces seats={seats} />;
}

export default function RankMoves({ seats, waiting = false }: RankMovesProps): ReactElement | null {
  useLocale();
  const moves = movesOf(seats, waiting);
  if (moves.length === 0) return null;
  // `div`s and `span`s, no `p`: the app shell dims every paragraph (index.css).
  return (
    <div
      className="rank-moves"
      data-waiting={waiting ? "true" : "false"}
      {...(waiting ? { "aria-hidden": true, "data-testid": rankMovesTestid.waiting } : {})}
    >
      {moves.map(({ side, seat, before, after }) => {
        const size = seat.you ? "large" : "small";
        return (
          <div
            key={side}
            className="rank-move"
            data-seat={side}
            data-you={seat.you ? "true" : "false"}
            {...(waiting ? {} : { "data-testid": rankMovesTestid.move })}
          >
            <div className="rank-move__name">
              <ProfileFace face={seat.face} size={seat.you ? "seat" : "row"} />
              <span className="rank-move__who">
                <Username name={seat.username} />
              </span>
              {seat.you ? <span className="rank-move__you">{t(" (you)")}</span> : null}
            </div>
            <div className="rank-move__row">
              {/* Before stays on the left of the arrow in any script's line. */}
              <span className="rank-move__crests" dir="ltr">
                <RankCrest rank={before} size={size} />
                <span className="rank-move__arrow">→</span>
                <RankCrest rank={after} size={size} />
              </span>
              <span className="rank-move__caption">{rankCaption(after)}</span>
            </div>
          </div>
        );
      })}
    </div>
  );
}

/** Both players of a result with no rank to show, the viewer first. */
function SeatFaces({ seats }: { seats: MatchRanksResponse["seats"] }): ReactElement {
  const order = [seats.p1, seats.p2].sort((one, other) => Number(other.you) - Number(one.you));
  return (
    <div className="rank-moves rank-moves--faces" data-testid={rankMovesTestid.faces}>
      {order.map((seat) => (
        <div key={seat.profileId} className="rank-move__name" data-you={seat.you ? "true" : "false"}>
          <ProfileFace face={seat.face} size="seat" />
          <span className="rank-move__who">
            <Username name={seat.username} />
          </span>
          {seat.you ? <span className="rank-move__you">{t(" (you)")}</span> : null}
        </div>
      ))}
    </div>
  );
}
