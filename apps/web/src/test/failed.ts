// R7364000: the failed state's shared test check.

import { expect } from "vitest";

import { loadFailedTestid } from "../failed/LoadFailed.tsx";
import { ApiRequestError, bodylessMessage } from "../net/api.ts";

export function bodyless(status = 404): ApiRequestError {
  return new ApiRequestError(status, { code: "internal", message: bodylessMessage(status) });
}

export function expectLoadFailed(words: HTMLElement, what?: string | RegExp): HTMLElement {
  const root = words.closest<HTMLElement>(`[data-testid="${loadFailedTestid.root}"]`);
  if (root === null) throw new Error("the words sit in no failed state");
  expect(root.querySelector(`[data-testid="${loadFailedTestid.mark}"]`)).toHaveAttribute("aria-hidden", "true");
  expect(root.querySelector("button")).not.toBeNull();
  if (what !== undefined) expect(root.querySelector(".failed-state__title")).toHaveTextContent(what);
  expect(root.querySelector(".failed-state__title")).not.toHaveTextContent(/the server answered|Error \d{3}/);
  expect(root).not.toHaveTextContent("the server answered");
  expect(root.querySelector(`[data-testid="${loadFailedTestid.reason}"]`)?.textContent ?? "").not.toBe("");
  return root;
}
