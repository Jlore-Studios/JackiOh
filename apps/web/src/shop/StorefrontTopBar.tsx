// The storefront's top bar (#5818, part of #5816): beside the `BackLink`'s Jlore pill (fed by `announceWallet`),
// the held-packs badge, from the one cached `GET /api/packs` read the panels share (R3206000). It renders
// nothing until that read lands and redraws when a spend's answer folds into the kept packs. It opens the
// tray (#5820) and always shows the count (#5816), zero included.

import { useEffect, useState, type ReactElement } from "react";

import { formatNumber, t } from "../i18n/i18n.ts";
import { getPacks, keptPaths, type PacksResponse } from "../net/api.ts";
import { cachedRead, subscribeKept } from "../net/readCache.ts";
import { followInApp, BackLink } from "../routes/nav.tsx";
import { openTray } from "../packs/HeldPacksTray.tsx";
import { shopPath } from "./storefront.ts";

export const storefrontTopBarTestid = {
  badge: "storefront-held",
} as const;

export default function StorefrontTopBar({ token }: { token: string }): ReactElement {
  const [info, setInfo] = useState<PacksResponse | null>(() => cachedRead<PacksResponse>(token, keptPaths.packs) ?? null);
  useEffect(() => {
    let canceled = false;
    getPacks(token).then(
      (answer) => {
        if (!canceled) setInfo(answer);
      },
      () => undefined,
    );
    // A spend's answer folds into the kept packs (`buyPack`); redraw from it, as the panels do.
    const stop = subscribeKept(keptPaths.packs, () => {
      if (canceled) return;
      const next = cachedRead<PacksResponse>(token, keptPaths.packs);
      if (next !== undefined) setInfo(next);
    });
    return () => {
      canceled = true;
      stop();
    };
  }, [token]);

  const total = info === null ? null : info.unopened.reduce((sum, entry) => sum + entry.count, 0);
  const badge =
    total === null ? null : (
      <a
        className="storefront-held"
        href={shopPath("packs")}
        onClick={(event) => {
          // The packs panel mounts on the navigation and reads the store open, expanding the tray.
          followInApp(shopPath("packs"))(event);
          if (event.defaultPrevented) openTray();
        }}
        data-testid={storefrontTopBarTestid.badge}
        aria-label={t("{total} unopened packs", { total: formatNumber(total) })}
      >
        {formatNumber(total)}
      </a>
    );
  return <BackLink title={t("Shop")}>{badge}</BackLink>;
}
