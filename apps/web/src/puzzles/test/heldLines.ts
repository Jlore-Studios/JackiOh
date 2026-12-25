// R9218000: what the Puzzles screens' tests share for a line held while its read is out. Test support only.

import { expect } from "vitest";

import type { Reply } from "../../test/stubServer.ts";

/** A read that answers only when the test does. */
export function heldReply(): { reply: Promise<Reply>; release: (reply: Reply) => void } {
  let release: (reply: Reply) => void = () => {};
  const reply = new Promise<Reply>((resolve) => {
    release = resolve;
  });
  return {
    reply,
    release: (answer) => {
      release(answer);
    },
  };
}

/** The line under `root` that `selector` names. */
export function lineIn(root: Element, selector: string): Element {
  const found = root.querySelectorAll(selector);
  expect(found, selector).toHaveLength(1);
  return found[0] as Element;
}

/** `line` keeps its room, unseen and unread. */
export function expectHeld(line: Element): void {
  expect(line).toHaveClass("puzzles-held");
  expect(line).toHaveAttribute("aria-hidden", "true");
}

export function expectShown(line: Element): void {
  expect(line).not.toHaveClass("puzzles-held");
  expect(line).not.toHaveAttribute("aria-hidden");
}
