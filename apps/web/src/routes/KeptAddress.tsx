import { useEffect } from "react";

import { navigate } from "../net/navigate.ts";

/** An address kept for old links: it moves to `to` in place, its own query after `to`'s. */
export function KeptAddress({ to }: { to: string }): null {
  useEffect(() => {
    const [path = "", asked] = to.split("?");
    const query = new URLSearchParams(asked);
    for (const [key, value] of new URLSearchParams(window.location.search)) if (!query.has(key)) query.set(key, value);
    navigate(`${path}?${query.toString()}`, { replace: true });
  }, [to]);
  return null;
}
