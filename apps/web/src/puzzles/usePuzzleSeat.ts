// Whose puzzles these are (#8360, R8360002): an active account's are kept and rated, anyone else's are a guest's
// (R8356004), a pending account's among them, since the server answers its token with a refusal.

import type { ReadFailure } from "../net/gate.ts";
import { useAccount } from "../net/gate.ts";

export type PuzzleSeat =
  | { kind: "loading" }
  | { kind: "guest" }
  | { kind: "player" }
  /** The account could not be read, so nobody knows whether an attempt would be kept. */
  | { kind: "failed"; failure: ReadFailure; retry: () => void };

export function usePuzzleSeat(): PuzzleSeat {
  const account = useAccount();
  switch (account.kind) {
    case "loading":
      return { kind: "loading" };
    case "anonymous":
      return { kind: "guest" };
    case "error":
      return {
        kind: "failed",
        failure: account,
        retry: account.retry ?? ((): void => window.location.reload()),
      };
    case "ready":
      return account.me.profile.status === "active" ? { kind: "player" } : { kind: "guest" };
  }
}
