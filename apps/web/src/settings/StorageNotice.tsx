// R6984000: the notice a preference shows beside the switch that was flipped when the device
// refused to keep the choice, with Try again. The wording mirrors the R6915000 device phrasing
// ("this device could not keep …"), never the R1758000 account sentence, so the two lines a
// settings tab can show stay distinct. One shared component; each surface places its own with
// distinct test ids, next to the switch that was flipped.

import { useCallback, useState, useSyncExternalStore, type ReactElement } from "react";

import { TryAgainButton } from "../auth/AccountError.tsx";
import { t } from "../i18n/i18n.ts";
import type { DeviceFlag } from "./deviceFlag.ts";

export type StorageNoticeProps = {
  testId: string;
  retryTestId: string;
  onRetry: () => void;
};

export default function StorageNotice({ testId, retryTestId, onRetry }: StorageNoticeProps): ReactElement {
  return (
    <div className="storage-notice">
      <p className="notice" role="status" data-testid={testId}>
        {t("This device couldn't keep this setting, so it lasts only until you reload.")}
      </p>
      <TryAgainButton onRetry={onRetry} testId={retryTestId} />
    </div>
  );
}

export type KeptNoticeOptions = {
  /** Calls `listener` after every change to the store's kept/refused state. */
  subscribe: (listener: () => void) => () => void;
  /** Whether the device refused to keep the store's in-memory value, read synchronously. */
  isUnsaved: () => boolean;
  /** Keeps the store's in-memory value again. */
  retryPersist: () => void;
  testId: string;
  retryTestId: string;
};

/**
 * R6984000: arms the shared notice after the gesture handler's own write (`afterWrite`, called
 * synchronously after the write so the flag it reads is that write's), and clears it on a kept
 * retry or when the flag clears another way. Nothing renders from sync adoption, tab resets or
 * other tabs' writes: only an armed handler's own refused write, or its active retry, shows.
 */
export function useKeptNotice({
  subscribe,
  isUnsaved,
  retryPersist,
  testId,
  retryTestId,
}: KeptNoticeOptions): {
  notice: ReactElement | null;
  afterWrite: () => void;
  retry: () => void;
} {
  const unsaved = useSyncExternalStore(subscribe, isUnsaved, isUnsaved);
  const [armed, setArmed] = useState(false);
  const afterWrite = useCallback(() => {
    setArmed(isUnsaved());
  }, [isUnsaved]);
  const retry = useCallback(() => {
    retryPersist();
    setArmed(isUnsaved());
  }, [isUnsaved, retryPersist]);
  if (!armed || !unsaved) return { notice: null, afterWrite, retry };
  return { notice: <StorageNotice testId={testId} retryTestId={retryTestId} onRetry={retry} />, afterWrite, retry };
}

/** R6984000: the notice beside a device flag's own button, whose test id its own two are built on. */
export function useDeviceFlagNotice(flag: DeviceFlag, testid: string): ReturnType<typeof useKeptNotice> {
  return useKeptNotice({
    subscribe: flag.subscribe,
    isUnsaved: flag.isUnsaved,
    retryPersist: flag.retryPersist,
    testId: `storage-notice-${testid}`,
    retryTestId: `storage-retry-${testid}`,
  });
}
