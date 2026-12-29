// R10041001: draws what writes by the account's cosmetics only once the session's ownership read (cards/ownedFullArt.ts)
// has answered. Until then `ViewerAccountCosmetics` counts the ledger as empty (R1833000), which a picker that stores what
// it shows must not take for an answer. The answer and what is drawn over it change together, so neither is a render ahead.

import { useEffect, useState, type ReactElement, type ReactNode } from "react";

import { sessionIdFromToken } from "../auth/redirect.ts";
import { AccountCosmeticsOwned, useOwnsAccountCosmetic } from "../cards/cosmetics.ts";
import { FULL_ART_GATED } from "../cards/fullArt.ts";
import { forgetOwnedCosmetics, readOwnedAccountCosmetics } from "../cards/ownedFullArt.ts";

type AccountCosmeticsReadProps = {
  /** Null where no account's read decides (signed out): the children are drawn as they are. */
  token: string | null;
  loading: ReactElement;
  failed: (cause: unknown, retry: () => void) => ReactElement;
  children: ReactNode;
};

export function AccountCosmeticsRead({ token, loading, failed, children }: AccountCosmeticsReadProps): ReactElement {
  // A renewed token of the same session keeps its answer.
  const session = token === null ? null : (sessionIdFromToken(token) ?? token);
  const [owned, setOwned] = useState<{ session: string; ids: ReadonlySet<string> } | null>(null);
  const [failure, setFailure] = useState<{ session: string; cause: unknown } | null>(null);
  const [tries, setTries] = useState(0);
  // It changes when the `ViewerAccountCosmetics` above reads again (an unlock, R1953001); the session's read is shared.
  const above = useOwnsAccountCosmetic();
  useEffect(() => {
    if (!FULL_ART_GATED || token === null || session === null) return undefined;
    let current = true;
    readOwnedAccountCosmetics(token).then(
      (ids) => {
        if (!current) return;
        setOwned({ session, ids });
        setFailure(null);
      },
      (cause: unknown) => {
        if (current) setFailure({ session, cause });
      },
    );
    return () => {
      current = false;
    };
  }, [token, session, above, tries]);

  if (!FULL_ART_GATED || session === null) return <>{children}</>;
  if (owned !== null && owned.session === session) return <AccountCosmeticsOwned owned={owned.ids}>{children}</AccountCosmeticsOwned>;
  if (failure === null || failure.session !== session) return loading;
  return failed(failure.cause, () => {
    setFailure(null);
    setTries((count) => count + 1);
    forgetOwnedCosmetics();
  });
}
