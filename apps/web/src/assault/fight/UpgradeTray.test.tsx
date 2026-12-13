// R711000: the Assault fight's upgrade tray prints its counts in the reader's digits.

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { arabicDigits, writeArabicDigits } from "../../test/otherDigits.ts";
import { UpgradeTray } from "./UpgradeTray.tsx";
import { assaultFightTestid } from "./testids.ts";

afterEach(() => {
  cleanup();
});

describe("R711000 the upgrade tray's counts", () => {
  it("R711000 the boost total and the stacks print in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      render(
        <UpgradeTray
          upgrades={[
            { kind: "heroArmor", stacks: 12 },
            { kind: "heroHealth", stacks: 2 },
          ]}
        />,
      );
      expect(screen.getByTestId(assaultFightTestid.upgradesOpen)).toHaveTextContent(`Boosts: ${arabicDigits(2)}`);
      fireEvent.click(screen.getByTestId(assaultFightTestid.upgradesOpen));
      expect(screen.getByTestId(assaultFightTestid.upgrade("heroArmor"))).toHaveTextContent(`×${arabicDigits(12)}`);
    } finally {
      restore();
    }
  });
});
