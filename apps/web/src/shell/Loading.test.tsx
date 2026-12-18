// The shell's brand panel draws its logo as a decorative image: it starts no native drag.

import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { ShellPanel } from "./Loading.tsx";

afterEach(() => {
  cleanup();
});

describe("ShellPanel", () => {
  it("the logo starts no native drag", () => {
    const { container } = render(<ShellPanel>waiting</ShellPanel>);
    expect(container.querySelector("img.shell-panel__logo"), "the shell logo starts no native drag").toHaveAttribute(
      "draggable",
      "false",
    );
  });
});
