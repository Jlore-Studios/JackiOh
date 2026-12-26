// R6984000: the notice beside an account cosmetic's own tile when the device refused to keep its equip, with Try again.

import { isCosmeticsUnsaved, retryCosmeticsPersist, subscribeCosmeticsUnsaved, type CosmeticId } from "../cards/cosmetics.ts";
import { useKeptNotice } from "../settings/StorageNotice.tsx";
import { collectionTestid } from "./collection.ts";

const retryPersist = (): void => {
  retryCosmeticsPersist();
};

export function useEquipNotice(id: CosmeticId): ReturnType<typeof useKeptNotice> {
  const tile = collectionTestid.tile(id);
  return useKeptNotice({
    subscribe: subscribeCosmeticsUnsaved,
    isUnsaved: isCosmeticsUnsaved,
    retryPersist,
    testId: `${tile}-storage-notice`,
    retryTestId: `${tile}-storage-retry`,
  });
}
