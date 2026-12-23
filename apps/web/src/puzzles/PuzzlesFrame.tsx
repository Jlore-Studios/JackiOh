// The page every Puzzles screen without a board stands on (#8360): the top bar and one panel.

import type { ReactElement, ReactNode } from "react";

import "../auth/tavern.css";
import { BackLink } from "../routes/nav.tsx";
import "./puzzles.css";

export function PuzzlesFrame({ title, back, testId, children }: { title: string; back: string; testId?: string; children: ReactNode }): ReactElement {
  return (
    <div className="app-shell tavern puzzles" data-testid={testId}>
      <BackLink to={back} title={title} />
      <section className="panel panel--auth puzzles-panel">{children}</section>
    </div>
  );
}
