// A read the server refuses with a 401 or a 403 mid-session. Both are durable (a dead token, an account that
// is no dev any more, a second-factor state that changed), never transient, so a reader reports them here
// instead of showing error text and asking again. The dashboard decides what each ends in (Dashboard.tsx).

import { createContext, useCallback, useContext } from "react";

import { ApiError } from "./api.ts";

export const UNAUTHORIZED = 401;
export const FORBIDDEN = 403;

/** Only a 401 or 403 the server sent: a 404, 429 or 500, a timeout or an unreachable server is not one. */
export function isAuthLoss(cause: unknown): cause is ApiError {
  return cause instanceof ApiError && (cause.status === UNAUTHORIZED || cause.status === FORBIDDEN);
}

export type AuthLossHandler = (refusal: ApiError) => void;

const AuthLossContext = createContext<AuthLossHandler | null>(null);

/** The dashboard provides the handler; a section rendered alone has none, and keeps its error text. */
export const AuthLossProvider = AuthLossContext.Provider;

/**
 * Reports `cause` when it is an auth loss and says whether it was one, so a reader skips its own error text:
 * `if (reportAuthLoss(cause)) return;`. The function is stable while the provided handler is.
 *
 * `forbiddenIsLoss: false` is for a read whose 403 can also be a refusal of one request from a dev who still
 * has full access: the game routes answer 403 to a dev who holds a seat in that match (R6024000), so only a
 * 401 ends the session there and a 403 stays the reader's error text.
 */
export function useAuthLoss(forbiddenIsLoss = true): (cause: unknown) => boolean {
  const handler = useContext(AuthLossContext);
  return useCallback(
    (cause: unknown) => {
      if (handler === null || !isAuthLoss(cause)) return false;
      if (cause.status === FORBIDDEN && !forbiddenIsLoss) return false;
      handler(cause);
      return true;
    },
    [handler, forbiddenIsLoss],
  );
}
