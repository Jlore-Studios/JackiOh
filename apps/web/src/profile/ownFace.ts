// The signed-in player's own picture and frame (#10042, R10042003), for a picture shown in the frame they wear and a
// frame round the picture they wear. `GET /api/profile` answers it (CLAUDE.md rule 7), read when a look first wants
// it; until then, signed out, or where the read fails, a face draws the default's.

import { useEffect, useState } from "react";

import { getProfile } from "../net/api.ts";
import { readSession } from "../net/session.ts";
import type { FacePicks } from "./face.ts";

/** What the account picked, read once for this mount while `wanted`; null until it answers. */
export function useOwnFace(wanted: boolean): FacePicks | null {
  const [face, setFace] = useState<FacePicks | null>(null);
  useEffect(() => {
    const token = wanted ? readSession()?.accessToken : undefined;
    if (token === undefined) return undefined;
    let canceled = false;
    getProfile(token).then(
      (profile) => {
        if (!canceled) setFace(profile.face ?? null);
      },
      () => undefined,
    );
    return () => {
      canceled = true;
    };
  }, [wanted]);
  return face;
}
