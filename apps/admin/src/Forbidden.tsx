// The server's refusal of an account that is no dev, as the boot gate (App.tsx) and a read that meets it
// mid-session (Dashboard.tsx) both show it: its message and Sign out, nothing else.

import type { ReactElement } from "react";

import { testids } from "./testids.ts";

export function Forbidden({ message, onSignOut }: { message: string; onSignOut: () => void }): ReactElement {
  return (
    <main className="narrow" data-testid={testids.forbidden}>
      <p role="alert" data-testid={testids.forbiddenMessage}>
        {message}
      </p>
      <button type="button" data-testid={testids.signOut} onClick={onSignOut}>
        Sign out
      </button>
    </main>
  );
}
