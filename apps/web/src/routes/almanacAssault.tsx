// R8851002: the Almanac's "Show Infinite Assault" switch, in the Segmented's look beside Show card text (cardText.tsx).
// Off, as it opens the first time, the Almanac leaves out the Infinite Assault's cards and the chips only they bring; the
// device keeps the choice.

import type { ReactElement } from "react";

import { t } from "../i18n/i18n.ts";
import { createDeviceFlag, useDeviceFlag } from "../settings/deviceFlag.ts";
import { useKeptNotice } from "../settings/StorageNotice.tsx";

import "../tabs/tabs.css";

/** The localStorage key that holds "1" while the Almanac shows the Infinite Assault's cards. */
export const ALMANAC_ASSAULT_KEY = "jackioh.almanacAssault";

export const almanacAssaultTestid = { toggle: "almanac-assault-toggle" } as const;

const flag = createDeviceFlag(ALMANAC_ASSAULT_KEY);

export const resetAlmanacAssaultForTests = flag.resetForTests;

export function useAlmanacAssault(): { shown: boolean; toggle: () => void } {
  return useDeviceFlag(flag);
}

export function AssaultButton({ shown, onToggle }: { shown: boolean; onToggle: () => void }): ReactElement {
  const testid = almanacAssaultTestid.toggle;
  const kept = useKeptNotice({
    subscribe: flag.subscribe,
    isUnsaved: flag.isUnsaved,
    retryPersist: flag.retryPersist,
    testId: `storage-notice-${testid}`,
    retryTestId: `storage-retry-${testid}`,
  });
  return (
    <>
      <div className="segmented">
        <button
          type="button"
          className={`segmented__item ${shown ? "segmented__item--selected" : ""}`}
          data-testid={testid}
          aria-pressed={shown}
          onClick={() => {
            onToggle();
            kept.afterWrite();
          }}
        >
          {t("Show Infinite Assault")}
        </button>
      </div>
      {kept.notice}
    </>
  );
}
