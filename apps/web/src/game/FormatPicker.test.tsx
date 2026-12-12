// R6371000: the Format picker lists All sets, Random format and each format with its sets from the engine's
// table, reports the pick, and the badge names a game's format (nothing for All sets).

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { FORMAT_TABLE } from "@jackioh/engine/config";

import { FormatBadge, FormatPicker, formatChoiceLabel, formatName } from "./FormatPicker.tsx";
import { PLAY_FORMAT_KEY, readPlayFormat, writePlayFormat } from "./playFormat.ts";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  window.localStorage.clear();
});

describe("R6371000 the Format picker", () => {
  it("R6371000 lists All sets, Random format, then each format with its sets", () => {
    render(<FormatPicker value="all" onChange={() => undefined} testid="fp" />);
    const options = Array.from(screen.getByTestId("fp").querySelectorAll("option")).map((option) => [option.value, option.textContent]);
    expect(options).toEqual([
      ["all", "All sets"],
      ["random", "Random format"],
      ...FORMAT_TABLE.map((row) => [row.format, `${row.name} (${row.sets.join(", ")})`]),
    ]);
    expect(formatChoiceLabel("classic")).toBe("Classic (Core, Classic, Classic+)");
  });

  it("R6371000 reports the pick, and a disabled picker (a guest's, the toast's) still shows it", () => {
    const onChange = vi.fn();
    const { rerender } = render(<FormatPicker value="all" onChange={onChange} testid="fp" />);
    fireEvent.change(screen.getByTestId("fp"), { target: { value: "core" } });
    expect(onChange).toHaveBeenCalledWith("core");
    rerender(<FormatPicker value="stinkyscape" onChange={onChange} testid="fp" disabled />);
    const select = screen.getByTestId<HTMLSelectElement>("fp");
    expect(select.disabled).toBe(true);
    expect(select.value).toBe("stinkyscape");
  });

  it("R6371000 the badge names the format, a drawn one as the one drawn, and draws nothing for All sets", () => {
    const { rerender } = render(<FormatBadge format="core" testid="badge" />);
    expect(screen.getByTestId("badge").textContent).toBe("Core");
    rerender(<FormatBadge format="meditative" testid="badge" />);
    expect(screen.getByTestId("badge").textContent).toBe("Meditative");
    expect(screen.getByTestId("badge").getAttribute("data-format")).toBe("meditative");
    rerender(<FormatBadge format="all" testid="badge" />);
    expect(screen.queryByTestId("badge")).toBeNull();
    rerender(<FormatBadge format={undefined} testid="badge" />);
    expect(screen.queryByTestId("badge")).toBeNull();
    expect(formatName("random")).toBe("Random format");
  });

  it("R6371000 the pick is kept on the device, and text that is no pick reads all", () => {
    expect(readPlayFormat()).toBe("all");
    writePlayFormat("classic");
    expect(window.localStorage.getItem(PLAY_FORMAT_KEY)).toBe("classic");
    expect(readPlayFormat()).toBe("classic");
    window.localStorage.setItem(PLAY_FORMAT_KEY, "Standard");
    expect(readPlayFormat()).toBe("all");
  });
});
