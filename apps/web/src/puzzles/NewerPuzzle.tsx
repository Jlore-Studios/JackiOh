// R9308000: in place of a puzzle made with cards this page does not have, either game's: the newer build on its way, or
// that it needs one.

import type { ReactElement } from "react";

import "../auth/tavern.css";
import { t } from "../i18n/i18n.ts";
import { reloadPage } from "../net/update.ts";
import "../practice/practice.css";
import { PageTitle } from "../routes/PageTitle.tsx";
import { puzzlesTestid } from "./testids.ts";

export function NewerPuzzle({ reloading, heading, onLeave }: { reloading: boolean; heading: string; onLeave: () => void }): ReactElement {
  return (
    <div className="app-shell tavern one-screen practice practice--lobby">
      <div className="practice-stage">
        {reloading ? (
          <p className="notice" role="alert" data-testid={puzzlesTestid.updating}>
            {t("JackiOh was just updated. Loading the new version…")}
          </p>
        ) : (
          <>
            <PageTitle>{heading}</PageTitle>
            <p className="notice" role="alert" data-testid={puzzlesTestid.outdated}>
              {t("This puzzle needs a newer version of the game. Reload the page in a moment to get it.")}
            </p>
            <button type="button" className="practice-play button-primary" data-testid={puzzlesTestid.outdatedReload} onClick={() => reloadPage()}>
              {t("Reload")}
            </button>
            <button type="button" className="button-secondary" data-testid={puzzlesTestid.leave} onClick={onLeave}>
              {t("Leave")}
            </button>
          </>
        )}
      </div>
    </div>
  );
}
