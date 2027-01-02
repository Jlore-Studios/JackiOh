// The Bot API's person-side screens and controls (SPEC §9.14, What a person sees; #7863): the bots page mints
// and shows a token once, lists, revokes after a confirmation and draws each token's standing in figures
// (R7863000); the Automated badge only where the server marked a seat or row; Report bot only after a match
// against an automated seat; `/arena` lists the leaderboard; and nothing of it while `BOT_API_LIVE` is false.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { BOT_ACCOUNT_MIN_AGE_DAYS, BOT_TOKEN_MAX_DAYS, BOT_TOKEN_NAME_MAX_CHARS, BOT_TOKENS_MAX } from "@jackioh/server-config";

import { formatNumber, resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { COPIED_MS } from "../net/useCopied.ts";
import { expectEmptyState } from "../test/empty.ts";
import { settle } from "../test/settle.ts";
import { stubServer, refusal, type Call } from "../test/stubServer.ts";
import type { BotTokenHealth } from "../wire/generated/BotTokenHealth.ts";
import type { ConductReading } from "../wire/generated/ConductReading.ts";
import type { BotToken, Minted } from "./api.ts";
import ArenaPage from "./ArenaPage.tsx";
import { AutomatedBadge, AutomatedSeatsLine } from "./AutomatedBadge.tsx";
import { parseAutomated } from "./automated.ts";
import BotsPage, { BOT_SCOPES } from "./BotsPage.tsx";
import { ReportBot, useReportBot } from "./ReportBot.tsx";
import { arenaTestid, automatedTestid, botsTestid, reportBotTestid } from "./testids.ts";

const SESSION = "session-token";
const MINTED_TOKEN = `jkb_${"ab".repeat(32)}`;

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  Reflect.deleteProperty(navigator, "clipboard");
  resetLocaleForTests();
});

/** Mints a token and leaves its panel up, then fakes the timers: the mint's own requests are done. */
async function mintToken(): Promise<HTMLElement> {
  botsServer([]);
  render(<BotsPage token={SESSION} live />);
  await screen.findByTestId(botsTestid.empty);
  fireEvent.change(screen.getByTestId(botsTestid.mintName), { target: { value: "Alpha" } });
  fireEvent.click(screen.getByTestId(botsTestid.mintSubmit));
  const panel = await screen.findByTestId(botsTestid.minted);
  await screen.findByTestId(botsTestid.health);
  vi.useFakeTimers();
  return panel;
}

function stubClipboard(writeText: (text: string) => Promise<void>): void {
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
}

function bot(id: string, name: string, extra: Partial<BotToken> = {}): BotToken {
  return {
    id,
    name,
    scopes: ["account:read", "play:arena"],
    standing: "good",
    createdAt: Date.UTC(2026, 10, 1),
    expiresAt: Date.UTC(2027, 1, 1),
    revokedAt: null,
    lastUsedAt: null,
    ...extra,
  };
}

function reading(signal: ConductReading["signal"], extra: Partial<ConductReading> = {}): ConductReading {
  return { signal, value: 0, of: 40, watch: 75, limit: 100, judged: true, level: "clear", ...extra };
}

function health(tokenId: string, extra: Partial<BotTokenHealth["standing"]> = {}): BotTokenHealth {
  return {
    standing: {
      tokenId,
      standing: "throttled",
      strikes: 0,
      suspendedUntil: null,
      reasons: [reading("refused", { value: 125, level: "breach" })],
      signals: [reading("refused", { value: 125, level: "breach" }), reading("gameMalformed", { of: null, watch: null, value: 3, limit: 20 })],
      ...extra,
    },
    qualifier: { games: 4, wins: 2, breached: 0, winsNeeded: 3, window: 10, qualified: false },
    arena: { tokenId, rating: 1042, deviation: 120, games: 7, wins: 4, losses: 3, draws: 0 },
  };
}

/** A bots server: `GET` lists `tokens`, `POST` mints, `DELETE` revokes, `/standing` answers `health`. */
function botsServer(tokens: BotToken[]): { calls: Call[] } {
  const live = [...tokens];
  return stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/account/bots") return { status: 200, body: { bots: live } };
    if (call.method === "POST" && call.path === "/api/account/bots") {
      const body = call.body as { name: string };
      const made = bot(`minted-${String(live.length)}`, body.name, { standing: "probation" });
      live.unshift(made);
      const minted: Minted = { token: MINTED_TOKEN, bot: made };
      return { status: 200, body: minted };
    }
    const standing = /^\/api\/account\/bots\/([^/]+)\/standing$/u.exec(call.path);
    if (call.method === "GET" && standing !== null) return { status: 200, body: health(standing[1] ?? "") };
    const revoke = /^\/api\/account\/bots\/([^/]+)$/u.exec(call.path);
    if (call.method === "DELETE" && revoke !== null) {
      const at = live.findIndex((row) => row.id === revoke[1]);
      if (at >= 0) live[at] = { ...live[at], revokedAt: Date.UTC(2026, 11, 1) } as BotToken;
      return { status: 200, body: { revoked: revoke[1] } };
    }
    return undefined;
  });
}

describe("#7863 /account/bots", () => {
  it("lists the account's tokens and draws each one's standing, reasons and signals in figures (R7863000)", async () => {
    const server = botsServer([bot("t1", "Alpha"), bot("t2", "Beta", { revokedAt: Date.UTC(2026, 10, 20) })]);
    render(<BotsPage token={SESSION} live />);

    const rows = await screen.findAllByTestId(botsTestid.row);
    expect(rows.map((row) => row.getAttribute("data-bot"))).toEqual(["t1", "t2"]);
    const shown = await within(rows[0] as HTMLElement).findByTestId(botsTestid.health);
    expect(shown.getAttribute("data-standing")).toBe("throttled");
    const reasons = within(shown).getByTestId(botsTestid.reasons);
    expect(reasons.textContent).toContain("Refused actions");
    expect(reasons.textContent).toContain(`${formatNumber(125)} ‰ of ${formatNumber(40)}, limit ${formatNumber(100)} ‰`);
    const signals = within(shown).getAllByTestId(botsTestid.signal);
    expect(signals.map((signal) => signal.getAttribute("data-signal"))).toEqual(["refused", "gameMalformed"]);
    expect(signals[1]?.textContent).toContain(`${formatNumber(3)} of at most ${formatNumber(20)}`);
    expect(within(shown).getByTestId(botsTestid.qualifier).textContent).toContain(`won ${formatNumber(2)} of the ${formatNumber(3)} needed`);
    expect(within(shown).getByTestId(botsTestid.arena).textContent).toContain(formatNumber(1042));
    expect(within(rows[1] as HTMLElement).queryByTestId(botsTestid.revoke)).toBeNull();
    expect(server.calls.filter((call) => call.path.endsWith("/standing")).map((call) => call.path)).toEqual([
      "/api/account/bots/t1/standing",
    ]);
  });

  it("mints a token with its name, scopes and life, shows it once, and keeps no copy after Done", async () => {
    const server = botsServer([]);
    render(<BotsPage token={SESSION} live />);
    await screen.findByTestId(botsTestid.empty);

    const name = screen.getByTestId(botsTestid.mintName);
    expect(name.getAttribute("maxlength")).toBe(String(BOT_TOKEN_NAME_MAX_CHARS));
    expect(screen.getByTestId(botsTestid.mintDays).getAttribute("max")).toBe(String(BOT_TOKEN_MAX_DAYS));
    expect(screen.getByTestId(botsTestid.mintForm).textContent).toContain(formatNumber(BOT_TOKENS_MAX));
    expect(screen.getAllByTestId(botsTestid.mintScope).map((box) => box.getAttribute("data-scope"))).toEqual([...BOT_SCOPES]);

    fireEvent.change(name, { target: { value: "Arena runner" } });
    const arena = screen.getAllByTestId(botsTestid.mintScope).find((box) => box.getAttribute("data-scope") === "play:arena");
    fireEvent.click(arena as HTMLElement);
    fireEvent.change(screen.getByTestId(botsTestid.mintDays), { target: { value: "30" } });
    fireEvent.click(screen.getByTestId(botsTestid.mintSubmit));

    const token = await screen.findByTestId(botsTestid.mintedToken);
    expect(token.textContent).toBe(MINTED_TOKEN);
    expect(screen.getByTestId(botsTestid.minted).textContent).toContain("won't be shown again");
    const mint = server.calls.find((call) => call.method === "POST");
    expect(mint?.body).toEqual({ name: "Arena runner", scopes: ["account:read", "play:arena"], expiresInDays: 30 });
    expect(mint?.headers["authorization"]).toBe(`Bearer ${SESSION}`);
    await screen.findAllByTestId(botsTestid.row);

    fireEvent.click(screen.getByTestId(botsTestid.mintedDone));
    expect(screen.queryByTestId(botsTestid.minted)).toBeNull();
    expect(document.body.textContent).not.toContain(MINTED_TOKEN);
    expect(screen.getByTestId(botsTestid.mintForm)).toBeTruthy();
  });

  it("#8814 the token's Copy reads Copied, then Copy again, and Copied on a second press", async () => {
    const panel = await mintToken();
    const writeText = vi.fn(async (_text: string): Promise<void> => {});
    stubClipboard(writeText);
    const copy = within(panel).getByTestId(botsTestid.mintedCopy);
    // The button's change must not make a screen reader read the token again.
    expect(panel.getAttribute("aria-atomic")).toBe("false");
    expect(copy.textContent).toBe("Copy");

    for (let press = 1; press <= 2; press += 1) {
      fireEvent.click(copy);
      await settle({ advance: 0 });
      expect(copy.textContent).toBe("Copied");
      await settle({ advance: COPIED_MS });
      expect(copy.textContent).toBe("Copy");
    }
    expect(writeText.mock.calls).toEqual([[MINTED_TOKEN], [MINTED_TOKEN]]);
    expect(screen.queryByTestId(botsTestid.mintedCopyFailed)).toBeNull();
  });

  it("#8814 a refused or missing clipboard says so and leaves the token on screen", async () => {
    const panel = await mintToken();
    const copy = within(panel).getByTestId(botsTestid.mintedCopy);
    for (const clipboard of ["missing", "refused"] as const) {
      if (clipboard === "refused") stubClipboard(() => Promise.reject(new Error("denied")));
      else Reflect.deleteProperty(navigator, "clipboard");
      fireEvent.click(copy);
      await settle({ advance: 0 });
      expect(screen.getByTestId(botsTestid.mintedCopyFailed).textContent, clipboard).toBe(
        "The copy failed. Select the token and copy it yourself.",
      );
      expect(copy.textContent, clipboard).toBe("Copy");
      expect(screen.getByTestId(botsTestid.mintedToken).textContent, clipboard).toBe(MINTED_TOKEN);
      // The next round's line is a new one: a copy that works takes this one away.
      stubClipboard(async () => {});
      fireEvent.click(copy);
      await settle({ advance: 0 });
      expect(screen.queryByTestId(botsTestid.mintedCopyFailed), clipboard).toBeNull();
    }
  });

  it("shows the server's refusal of a mint in its words and drops it once the mint changes", async () => {
    stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/account/bots") return { status: 200, body: { bots: [] } };
      if (call.method === "POST") return refusal(403, "forbidden", "This account is too new to mint a bot token.");
      return undefined;
    });
    render(<BotsPage token={SESSION} live />);
    await screen.findByTestId(botsTestid.empty);
    fireEvent.change(screen.getByTestId(botsTestid.mintName), { target: { value: "Early" } });
    fireEvent.click(screen.getByTestId(botsTestid.mintSubmit));
    expect((await screen.findByTestId(botsTestid.mintError)).textContent).toContain("too new");
    expect(screen.queryByTestId(botsTestid.minted)).toBeNull();
    // #6959: the refusal was about what it sent; changing that drops it.
    fireEvent.change(screen.getByTestId(botsTestid.mintName), { target: { value: "Later" } });
    expect(screen.queryByTestId(botsTestid.mintError)).toBeNull();
  });

  it("revokes only after the confirmation, and Keep it sends nothing", async () => {
    const server = botsServer([bot("t1", "Alpha")]);
    render(<BotsPage token={SESSION} live />);
    await screen.findByTestId(botsTestid.health);

    fireEvent.click(screen.getByTestId(botsTestid.revoke));
    fireEvent.click(screen.getByTestId(botsTestid.revokeCancel));
    expect(server.calls.some((call) => call.method === "DELETE")).toBe(false);

    fireEvent.click(screen.getByTestId(botsTestid.revoke));
    expect(server.calls.some((call) => call.method === "DELETE")).toBe(false);
    fireEvent.click(screen.getByTestId(botsTestid.revokeConfirm));
    await waitFor(() => {
      expect(screen.getByTestId(botsTestid.row).getAttribute("data-revoked")).toBe("true");
    });
    expect(server.calls.filter((call) => call.method === "DELETE").map((call) => call.path)).toEqual(["/api/account/bots/t1"]);
  });

  it("#8767 a token made after the list failed to load brings the list, and the failed line goes", async () => {
    let lists = 0;
    stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/account/bots") {
        lists += 1;
        if (lists === 1) return refusal(503, "unavailable", "The server is waking.");
        return { status: 200, body: { bots: [bot("t1", "Alpha")] } };
      }
      if (call.method === "POST") {
        const minted: Minted = { token: MINTED_TOKEN, bot: bot("t1", "Alpha") };
        return { status: 200, body: minted };
      }
      return { status: 200, body: health("t1") };
    });
    render(<BotsPage token={SESSION} live />);
    await screen.findByTestId(botsTestid.error);
    expect(screen.getByTestId(botsTestid.retry)).toBeTruthy();

    fireEvent.change(screen.getByTestId(botsTestid.mintName), { target: { value: "Alpha" } });
    fireEvent.click(screen.getByTestId(botsTestid.mintSubmit));

    expect((await screen.findByTestId(botsTestid.row)).getAttribute("data-bot")).toBe("t1");
    expect(screen.queryByTestId(botsTestid.error)).toBeNull();
    expect(screen.queryByTestId(botsTestid.retry)).toBeNull();
  });

  it("draws nothing and asks nothing while the Bot API is off", () => {
    const server = botsServer([bot("t1", "Alpha")]);
    const { container } = render(<BotsPage token={SESSION} live={false} />);
    expect(container.innerHTML).toBe("");
    expect(server.calls).toEqual([]);
  });
});

describe("#7863 the Automated badge", () => {
  it("appears only on a seat or row the server marked automated, naming who runs it", () => {
    const { rerender } = render(<AutomatedBadge automated owner="Ada" live />);
    const badge = screen.getByTestId(automatedTestid.badge);
    expect(badge.textContent).toContain("Automated");
    expect(badge.getAttribute("title")).toBe("This player is a bot run by Ada through the Bot API");
    rerender(<AutomatedBadge automated={false} owner="Ada" live />);
    expect(screen.queryByTestId(automatedTestid.badge)).toBeNull();
    rerender(<AutomatedBadge automated={undefined} owner="Ada" live />);
    expect(screen.queryByTestId(automatedTestid.badge)).toBeNull();
    rerender(<AutomatedBadge automated owner="Ada" live={false} />);
    expect(screen.queryByTestId(automatedTestid.badge)).toBeNull();
  });

  it("R7859002 marks each seat the frame marks, by side, and no seat when the mark is absent or malformed", () => {
    const own = { label: "You", username: "Me" };
    const other = { label: "Opponent", username: "Rival" };
    const { container, rerender } = render(
      <AutomatedSeatsLine automated={parseAutomated({ p1: false, p2: true })} viewer="p1" own={own} other={other} live />,
    );
    const lines = [...container.querySelectorAll(".match-automated")];
    expect(lines.map((line) => line.getAttribute("data-seat"))).toEqual(["p2"]);
    expect(lines[0]?.textContent).toContain("Opponent");
    expect(screen.getByTestId(automatedTestid.badge).getAttribute("title")).toContain("Rival");

    rerender(<AutomatedSeatsLine automated={parseAutomated({ p1: true, p2: true })} viewer="p2" own={own} other={other} live />);
    expect([...container.querySelectorAll(".match-automated")].map((line) => line.getAttribute("data-seat"))).toEqual(["p2", "p1"]);

    for (const raw of [undefined, null, { p1: true }, { p1: "yes", p2: false }, [true, false]]) {
      rerender(<AutomatedSeatsLine automated={parseAutomated(raw)} viewer="p1" own={own} other={other} live />);
      expect(container.querySelectorAll(".match-automated").length, JSON.stringify(raw)).toBe(0);
    }
    rerender(<AutomatedSeatsLine automated={{ p1: true, p2: true }} viewer="p1" own={own} other={other} live={false} />);
    expect(container.querySelectorAll(".match-automated").length).toBe(0);
  });
});

describe("#7863 Report bot", () => {
  /** `ReportBot` over its hook, as the match route holds them. */
  function Reporting({
    matchId = "m1",
    over = true,
    opponentAutomated = true,
    live = true,
    send,
  }: {
    matchId?: string;
    over?: boolean;
    opponentAutomated?: boolean;
    live?: boolean;
    send?: (token: string, matchId: string) => Promise<void>;
  }): ReactElement {
    const report = useReportBot(SESSION, matchId, send);
    return <ReportBot over={over} opponentAutomated={opponentAutomated} live={live} report={report} />;
  }

  it("R7862007 shows only after a match against an automated seat, sends once and thanks", async () => {
    const send = vi.fn(() => Promise.resolve());
    const { rerender } = render(<Reporting over={false} send={send} />);
    expect(screen.queryByTestId(reportBotTestid.button)).toBeNull();
    rerender(<Reporting opponentAutomated={false} send={send} />);
    expect(screen.queryByTestId(reportBotTestid.button)).toBeNull();
    rerender(<Reporting live={false} send={send} />);
    expect(screen.queryByTestId(reportBotTestid.button)).toBeNull();

    rerender(<Reporting send={send} />);
    fireEvent.click(screen.getByTestId(reportBotTestid.button));
    await screen.findByTestId(reportBotTestid.done);
    expect(send).toHaveBeenCalledTimes(1);
    expect(send).toHaveBeenCalledWith(SESSION, "m1");
    expect(screen.queryByTestId(reportBotTestid.button)).toBeNull();
  });

  it("shows the server's refusal in its words and lets the person try again", async () => {
    let refuse = true;
    const server = stubServer(() =>
      refuse ? refusal(429, "rate_limited", "You've reported enough bots for now.") : { status: 200, body: {} },
    );
    render(<Reporting matchId="m 1" />);
    fireEvent.click(screen.getByTestId(reportBotTestid.button));
    expect((await screen.findByTestId(reportBotTestid.error)).textContent).toContain("reported enough");
    expect(server.calls.map((call) => [call.method, call.path])).toEqual([["POST", "/api/matches/m%201/report-bot"]]);
    expect((screen.getByTestId(reportBotTestid.button) as HTMLButtonElement).disabled).toBe(false);

    refuse = false;
    fireEvent.click(screen.getByTestId(reportBotTestid.button));
    await screen.findByTestId(reportBotTestid.done);
    expect(screen.queryByTestId(reportBotTestid.error)).toBeNull();
  });

  it("#8768 a 409 shows the thanks and no error", async () => {
    stubServer(() => refusal(409, "conflict", "you have already reported this match's bot"));
    render(<Reporting />);
    fireEvent.click(screen.getByTestId(reportBotTestid.button));
    await screen.findByTestId(reportBotTestid.done);
    expect(screen.queryByTestId(reportBotTestid.error)).toBeNull();
    expect(screen.queryByTestId(reportBotTestid.button)).toBeNull();
  });

  it("#8768 a new match starts with the button again", async () => {
    const send = vi.fn(() => Promise.resolve());
    const { rerender } = render(<Reporting send={send} />);
    fireEvent.click(screen.getByTestId(reportBotTestid.button));
    await screen.findByTestId(reportBotTestid.done);

    rerender(<Reporting matchId="m2" send={send} />);
    expect(screen.queryByTestId(reportBotTestid.done)).toBeNull();
    expect((screen.getByTestId(reportBotTestid.button) as HTMLButtonElement).disabled).toBe(false);
  });

  it("#8768 an answer that lands after another match was reported leaves that match's report alone", async () => {
    const releases: Array<() => void> = [];
    const send = vi.fn(
      () =>
        new Promise<void>((resolve) => {
          releases.push(resolve);
        }),
    );
    const { rerender } = render(<Reporting send={send} />);
    fireEvent.click(screen.getByTestId(reportBotTestid.button));

    rerender(<Reporting matchId="m2" send={send} />);
    fireEvent.click(screen.getByTestId(reportBotTestid.button));
    releases[0]?.();
    await settle();
    expect(screen.queryByTestId(reportBotTestid.done)).toBeNull();
    expect((screen.getByTestId(reportBotTestid.button) as HTMLButtonElement).disabled).toBe(true);
  });
});

describe("#8769 the bot refusals are looked up where they are shown", () => {
  /** The server's exact words and their Chinese, each with what brings it from the mint form: `account.rs`. */
  const MINT_REFUSALS: ReadonlyArray<{
    status: number;
    code: string;
    english: string;
    chinese: string;
    name?: string;
    untick?: boolean;
  }> = [
    {
      status: 403,
      code: "email_unverified",
      english: "verify your email before making a bot token",
      chinese: "请先验证你的邮箱，再创建机器人令牌",
    },
    {
      status: 403,
      code: "forbidden",
      english: `an account must be ${String(BOT_ACCOUNT_MIN_AGE_DAYS)} days old to make a bot token`,
      chinese: `账号注册满 ${String(BOT_ACCOUNT_MIN_AGE_DAYS)} 天后才能创建机器人令牌`,
    },
    {
      status: 409,
      code: "conflict",
      english: `an account holds at most ${String(BOT_TOKENS_MAX)} bot tokens; revoke one first`,
      chinese: `每个账号最多持有 ${String(BOT_TOKENS_MAX)} 个机器人令牌；请先撤销一个`,
    },
    {
      status: 400,
      code: "bad_request",
      english: `"name" must be 1 to ${String(BOT_TOKEN_NAME_MAX_CHARS)} characters`,
      chinese: `名称长度必须为 1 到 ${String(BOT_TOKEN_NAME_MAX_CHARS)} 个字符`,
      name: "   ",
    },
    {
      status: 400,
      code: "bad_request",
      english: `"scopes" must list at least one known scope`,
      chinese: "请至少选择一项已知的权限",
      untick: true,
    },
  ];

  /** `report_refusal` in `crates/shared/src/bot_people.rs`, and the rate limit in `bot_api/people.rs`. */
  const REPORT_REFUSALS: ReadonlyArray<{ status: number; code: string; english: string; chinese: string }> = [
    {
      status: 403,
      code: "forbidden",
      english: "only the person who played this match may report its bot",
      chinese: "只有打过这场对局的玩家本人才能举报其中的机器人",
    },
    { status: 400, code: "bad_request", english: "a bot may be reported once its match has ended", chinese: "对局结束后才能举报机器人" },
    { status: 400, code: "bad_request", english: "the other seat of this match was not a bot", chinese: "这场对局的另一方不是机器人" },
    // The server answers this one 409, which shows the thanks (#8768); any other status shows its words.
    { status: 400, code: "bad_request", english: "you have already reported this match's bot", chinese: "你已经举报过这场对局的机器人了" },
    { status: 429, code: "rate_limited", english: "too many bot reports; try again later", chinese: "举报机器人过于频繁；请稍后再试" },
  ];

  function Reporting(): ReactElement {
    const report = useReportBot(SESSION, "m1");
    return <ReportBot over opponentAutomated live report={report} />;
  }

  /** Submits the mint form against a server refusing with `english`, and answers the line it draws. */
  async function refusedMint({ status, code, english, name = "Early", untick = false }: (typeof MINT_REFUSALS)[number]): Promise<string | null> {
    stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/account/bots") return { status: 200, body: { bots: [] } };
      if (call.method === "POST") return refusal(status, code, english);
      return undefined;
    });
    render(<BotsPage token={SESSION} live />);
    fireEvent.change(screen.getByTestId(botsTestid.mintName), { target: { value: name } });
    if (untick) {
      for (const box of screen.getAllByTestId(botsTestid.mintScope)) {
        if ((box as HTMLInputElement).checked) fireEvent.click(box);
      }
    }
    fireEvent.click(screen.getByTestId(botsTestid.mintSubmit));
    return (await screen.findByTestId(botsTestid.mintError)).textContent;
  }

  /** Revokes the one token against a server refusing with `english`, and answers the line its row draws. */
  async function refusedRevoke(english: string): Promise<string | null> {
    stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/account/bots") return { status: 200, body: { bots: [bot("t1", "Alpha")] } };
      if (call.method === "DELETE") return refusal(404, "not_found", english);
      return { status: 200, body: health("t1") };
    });
    render(<BotsPage token={SESSION} live />);
    fireEvent.click(await screen.findByTestId(botsTestid.revoke));
    fireEvent.click(screen.getByTestId(botsTestid.revokeConfirm));
    return (await within(screen.getByTestId(botsTestid.row)).findByRole("alert")).textContent;
  }

  async function refusedReport({ status, code, english }: { status: number; code: string; english: string }): Promise<string | null> {
    stubServer(() => refusal(status, code, english));
    render(<Reporting />);
    fireEvent.click(screen.getByTestId(reportBotTestid.button));
    return (await screen.findByTestId(reportBotTestid.error)).textContent;
  }

  it("#8769 a refused new token reads in Chinese, its numbers included", async () => {
    await setLocale("zh-CN");
    for (const refused of MINT_REFUSALS) {
      expect(await refusedMint(refused), refused.english).toBe(refused.chinese);
      cleanup();
    }
  });

  it("#8769 a refused revoke reads in Chinese", async () => {
    await setLocale("zh-CN");
    expect(await refusedRevoke("no such bot token")).toBe("没有这个机器人令牌");
  });

  it("#8769 a refused report reads in Chinese", async () => {
    await setLocale("zh-CN");
    for (const refused of REPORT_REFUSALS) {
      expect(await refusedReport(refused), refused.english).toBe(refused.chinese);
      cleanup();
    }
  });

  it("#8769 the bot refusals read unchanged in English, and one with no entry stays English for a Chinese reader", async () => {
    for (const refused of MINT_REFUSALS) {
      expect(await refusedMint(refused), refused.english).toBe(refused.english);
      cleanup();
    }
    expect(await refusedRevoke("no such bot token")).toBe("no such bot token");
    cleanup();
    for (const refused of REPORT_REFUSALS) {
      expect(await refusedReport(refused), refused.english).toBe(refused.english);
      cleanup();
    }

    await setLocale("zh-CN");
    const unknown = "the server made up this refusal for a test";
    expect(await refusedMint({ status: 400, code: "bad_request", english: unknown, chinese: unknown })).toBe(unknown);
    cleanup();
    expect(await refusedRevoke(unknown)).toBe(unknown);
    cleanup();
    expect(await refusedReport({ status: 400, code: "bad_request", english: unknown })).toBe(unknown);
  });
});

describe("#7863 /arena", () => {
  it("R7861009 renders the public leaderboard, each row badged with its owner, and links /developers", async () => {
    const server = stubServer((call) =>
      call.path === "/api/arena/leaderboard"
        ? {
            status: 200,
            body: {
              entries: [
                { botName: "Crusher", ownerUsername: "Ada", rating: 1310 },
                { botName: "Nibbler", ownerUsername: "Grace", rating: 1180 },
              ],
            },
          }
        : undefined,
    );
    render(<ArenaPage live />);
    const rows = await screen.findAllByTestId(arenaTestid.row);
    expect(rows).toHaveLength(2);
    expect(rows[0]?.textContent).toContain("Crusher");
    expect(rows[0]?.textContent).toContain(formatNumber(1310));
    expect(within(rows[1] as HTMLElement).getByTestId(automatedTestid.badge).getAttribute("title")).toContain("Grace");
    expect(screen.getByTestId(arenaTestid.developers).getAttribute("href")).toBe("/developers");
    expect(server.calls[0]?.headers["authorization"]).toBeUndefined();
  });

  it("#8997 an Arena row shows its place once, the bot's full name on its title, its owner on the note and its rating", async () => {
    const longName = "Crusher the Unbeatable Mark XII #7 spare";
    expect(longName).toHaveLength(BOT_TOKEN_NAME_MAX_CHARS);
    stubServer(() => ({ status: 200, body: { entries: [{ botName: longName, ownerUsername: "Ada#3", rating: 1612 }] } }));
    render(<ArenaPage live />);

    const [row] = await screen.findAllByTestId(arenaTestid.row);
    const cell = (name: string): HTMLElement => row?.querySelector(`.ladder-row__${name}`) as HTMLElement;
    expect(screen.getByTestId(arenaTestid.list)).toHaveClass("ladder", "ladder--arena");
    expect(cell("place").textContent).toBe("1");
    // The name is whole: its own `#7` is no username tag.
    expect(cell("name").textContent).toBe(longName);
    expect(within(cell("name")).getByTitle(longName)).toBeInTheDocument();
    expect(cell("name").querySelector(".username__tag")).toBeNull();
    expect(cell("badge").textContent).toBe("Automated");
    expect(cell("note").querySelector("bdi.username")?.getAttribute("title")).toBe("Ada#3");
    expect(cell("figure").textContent).toBe(`rating ${formatNumber(1612)}`);
    expect(row?.textContent).not.toContain("1.");
  });

  it("R2108000 an arena no bot has played in draws the shared empty state, with no next step", async () => {
    stubServer(() => ({ status: 200, body: { entries: [] } }));
    render(<ArenaPage live />);
    const words = await screen.findByTestId(arenaTestid.empty);
    expect(words.textContent).toBe("No bot has played in the arena yet.");
    expect(expectEmptyState(words).querySelector("a, button")).toBeNull();
  });

  it("says so when no bot has played, and draws nothing while the Bot API is off", async () => {
    const server = stubServer(() => ({ status: 200, body: { entries: [] } }));
    const { unmount } = render(<ArenaPage live />);
    await screen.findByTestId(arenaTestid.empty);
    unmount();
    const asked = server.calls.length;
    const { container } = render(<ArenaPage live={false} />);
    await act(async () => {
      await Promise.resolve();
    });
    expect(container.innerHTML).toBe("");
    expect(server.calls.length).toBe(asked);
  });
});
