// The screens after an Assault fight; the Assault reducer already decided the result.

import type { ReactElement, ReactNode } from "react";

import type { AssaultConstants, AssaultContent, AssaultDay, AssaultRecord } from "@jackioh/run";

import { formatNumber, t } from "../../i18n/i18n.ts";
import { assaultTurnsWord } from "../../game/countWords.ts";
import { paths } from "../../net/navigate.ts";
import { BackLink } from "../../routes/nav.tsx";
import { Wordmark } from "../../routes/Wordmark.tsx";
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

type ResultFrameProps = { children: ReactNode };

function ResultFrame({ children }: ResultFrameProps): ReactElement {
  return (
    <div className="app-shell tavern assault-screen" data-testid={assaultTestid.result}>
      <BackLink to={paths.tower} title={t("The Tower")} />
      <section className="panel panel--auth assault-panel">
        <Wordmark />
        {children}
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
  { beaten, next, tower, onContinue }: { beaten: number; next: number; tower?: TowerContext; onContinue(): void },
): ReactElement {
  return (
    <ResultFrame>
      <h2>{t("Level {level} beaten", { level: formatNumber(beaten) })}</h2>
      <p>{t("The next enemy is waiting at level {level}.", { level: formatNumber(next) })}</p>
      {/* #8350: the climber moves up one floor, from the one just beaten to the next. */}
      {tower === undefined ? null : <Tower {...tower} climber={next} climbedFrom={beaten} />}
      <button type="button" className="button-primary" onClick={onContinue}>{t("Continue")}</button>
    </ResultFrame>
  );
}

export function LostScreen(
  { record, tower, onTryAgain, onBack }: { record: AssaultRecord; tower?: TowerContext; onTryAgain(): void; onBack(): void },
): ReactElement {
  return (
    <ResultFrame>
      <h2>{t("The Assault repelled you")}</h2>
      <p>{t("Your record is kept. Start again from level 1 or your highest checkpoint.")}</p>
      <RecordLine record={record} />
      {/* #8350: the highest floor reached, and the checkpoint Try again starts from. */}
      {tower === undefined ? null : (
        <Tower {...tower} climber={record.best} restartAt={highestCheckpoint(record.checkpoints)} />
      )}
      <div className="assault-actions">
        <button type="button" className="button-primary" onClick={onTryAgain}>{t("Try again")}</button>
        <button type="button" onClick={onBack}>{t("Back")}</button>
      </div>
    </ResultFrame>
  );
}

export function RepelledScreen(
  { record, turns, tower, onBack }: { record: AssaultRecord; turns: number; tower?: TowerContext; onBack(): void },
): ReactElement {
  return (
    <ResultFrame>
      <h2>{t("Assault repelled")}</h2>
      <p>
        {assaultTurnsWord(turns)}
      </p>
      <RecordLine record={record} />
      {/* #8350: on a repelled day the climber stands on the summit. */}
      {tower === undefined ? null : <Tower {...tower} climber={tower.constants.levels} />}
      <button type="button" className="button-primary" onClick={onBack}>{t("Back to today")}</button>
    </ResultFrame>
  );
}

export function AbandonedScreen({ record, onBack }: { record: AssaultRecord; onBack(): void }): ReactElement {
  return (
    <ResultFrame>
      <h2>{t("Attempt abandoned")}</h2>
      <p>{t("The day's record is kept.")}</p>
      <RecordLine record={record} />
      <button type="button" className="button-primary" onClick={onBack}>{t("Back to today")}</button>
    </ResultFrame>
  );
}
