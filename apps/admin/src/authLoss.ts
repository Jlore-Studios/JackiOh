import { createContext, useCallback, useContext } from "react";

import { ApiError } from "./api.ts";

export const UNAUTHORIZED = 401;
export const FORBIDDEN = 403;

/** Only a 401 or 403 the server sent. */
export function isAuthLoss(cause: unknown): cause is ApiError {
  return cause instanceof ApiError && (cause.status === UNAUTHORIZED || cause.status === FORBIDDEN);
}

export type AuthLossHandler = (refusal: ApiError) => void;

const AuthLossContext = createContext<AuthLossHandler | null>(null);

export const AuthLossProvider = AuthLossContext.Provider;

/** Reports `cause` and says whether it was an auth loss. `forbiddenIsLoss: false` leaves a 403 as text (R6024000). */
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
