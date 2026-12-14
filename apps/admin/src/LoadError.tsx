// A tab's failed read (#7188): the error, and Check again to ask the same read again, as the Live and Game tabs do.

import type { ReactElement } from "react";

import { testids } from "./testids.ts";

export function LoadError({ error, retry }: { error: string | null; retry: () => void }): ReactElement | null {
  if (error === null) return null;
  return (
    <>
      <p className="error" data-testid={testids.loadError}>
        {error}
      </p>
      <button type="button" data-testid={testids.loadAgain} onClick={retry}>
        Check again
      </button>
    </>
  );
}
