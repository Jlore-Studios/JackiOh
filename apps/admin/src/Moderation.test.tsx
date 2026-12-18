// #7860: the Moderation section, in the server's order; an empty list says so; a failed read offers Check again.

import { render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { adminApi } from "./api.ts";
import { Moderation, readingText } from "./Moderation.tsx";
import { when } from "./section.ts";
import { MODERATION } from "./test/canned.ts";
import { fakeFetch, type Route } from "./test/fakes.ts";
import { testids } from "./testids.ts";
import type { ConductReading, ModerationAccount } from "./types.ts";

const AT = 1_760_000_000_000;

function account(profileId: string, username: string, tokenName: string, reasons: ConductReading[]): ModerationAccount {
  return { profileId, username, tokenId: `tok-${profileId}`, tokenName, strikes: 2, disabledAt: AT, reasons };
}

function open(route: Route) {
  const fake = fakeFetch({ "GET /api/admin/moderation": route });
  render(<Moderation api={adminApi(() => Promise.resolve("dev-token"))} revision={0} working={false} run={vi.fn()} />);
  return fake;
}

describe("Moderation", () => {
  it("lists each account with its token, strikes, when it was disabled and its reasons in figures", async () => {
    const newer = account("p-a", "Ann#2", "Night Owl", [
      { signal: "refused", value: 60, of: null, watch: null, limit: 50, judged: true, level: "breach" },
    ]);
    const older = account("p-b", "Bo#7", "Hammer", [
      { signal: "clockTurns", value: 9, of: 20, watch: 250, limit: 400, judged: true, level: "breach" },
      { signal: "idleTurns", value: 6, of: 20, watch: 250, limit: 400, judged: true, level: "watch" },
    ]);
    const fake = open({ body: { accounts: [newer, older] } });

    const rows = await screen.findAllByTestId(testids.moderationRow);
    expect(fake.sent("GET", "/api/admin/moderation")).toHaveLength(1);
    expect(rows.map((row) => row.getAttribute("data-profile-id"))).toEqual(["p-a", "p-b"]);
    expect(rows.map((row) => row.getAttribute("data-token-id"))).toEqual(["tok-p-a", "tok-p-b"]);
    const [first, second] = rows;
    if (first === undefined || second === undefined) throw new Error("two rows");
    expect(first).toHaveTextContent("Ann#2");
    expect(first).toHaveTextContent("Night Owl");
    expect(first).toHaveTextContent(when(AT));
    expect(within(first).getByTestId(testids.moderationReason)).toHaveTextContent("refused 60 / max 50");

    const reasons = within(second).getAllByTestId(testids.moderationReason);
    expect(reasons.map((each) => each.getAttribute("data-signal"))).toEqual(["clockTurns", "idleTurns"]);
    expect(reasons.map((each) => each.getAttribute("data-level"))).toEqual(["breach", "watch"]);
    expect(reasons[0]).toHaveTextContent("clockTurns 45% (9 of 20) ≥ 40%");
    expect(reasons[1]).toHaveTextContent("idleTurns 30% (6 of 20) ≥ 25% (watch)");
    expect(screen.queryByTestId(testids.moderationEmpty)).toBeNull();
  });

  it("says so when no account is waiting", async () => {
    open({ body: { accounts: [] } });
    expect(await screen.findByTestId(testids.moderationEmpty)).toHaveTextContent("No account is waiting for review.");
    expect(screen.queryByTestId(testids.moderationRow)).toBeNull();
  });

  it("a refused read shows the server's message with Check again", async () => {
    open({ status: 503, body: { error: { code: "unavailable", message: "Down for a moment." } } });
    expect(await screen.findByTestId(testids.loadError)).toHaveTextContent("Down for a moment.");
    expect(screen.getByTestId(testids.loadAgain)).toBeInTheDocument();
    expect(screen.queryByTestId(testids.moderationEmpty)).toBeNull();
  });

  it("reads a share below its levels, one not judged yet, and a share of nothing", () => {
    const share = { signal: "abandons", value: 1, of: 30, watch: 100, limit: 200, judged: true, level: "clear" } as const;
    expect(readingText(share)).toBe("abandons 3.3% (1 of 30) < 10%");
    expect(readingText({ ...share, judged: false })).toBe("abandons 3.3% (1 of 30) < 10%, not judged yet");
    expect(readingText({ ...share, value: 0, of: 0 })).toBe("abandons 0% (0 of 0) < 10%");
    expect(readingText({ signal: "hourQueueChurn", value: 1200, of: null, watch: null, limit: 1000, judged: true, level: "breach" })).toBe(
      "hourQueueChurn 1,200 / max 1,000",
    );
  });

  it("the canned answer's reasons read in figures", () => {
    expect(MODERATION.accounts[0]?.reasons.map(readingText)).toEqual(["gameRefused 60 / max 50", "clockTurns 45% (9 of 20) ≥ 40%"]);
  });
});
