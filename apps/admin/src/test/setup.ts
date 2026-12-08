// Vitest setup: jest-dom's matchers, and each test starts on an empty page, empty storage, no stubs and no
// hash (the dashboard's open tab).

import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach, vi } from "vitest";

afterEach(() => {
  cleanup();
  vi.unstubAllEnvs();
  vi.unstubAllGlobals();
  vi.useRealTimers();
  vi.restoreAllMocks();
  if (typeof window !== "undefined") {
    window.sessionStorage.clear();
    window.localStorage.clear();
    window.history.replaceState(null, "", window.location.pathname);
  }
});
