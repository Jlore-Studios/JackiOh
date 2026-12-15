// #7429: what an engine-free screen shows in a face's place when the module or the scene tables did not
// load, in `EngineGate`'s words (main.tsx); its Try again asks again for every face on the screen.

import type { ReactElement } from "react";

import { shellTestid } from "../auth/testids.ts";
import { t } from "../i18n/i18n.ts";

export function EngineFailedNotice({ retry }: { retry: () => void }): ReactElement {
  return (
    <div className="engine-failed-notice" data-testid={shellTestid.engineNotice}>
      <p className="notice" role="alert">
        {t("The game didn't load. Check your connection, then try again.")}
      </p>
      <button type="button" className="button-primary" data-testid={shellTestid.engineNoticeRetry} onClick={retry}>
        {t("Try again")}
      </button>
    </div>
  );
}
