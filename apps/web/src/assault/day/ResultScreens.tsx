// The screens after an Assault fight; the Assault reducer already decided the result.

import type { ReactElement, ReactNode } from "react";

import type { AssaultConstants, AssaultContent, AssaultDay, AssaultRecord } from "@jackioh/run";

import { formatNumber, t } from "../../i18n/i18n.ts";
import { assaultTurnsWord } from "../../game/countWords.ts";
import { paths } from "../../net/navigate.ts";
import { BackLink } from "../../routes/nav.tsx";
import { Wordmark } from "../../routes/Wordmark.tsx";
import { FinishRow } from "../../shell/FinishRow.tsx";
import { assaultTestid } from "../testids.ts";
import { highestCheckpoint } from "../tower.ts";
import { Tower } from "./Tower.tsx";

/** What the tower on a result screen draws from; absent, the screen draws none. */
export type TowerContext = {
  day: AssaultDay;
  content: AssaultContent;
  constants: AssaultConstants;
  record: AssaultRecord;
};

/** R1581000: `refusalLine` is the page's, drawn above the scrolling region. */
type ResultFrameProps = { children: ReactNode; refusalLine: ReactNode };

function ResultFrame({ children, refusalLine }: ResultFrameProps): ReactElement {
  return (
    <div className="app-shell tavern assault-screen one-screen" data-testid={assaultTestid.result}>
      <BackLink to={paths.tower} title={t("The Tower")} />
      {refusalLine}
      <section className="panel panel--auth assault-panel one-screen__frame">
        <Wordmark />
        <div className="one-screen__body one-screen__stack">{children}</div>
      </section>
    </div>
  );
}

function RecordLine({ record }: { record: AssaultRecord }): ReactElement {
  return (
    <p data-testid={assaultTestid.record}>
      {t("Best: level {best} · Attempts: {attempts}", {
        best: formatNumber(record.best),
        attempts: formatNumber(record.attempts),
      })}
    </p>
  );
}

export function AfterLevelScreen(
  { beaten, next, tower, onContinue, refusalLine }: {
    beaten: number; next: number; tower?: TowerContext; onContinue(): void; refusalLine?: ReactNode;
  },
): ReactElement {
  return (
    <ResultFrame refusalLine={refusalLine}>
      <h2>{t("Level {level} beaten", { level: formatNumber(beaten) })}</h2>
      <p>{t("The next enemy is waiting at level {level}.", { level: formatNumber(next) })}</p>
      {/* #8350: the climber moves up one floor, from the one just beaten to the next. */}
      {tower === undefined ? null : <Tower {...tower} climber={next} climbedFrom={beaten} />}
      <FinishRow>
        <button type="button" className="button-primary" onClick={onContinue}>{t("Continue")}</button>
      </FinishRow>
    </ResultFrame>
  );
}

export function LostScreen(
  { record, tower, onTryAgain, onBack, refusalLine }: {
    record: AssaultRecord; tower?: TowerContext; onTryAgain(): void; onBack(): void; refusalLine?: ReactNode;
  },
): ReactElement {
  return (
    <ResultFrame refusalLine={refusalLine}>
      <h2>{t("The Assault repelled you")}</h2>
      <p>{t("Your record is kept. Start again from level 1 or your highest checkpoint.")}</p>
      <RecordLine record={record} />
      {/* #8350: the highest floor reached, and the checkpoint Try again starts from. */}
      {tower === undefined ? null : (
        <Tower {...tower} climber={record.best} restartAt={highestCheckpoint(record.checkpoints)} />
      )}
      <FinishRow>
        <button type="button" className="button-primary" onClick={onTryAgain}>{t("Try again")}</button>
        <button type="button" onClick={onBack}>{t("Back")}</button>
      </FinishRow>
    </ResultFrame>
  );
}

export function RepelledScreen(
  { record, turns, tower, onBack, refusalLine }: {
    record: AssaultRecord; turns: number; tower?: TowerContext; onBack(): void; refusalLine?: ReactNode;
  },
): ReactElement {
  return (
    <ResultFrame refusalLine={refusalLine}>
      <h2>{t("Assault repelled")}</h2>
      <p>
        {assaultTurnsWord(turns)}
      </p>
      <RecordLine record={record} />
      {/* #8350: in a repelled week the climber stands on the summit. */}
      {tower === undefined ? null : <Tower {...tower} climber={tower.constants.levels} />}
      <FinishRow>
        <button type="button" className="button-primary" onClick={onBack}>{t("Back to this week")}</button>
      </FinishRow>
    </ResultFrame>
  );
}

export function AbandonedScreen(
  { record, onBack, refusalLine }: { record: AssaultRecord; onBack(): void; refusalLine?: ReactNode },
): ReactElement {
  return (
    <ResultFrame refusalLine={refusalLine}>
      <h2>{t("Attempt abandoned")}</h2>
      <p>{t("The week's record is kept.")}</p>
      <RecordLine record={record} />
      <FinishRow>
        <button type="button" className="button-primary" onClick={onBack}>{t("Back to this week")}</button>
      </FinishRow>
    </ResultFrame>
  );
}
