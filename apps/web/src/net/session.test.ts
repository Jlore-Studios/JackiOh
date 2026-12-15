// Where a session is kept (SPEC R632, §9.2): in the tab's `sessionStorage`, never in `localStorage`.
// The gate's side (another tab's sign-out leaves this tab signed in) is in routes/shell-gate.test.tsx.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  E2E_SESSION_STORAGE_KEY,
  SESSION_STORAGE_KEY,
  clearSession,
  isSessionStorageKey,
  readSession,
  writeSession,
  type Session,
} from "./session.ts";

const TAB: Session = { accessToken: "tab-token", refreshToken: "tab-refresh", expiresAt: 1_900_000_000 };
const OLDER: Session = { accessToken: "older-token", refreshToken: "older-refresh", expiresAt: 1_900_000_001 };
const FIXTURE = { accessToken: "fixture-token" };

function tabRaw(): string | null {
  return window.sessionStorage.getItem(SESSION_STORAGE_KEY);
}

function sharedRaw(key: string): string | null {
  return window.localStorage.getItem(key);
}

beforeEach(() => {
  window.localStorage.clear();
  window.sessionStorage.clear();
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllEnvs();
});

describe("R632 a session belongs to its tab", () => {
  it("R632 writes a sign-in to the tab's sessionStorage and nothing to localStorage", () => {
    writeSession(TAB);

    expect(JSON.parse(tabRaw() ?? "null")).toEqual(TAB);
    expect(sharedRaw(SESSION_STORAGE_KEY)).toBeNull();
    expect(window.localStorage.length).toBe(0);
    expect(readSession()).toEqual(TAB);
  });

  it("R632 a sign-in or a renewal deletes the copy an older build left in localStorage", () => {
    window.localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify(OLDER));

    writeSession(TAB);

    expect(sharedRaw(SESSION_STORAGE_KEY)).toBeNull();
    expect(readSession()).toEqual(TAB);
  });

  it("R632 moves a session an older build left in localStorage into this tab, and deletes it there", () => {
    window.localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify(OLDER));

    expect(readSession()).toEqual(OLDER);

    expect(JSON.parse(tabRaw() ?? "null")).toEqual(OLDER);
    expect(sharedRaw(SESSION_STORAGE_KEY)).toBeNull();
    expect(readSession()).toEqual(OLDER);
  });

  it("R632 prefers the tab's own session to one in localStorage and leaves the tab's alone", () => {
    window.sessionStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify(TAB));
    window.localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify(OLDER));

    expect(readSession()).toEqual(TAB);
    expect(JSON.parse(tabRaw() ?? "null")).toEqual(TAB);
  });

  // `build:e2e` and the component specs are `development`, the unit tests `test`; `build` and `build:staging` are
  // `production`, where Vite folds each MODE test away (scripts/check-production-bundle.mjs holds the bundle to it).
  it("R632 reads the end-to-end fixtures' session in development and test builds only", () => {
    for (const mode of ["development", "test"]) {
      vi.stubEnv("MODE", mode);
      window.localStorage.setItem(E2E_SESSION_STORAGE_KEY, JSON.stringify(FIXTURE));
      expect(readSession(), mode).toEqual(FIXTURE);
      expect(isSessionStorageKey(E2E_SESSION_STORAGE_KEY), mode).toBe(true);
      clearSession();
      expect(sharedRaw(E2E_SESSION_STORAGE_KEY), mode).toBeNull();
    }
  });

  it("R632 a production build reads no end-to-end fixtures' session, re-reads on no change to it, and leaves it in place", () => {
    vi.stubEnv("MODE", "production");
    window.localStorage.setItem(E2E_SESSION_STORAGE_KEY, JSON.stringify(FIXTURE));

    expect(readSession()).toBeNull();
    expect(isSessionStorageKey(E2E_SESSION_STORAGE_KEY)).toBe(false);
    expect(isSessionStorageKey(SESSION_STORAGE_KEY)).toBe(true);
    expect(isSessionStorageKey("jackioh.other")).toBe(false);

    // The tab's own session and an older build's copy are read as before.
    window.localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify(OLDER));
    expect(readSession()).toEqual(OLDER);
    writeSession(TAB);
    expect(readSession()).toEqual(TAB);

    clearSession();
    expect(tabRaw()).toBeNull();
    expect(readSession()).toBeNull();
    expect(JSON.parse(sharedRaw(E2E_SESSION_STORAGE_KEY) ?? "null")).toEqual(FIXTURE);
  });

  it("R632 still reads the end-to-end fixtures' session from localStorage when the tab has none", () => {
    window.localStorage.setItem(E2E_SESSION_STORAGE_KEY, JSON.stringify(FIXTURE));
    expect(readSession()).toEqual(FIXTURE);
    // Reading it moves nothing: the fixtures' key is a contract of the fixed specs.
    expect(sharedRaw(E2E_SESSION_STORAGE_KEY)).not.toBeNull();
    expect(tabRaw()).toBeNull();

    writeSession(TAB);
    expect(readSession()).toEqual(TAB);
  });

  // #3899 (`docs/implicit-states.md`, state 4, W7): an older build's copy and the fixtures' session, no tab one.
  it("R632 an older build's session moves into the tab ahead of the fixtures' session, which stays", () => {
    window.localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify(OLDER));
    window.localStorage.setItem(E2E_SESSION_STORAGE_KEY, JSON.stringify(FIXTURE));

    expect(readSession()).toEqual(OLDER);

    expect(JSON.parse(tabRaw() ?? "null")).toEqual(OLDER);
    expect(sharedRaw(SESSION_STORAGE_KEY)).toBeNull();
    expect(JSON.parse(sharedRaw(E2E_SESSION_STORAGE_KEY) ?? "null")).toEqual(FIXTURE);
    expect(readSession()).toEqual(OLDER);
  });

  it("R632 a sign-out clears the tab's session, any copy in localStorage and the fixtures' session", () => {
    window.sessionStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify(TAB));
    window.localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify(OLDER));
    window.localStorage.setItem(E2E_SESSION_STORAGE_KEY, JSON.stringify(FIXTURE));

    clearSession();

    expect(tabRaw()).toBeNull();
    expect(sharedRaw(SESSION_STORAGE_KEY)).toBeNull();
    expect(sharedRaw(E2E_SESSION_STORAGE_KEY)).toBeNull();
    expect(readSession()).toBeNull();
  });

  it("R632 treats anything but a stored access token as no session", () => {
    window.sessionStorage.setItem(SESSION_STORAGE_KEY, "not json");
    expect(readSession()).toBeNull();
    window.sessionStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify({ accessToken: "" }));
    expect(readSession()).toBeNull();
    window.sessionStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify({ refreshToken: "r" }));
    expect(readSession()).toBeNull();
  });

  it("R632 never throws on blocked storage: there is no session, and writing and clearing do nothing", () => {
    const blocked = (): never => {
      throw new DOMException("blocked", "SecurityError");
    };

    vi.spyOn(Storage.prototype, "getItem").mockImplementation(blocked);
    expect(readSession()).toBeNull();
    vi.restoreAllMocks();

    vi.spyOn(Storage.prototype, "setItem").mockImplementation(blocked);
    expect(() => {
      writeSession(TAB);
    }).not.toThrow();
    vi.restoreAllMocks();

    vi.spyOn(Storage.prototype, "removeItem").mockImplementation(blocked);
    expect(() => {
      clearSession();
    }).not.toThrow();
    vi.restoreAllMocks();

    // A private window or blocked site data: merely touching the storage throws.
    const names = ["sessionStorage", "localStorage"] as const;
    const saved = names.map((name) => [name, Object.getOwnPropertyDescriptor(window, name)] as const);
    for (const name of names) Object.defineProperty(window, name, { configurable: true, get: blocked });
    try {
      expect(readSession()).toBeNull();
      expect(() => {
        writeSession(TAB);
        clearSession();
      }).not.toThrow();
    } finally {
      for (const [name, descriptor] of saved) {
        if (descriptor !== undefined) Object.defineProperty(window, name, descriptor);
      }
    }
  });

  it("R632 keeps reading an older build's session when the tab's storage refuses the move", () => {
    window.localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify(OLDER));
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("quota", "QuotaExceededError");
    });

    expect(readSession()).toEqual(OLDER);
    // Not deleted from the one place it is kept, so the next read can move it.
    expect(sharedRaw(SESSION_STORAGE_KEY)).not.toBeNull();
  });
});

describe("R6985000 a session the device could not keep", () => {
  const refuse = (): void => {
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("quota", "QuotaExceededError");
    });
  };

  it("R6985000 writeSession says whether the session was kept", () => {
    expect(writeSession(TAB)).toBe(true);
    expect(JSON.parse(tabRaw() ?? "null")).toEqual(TAB);

    refuse();
    expect(writeSession(OLDER)).toBe(false);
    vi.restoreAllMocks();

    // No storage at all is not kept either.
    const saved = Object.getOwnPropertyDescriptor(window, "sessionStorage");
    Object.defineProperty(window, "sessionStorage", {
      configurable: true,
      get: () => {
        throw new DOMException("blocked", "SecurityError");
      },
    });
    try {
      expect(writeSession(TAB)).toBe(false);
    } finally {
      if (saved !== undefined) Object.defineProperty(window, "sessionStorage", saved);
    }
  });

  it("R6985000 a refused session still works for the page, not after a reload; an older stored one does not come back", () => {
    writeSession(OLDER);
    refuse();
    expect(writeSession(TAB)).toBe(false);
    expect(readSession()).toEqual(TAB);
    vi.restoreAllMocks();
    // What a reload reads: storage alone, and the revoked older session is gone from it.
    expect(tabRaw()).toBeNull();
  });

  it("R6985000 a later kept write or a sign-out ends the hold", () => {
    refuse();
    writeSession(TAB);
    vi.restoreAllMocks();
    expect(writeSession(OLDER)).toBe(true);
    expect(readSession()).toEqual(OLDER);

    refuse();
    writeSession(TAB);
    vi.restoreAllMocks();
    clearSession();
    expect(readSession()).toBeNull();
  });

  // docs/implicit-states.md W14 (unspecified, named for a person): R6985000 removes an older session from the
  // tab's storage, not the copy an older build left in localStorage, which a reload moves in again (W3).
  it("R6985000 a refused write leaves an older build's shared copy, which a reload reads again", async () => {
    window.localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify(OLDER));
    refuse();
    expect(writeSession(TAB)).toBe(false);
    expect(readSession(), "the page holds the refused session").toEqual(TAB);
    vi.restoreAllMocks();
    expect(sharedRaw(SESSION_STORAGE_KEY)).not.toBeNull();

    // A reload: a fresh module, with no session held in memory.
    vi.resetModules();
    const reloaded = await import("./session.ts");
    expect(reloaded.readSession()).toEqual(OLDER);
  });

  // docs/implicit-states.md W15: the held session is read before the end-to-end fixtures' (R632 reads those
  // only when the tab has no session of its own), which stay.
  it("R6985000 a refused session is read before the end-to-end fixtures' session, which stays", () => {
    window.localStorage.setItem(E2E_SESSION_STORAGE_KEY, JSON.stringify(FIXTURE));
    refuse();
    expect(writeSession(TAB)).toBe(false);
    vi.restoreAllMocks();
    expect(readSession()).toEqual(TAB);
    expect(sharedRaw(E2E_SESSION_STORAGE_KEY)).not.toBeNull();
  });
});
