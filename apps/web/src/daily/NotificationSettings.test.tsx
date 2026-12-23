// R4039001: the notification settings. No mailer (`emailAvailable` false): no email toggle, and where JackiOh
// tells the player instead; desktop notifications ask permission and stay off when it says no.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { loadFailedTestid } from "../failed/LoadFailed.tsx";
import { DESKTOP_NOTIFY_KEY } from "../inbox/config.ts";
import { expectLoadFailed } from "../test/failed.ts";
import type { DailySettings } from "../net/daily.ts";
import { refusal, signIn, stubServer, type Reply } from "../test/stubServer.ts";
import { NotificationSettings } from "./NotificationSettings.tsx";
import { dailyTestid } from "./testids.ts";

const SLOW = { timeout: 5_000 } as const;

const SETTINGS: DailySettings = { emailOn: true, hasEmail: true, vapidPublicKey: null, pushDevices: 0, emailAvailable: true };

function serve(settings: DailySettings): void {
  stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/daily/settings") return { status: 200, body: settings };
    return undefined;
  });
}

function stubNotifications(answer: NotificationPermission): { requestPermission: ReturnType<typeof vi.fn> } {
  const fake = {
    permission: "default" as NotificationPermission,
    requestPermission: vi.fn(() => {
      fake.permission = answer;
      return Promise.resolve(answer);
    }),
  };
  vi.stubGlobal("Notification", fake);
  return fake;
}

beforeEach(() => {
  window.localStorage.clear();
  signIn("tok-settings");
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  window.localStorage.clear();
});

describe("R4039001 the notification settings", () => {
  it("R4039001 a server with no mailer offers no email toggle and says where JackiOh tells the player", async () => {
    serve({ ...SETTINGS, emailAvailable: false });
    render(<NotificationSettings />);
    expect(await screen.findByTestId(dailyTestid.emailUnavailable, undefined, SLOW)).toHaveTextContent(
      "JackiOh tells you here: in the bell, with a toast, and on this computer if you turn that on.",
    );
    expect(screen.queryByTestId(dailyTestid.email)).toBeNull();
    expect(screen.queryByTestId(dailyTestid.noEmail)).toBeNull();
  });

  it("R4039001 a server with a mailer, or one that does not say, keeps the email toggle", async () => {
    for (const settings of [SETTINGS, { emailOn: true, hasEmail: true, vapidPublicKey: null, pushDevices: 0 }]) {
      serve(settings);
      render(<NotificationSettings />);
      expect(await screen.findByTestId(dailyTestid.email, undefined, SLOW)).toBeChecked();
      expect(screen.queryByTestId(dailyTestid.emailUnavailable)).toBeNull();
      cleanup();
    }
  });

  it("R4039001 the desktop toggle asks the browser's permission; a refusal leaves it off and says so", async () => {
    const browser = stubNotifications("denied");
    serve(SETTINGS);
    render(<NotificationSettings />);
    const toggle = await screen.findByTestId(dailyTestid.desktop, undefined, SLOW);
    expect(toggle).not.toBeChecked();
    expect(screen.getByText("Show notifications on this computer while JackiOh is open")).toBeInTheDocument();

    fireEvent.click(toggle);
    expect(await screen.findByTestId(dailyTestid.desktopRefused, undefined, SLOW)).toHaveTextContent("This browser said no to notifications.");
    expect(browser.requestPermission).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId(dailyTestid.desktop)).not.toBeChecked();
    expect(window.localStorage.getItem(DESKTOP_NOTIFY_KEY)).toBeNull();
  });

  it("R4039001 the desktop toggle turns on with the browser's permission and off again, kept in this browser", async () => {
    stubNotifications("granted");
    serve(SETTINGS);
    render(<NotificationSettings />);
    const toggle = await screen.findByTestId(dailyTestid.desktop, undefined, SLOW);
    fireEvent.click(toggle);
    await waitFor(() => {
      expect(screen.getByTestId(dailyTestid.desktop)).toBeChecked();
    }, SLOW);
    expect(window.localStorage.getItem(DESKTOP_NOTIFY_KEY)).toBe("on");
    expect(screen.queryByTestId(dailyTestid.desktopRefused)).toBeNull();

    fireEvent.click(screen.getByTestId(dailyTestid.desktop));
    expect(screen.getByTestId(dailyTestid.desktop)).not.toBeChecked();
    expect(window.localStorage.getItem(DESKTOP_NOTIFY_KEY)).toBeNull();
  });

  it("R4039001 a browser with no notifications offers no desktop toggle", async () => {
    serve(SETTINGS);
    render(<NotificationSettings />);
    await screen.findByTestId(dailyTestid.email, undefined, SLOW);
    expect(screen.queryByTestId(dailyTestid.desktop)).toBeNull();
  });
});

describe("#5925 a failed settings read offers Try again", () => {
  const FAILED = "The settings are out of reach.";

  it("#5925 a failed load shows the alert with Try again and no toggles", async () => {
    const server = stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/daily/settings") return refusal(500, "internal", FAILED);
      return undefined;
    });
    render(<NotificationSettings />);
    expect(await screen.findByTestId(dailyTestid.settingsRetry, undefined, SLOW)).toHaveTextContent("Try again");
    expect(screen.getByTestId(loadFailedTestid.root)).toHaveTextContent(FAILED);
    expect(screen.queryByTestId(dailyTestid.email)).toBeNull();
    expect(screen.queryByTestId(dailyTestid.desktop)).toBeNull();
    expect(screen.queryByTestId(dailyTestid.push)).toBeNull();
    expect(server.to("GET", "/api/daily/settings")).toHaveLength(1);
  });

  it("R7364000 notification settings that didn't load draw the failed state", async () => {
    stubServer((call) => (call.method === "GET" && call.path === "/api/daily/settings" ? refusal(500, "internal", FAILED) : undefined));
    render(<NotificationSettings />);
    const retry = await screen.findByTestId(dailyTestid.settingsRetry, undefined, SLOW);
    const root = expectLoadFailed(retry, "Your notification settings didn't load.");
    expect(root).toHaveAttribute("role", "status");
    expect(root).toHaveClass("failed-state--compact");
    expect(within(root).getByTestId(loadFailedTestid.detail)).toHaveTextContent(FAILED);
  });

  it("#5925 Try again reads once more, and a success drops the alert and shows the toggles", async () => {
    let first = true;
    const server = stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/daily/settings") {
        if (first) {
          first = false;
          return refusal(500, "internal", FAILED);
        }
        return { status: 200, body: SETTINGS };
      }
      return undefined;
    });
    render(<NotificationSettings />);
    fireEvent.click(await screen.findByTestId(dailyTestid.settingsRetry, undefined, SLOW));
    expect(await screen.findByTestId(dailyTestid.email, undefined, SLOW)).toBeInTheDocument();
    await waitFor(() => {
      expect(screen.queryByTestId(loadFailedTestid.root)).toBeNull();
    }, SLOW);
    expect(screen.queryByTestId(dailyTestid.settingsRetry)).toBeNull();
    expect(server.to("GET", "/api/daily/settings")).toHaveLength(2);
  });

  it("#5925 pressing Try again twice while the read is out sends one read", async () => {
    let gets = 0;
    let release: ((reply: Reply) => void) | null = null;
    const server = stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/daily/settings") {
        gets += 1;
        if (gets === 1) return refusal(500, "internal", FAILED);
        return new Promise<Reply>((resolve) => {
          release = resolve;
        });
      }
      return undefined;
    });
    render(<NotificationSettings />);
    const retry = await screen.findByTestId(dailyTestid.settingsRetry, undefined, SLOW);
    fireEvent.click(retry);
    fireEvent.click(retry);
    await waitFor(() => {
      expect(screen.getByTestId(dailyTestid.settingsRetry)).toBeDisabled();
    }, SLOW);
    expect(server.to("GET", "/api/daily/settings")).toHaveLength(2);
    expect(release).not.toBeNull();
    await act(async () => {
      release?.({ status: 200, body: SETTINGS });
    });
    expect(await screen.findByTestId(dailyTestid.email, undefined, SLOW)).toBeInTheDocument();
    expect(server.to("GET", "/api/daily/settings")).toHaveLength(2);
  });

  it("#5925 a toggle-action failure shows no retry and keeps the toggles", async () => {
    stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/daily/settings") return { status: 200, body: SETTINGS };
      if (call.method === "PUT" && call.path === "/api/daily/settings") return refusal(500, "internal", "The switch would not move.");
      return undefined;
    });
    render(<NotificationSettings />);
    fireEvent.click(await screen.findByTestId(dailyTestid.email, undefined, SLOW));
    expect(await screen.findByRole("alert", undefined, SLOW)).toHaveTextContent("The switch would not move.");
    expect(screen.queryByTestId(dailyTestid.settingsRetry)).toBeNull();
    expect(screen.getByTestId(dailyTestid.email)).toBeInTheDocument();
  });
});
