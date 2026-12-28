// What a fight against the AI shows around its board, for a dungeon run and Infinite Assault. Each screen imports
// the stylesheets, so the order they load in stays its own. The stages are functions, not components, so every
// stage roots in the one `FightShell` and React keeps its nodes from one to the next.

import type { ReactElement, ReactNode } from "react";

import { t } from "../i18n/i18n.ts";
import { reloadPage } from "../net/update.ts";
import { PageTitle } from "../routes/PageTitle.tsx";

export type FightStageTestids = Readonly<Record<"screen" | "loading" | "failed" | "retry" | "reload" | "noSetup" | "menu", string>>;

/** The setup, loading and failure screens are practice's reading column; the fight is its full-width board. */
export function FightShell({
  variant,
  testids,
  children,
}: {
  variant: "lobby" | "game";
  testids: FightStageTestids;
  children: ReactNode;
}): ReactElement {
  const shell = variant === "game" ? "app-shell app-shell--wide" : "app-shell tavern one-screen";
  return (
    <div className={`${shell} practice practice--${variant}`} data-testid={variant === "game" ? testids.screen : undefined}>
      {children}
    </div>
  );
}

export function fightNoSetup(testids: FightStageTestids): ReactElement {
  return (
    <FightShell variant="lobby" testids={testids}>
      <div className="practice-stage">
        <p className="notice" data-testid={testids.noSetup} role="alert">
          {t("This fight couldn't be set up.")}
        </p>
      </div>
    </FightShell>
  );
}

/** The game stopped: why, Try again, and Reload, which loads the page anew (R9589000). */
export function fightStopped(testids: FightStageTestids, failure: string | null, onRetry: () => void): ReactElement {
  return (
    <FightShell variant="lobby" testids={testids}>
      <div className="practice-stage">
        <PageTitle>{t("The fight stopped")}</PageTitle>
        <p className="notice" data-testid={testids.failed} role="alert">
          {t(failure ?? "Something went wrong while the game was running.")}
        </p>
        <button type="button" className="practice-play button-primary" data-testid={testids.retry} onClick={onRetry}>
          {t("Try again")}
        </button>
        <button type="button" className="practice-play button-primary" data-testid={testids.reload} onClick={() => reloadPage()}>
          {t("Reload")}
        </button>
      </div>
    </FightShell>
  );
}

export function fightShuffling(testids: FightStageTestids): ReactElement {
  return (
    <FightShell variant="lobby" testids={testids}>
      <div className="practice-stage">
        <div className="practice-shuffle" aria-hidden="true">
          <span />
          <span />
          <span />
        </div>
        <p className="practice-stage__status" data-testid={testids.loading} role="status">
          {t("Shuffling the decks…")}
        </p>
      </div>
    </FightShell>
  );
}

/** The board's Menu: mid-fight it asks first, and once the fight is `over` it leaves at once. */
export function FightMenuButton({
  testids,
  over,
  onClick,
}: {
  testids: FightStageTestids;
  over: boolean;
  onClick: () => void;
}): ReactElement {
  return (
    <button
      type="button"
      className="control control-practice-menu"
      data-testid={testids.menu}
      aria-haspopup={!over ? "dialog" : undefined}
      aria-label={t("Main menu")}
      title={t("Main menu")}
      onClick={onClick}
    >
      {t("Main menu")}
    </button>
  );
}
