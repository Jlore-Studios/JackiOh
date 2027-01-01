// One way in on a mode's own screen (`battlegrounds/Door.tsx`, `jlards/Door.tsx`), styled by `battlegrounds/door.css`, which both
// load. A file of its own, so neither door's chunk pulls in the other's.

import type { ReactElement, ReactNode } from "react";

export function DoorPanel({ title, testid, children }: { title: string; testid: string; children: ReactNode }): ReactElement {
  return (
    <section className="lobby-card play-panel bg-door__panel" aria-labelledby={`${testid}-heading`} data-testid={testid}>
      <h2 id={`${testid}-heading`} className="play-panel__heading">
        {title}
      </h2>
      {children}
    </section>
  );
}
