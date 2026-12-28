// The tavern's own controls as pictures: what each does is its button's name and its note.

import type { ReactElement } from "react";

const PATHS = {
  refresh: "M19.5 9A8 8 0 0 0 5 8.2M4.5 15A8 8 0 0 0 19 15.8M4.6 3.6V8.6H9.6M19.4 20.4V15.4H14.4",
  freeze: "M12 2.5V21.5M3.8 7.2L20.2 16.8M20.2 7.2L3.8 16.8M9.4 4L12 6.4L14.6 4M9.4 20L12 17.6L14.6 20M3.6 10.6L7 9.7L6.1 6.2M20.4 13.4L17 14.3L17.9 17.8M20.4 10.6L17 9.7L17.9 6.2M3.6 13.4L7 14.3L6.1 17.8",
  tierUp: "M12 21V9M6.2 14L12 8L17.8 14M6.2 8.6L12 2.6L17.8 8.6",
} as const;

export function TavernIcon({ name }: { name: keyof typeof PATHS }): ReactElement {
  return (
    <svg className="bg-tavern-icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false">
      <path d={PATHS[name]} />
    </svg>
  );
}
