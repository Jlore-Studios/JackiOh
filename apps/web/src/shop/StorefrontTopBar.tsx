// The storefront's top bar (#5818, part of #5816): the way back, the Shop's name and, beside the
// Jlore pill the `BackLink` draws (which updates from `announceWallet` with no change needed), the
// held-packs badge: the total unopened packs, from the one cached `GET /api/packs` read the panels
// share (R3206000). It renders nothing until that read lands, and it redraws when a spend's answer
// folds into the kept packs. Part 4 (#5820) opens the held-packs tray on the Card Packs category;
// with no packs held the badge renders nothing and the tray is not offered.

import { useEffect, useState, type ReactElement } from "react";

import { t } from "../i18n/i18n.ts";
import { getPacks, keptPaths, type PacksResponse } from "../net/api.ts";
import { cachedRead, subscribeKept } from "../net/readCache.ts";
import { followInApp, BackLink } from "../routes/nav.tsx";
import { openTray } from "../packs/HeldPacksTray.tsx";
import { shopPath } from "./storefront.ts";

export const storefrontTopBarTestid = {
  /** The held-packs badge: the total unopened packs, opening the Card Packs category. */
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
  // With no packs held the badge renders nothing, and opening the tray is not offered.
  const badge =
    total === null || total === 0 ? null : (
      <a
        className="storefront-held"
        href={shopPath("packs")}
        onClick={(event) => {
          // The packs panel mounts on the navigation and reads the store open, expanding the tray.
          followInApp(shopPath("packs"))(event);
          if (event.defaultPrevented) openTray();
        }}
        data-testid={storefrontTopBarTestid.badge}
        aria-label={t("{total} unopened packs", { total })}
      >
        {total}
      </a>
    );
  return <BackLink title={t("Shop")}>{badge}</BackLink>;
}
