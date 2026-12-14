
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
