// #2160: the one read, write and removal every module makes of the browser's storage. A storage
// that throws (blocked site data, a full quota) or is missing reads as empty and keeps nothing.

import { afterEach, describe, expect, it } from "vitest";

import { getStored, getStoredRaw, parseStoredJson, readStoredJson, removeStored, setStored } from "./storage.ts";

const KEY = "jackioh.test.storage";

/** A storage whose every call throws, as a blocked or full one does. */
const refusing = {
  getItem: () => {
    throw new DOMException("blocked", "SecurityError");
  },
  setItem: () => {
    throw new DOMException("full", "QuotaExceededError");
  },
  removeItem: () => {
    throw new DOMException("blocked", "SecurityError");
  },
} as unknown as Storage;

afterEach(() => {
  window.localStorage.clear();
  window.sessionStorage.clear();
});

describe("getStoredRaw", () => {
  it("tells a value, a missing key and an unreadable storage apart", () => {
    expect(getStoredRaw(KEY)).toBeNull();
    setStored(KEY, "kept");
    expect(getStoredRaw(KEY)).toBe("kept");
    expect(getStoredRaw(KEY, refusing)).toBeUndefined();
    expect(getStoredRaw(KEY, null)).toBeUndefined();
  });

  it("keeps an empty string and malformed JSON as stored, unparsed", () => {
    setStored(KEY, "");
    expect(getStoredRaw(KEY)).toBe("");
    setStored(KEY, "{not json");
    expect(getStoredRaw(KEY)).toBe("{not json");
  });

  it("reads the storage it is named", () => {
    setStored(KEY, "this tab", window.sessionStorage);
    expect(getStoredRaw(KEY, window.sessionStorage)).toBe("this tab");
    expect(getStoredRaw(KEY)).toBeNull();
  });
});

describe("getStored, setStored and removeStored", () => {
  it("keep, read and forget a value, in localStorage unless another storage is named", () => {
    expect(getStored(KEY)).toBeNull();
    expect(setStored(KEY, "kept")).toBe(true);
    expect(window.localStorage.getItem(KEY)).toBe("kept");
    expect(getStored(KEY)).toBe("kept");
    removeStored(KEY);
    expect(getStored(KEY)).toBeNull();

    expect(setStored(KEY, "this tab", window.sessionStorage)).toBe(true);
    expect(getStored(KEY, window.sessionStorage)).toBe("this tab");
    expect(getStored(KEY)).toBeNull();
    removeStored(KEY, window.sessionStorage);
    expect(window.sessionStorage.getItem(KEY)).toBeNull();
  });

  it("read nothing and keep nothing from a storage that throws or is missing", () => {
    expect(getStored(KEY, refusing)).toBeNull();
    expect(setStored(KEY, "lost", refusing)).toBe(false);
    expect(() => removeStored(KEY, refusing)).not.toThrow();

    expect(getStored(KEY, null)).toBeNull();
    expect(setStored(KEY, "lost", null)).toBe(false);
    expect(() => removeStored(KEY, null)).not.toThrow();
  });
});

describe("readStoredJson", () => {
  const project = ({ mode }: Record<string, unknown>): { mode: string | null } => ({
    mode: mode === "bo1" ? "bo1" : null,
  });
  const fallback = (): { mode: string | null } => ({ mode: null });

  it("validated read falls back for absent, malformed and non-object storage", () => {
    expect(readStoredJson(KEY, project, fallback)).toEqual({ mode: null });
    window.localStorage.setItem(KEY, "{not json");
    expect(readStoredJson(KEY, project, fallback)).toEqual({ mode: null });
    window.localStorage.setItem(KEY, JSON.stringify("bo1"));
    expect(readStoredJson(KEY, project, fallback)).toEqual({ mode: null });
    window.localStorage.setItem(KEY, "null");
    expect(readStoredJson(KEY, project, fallback)).toEqual({ mode: null });
    expect(readStoredJson(KEY, project, fallback, refusing)).toEqual({ mode: null });
    expect(readStoredJson(KEY, project, fallback, null)).toEqual({ mode: null });
    // A fresh fallback every read, so no caller can mutate another's.
    const first = readStoredJson(KEY, project, fallback);
    const second = readStoredJson(KEY, project, fallback);
    expect(first).toEqual(second);
    expect(first).not.toBe(second);
  });

  it("validated read projects valid storage and falls back per-field", () => {
    window.localStorage.setItem(KEY, JSON.stringify({ mode: "bo1", extra: 7 }));
    expect(readStoredJson(KEY, project, fallback)).toEqual({ mode: "bo1" });
    window.localStorage.setItem(KEY, JSON.stringify({ mode: "bo9" }));
    expect(readStoredJson(KEY, project, fallback)).toEqual({ mode: null });
    // A projection that throws reads as the fallback too.
    window.localStorage.setItem(KEY, JSON.stringify({ mode: "bo1" }));
    expect(
      readStoredJson(KEY, () => {
        throw new Error("refusing projection");
      }, fallback),
    ).toEqual({ mode: null });
  });

  it("readStoredJson reads through a getItem-only store", () => {
    const readOnly: Pick<Storage, "getItem"> = { getItem: (key) => (key === KEY ? JSON.stringify({ mode: "bo1" }) : null) };
    expect(readStoredJson(KEY, project, fallback, readOnly)).toEqual({ mode: "bo1" });
    expect(readStoredJson("other", project, fallback, readOnly)).toEqual({ mode: null });
  });
});

describe("parseStoredJson", () => {
  const pass = (parsed: Record<string, unknown>): unknown => parsed;

  it("parseStoredJson falls back on null, malformed and non-object text and projects an array", () => {
    expect(parseStoredJson(null, pass, () => "fallback")).toBe("fallback");
    expect(parseStoredJson("{not json", pass, () => "fallback")).toBe("fallback");
    expect(parseStoredJson("7", pass, () => "fallback")).toBe("fallback");
    expect(parseStoredJson("null", pass, () => "fallback")).toBe("fallback");
    expect(parseStoredJson('{"a":1}', pass, () => "fallback")).toEqual({ a: 1 });
    expect(parseStoredJson("[1,2]", pass, () => "fallback")).toEqual([1, 2]);
    expect(
      parseStoredJson("{}", () => {
        throw new Error("refusing projection");
      }, () => "fallback"),
    ).toBe("fallback");
  });
});
