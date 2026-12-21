// R1758000: the settings dialog says when its save to the account failed, with Try again (#1758).

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { PlayerSettingsAccountCopy, PlayerSettingsGroup } from "../net/api.ts";
import type { Account } from "../net/gate.ts";
import {
  SETTINGS_SYNC_DEBOUNCE_MS,
  __resetSettingsSyncForTests,
  readSettingsSyncState,
  useSettingsAccountSync,
  type SettingsAccountApi,
} from "./accountSync.ts";
import SettingsPanel from "./SettingsPanel.tsx";
import { SETTINGS_STORAGE_KEY, __resetSettingsForTests, isSettingsUnsaved, readSettings } from "./store.ts";

type FlakyApi = SettingsAccountApi & {
  load: ReturnType<typeof vi.fn>;
  save: ReturnType<typeof vi.fn>;
  fail: boolean;
  gate: Promise<void> | null;
};

function flakyApi(): FlakyApi {
  const api: FlakyApi = {
    fail: false,
    gate: null,
    load: vi.fn(async () => {
      if (api.gate !== null) await api.gate;
      if (api.fail) throw new Error("offline");
      return { groups: {} } satisfies PlayerSettingsAccountCopy;
    }),
    save: vi.fn(async (_token: string, groups: Record<string, PlayerSettingsGroup>) => {
      if (api.gate !== null) await api.gate;
      if (api.fail) throw new Error("offline");
      return { groups: structuredClone(groups) } satisfies PlayerSettingsAccountCopy;
    }),
  };
  return api;
}

function ready(profileId: string): Account {
  return { kind: "ready", token: "tok", me: { profile: { id: profileId, status: "active" } } } as unknown as Account;
}

function Screen({ account, api }: { account: Account; api: SettingsAccountApi }): ReactElement {
  useSettingsAccountSync(account, api);
  return <SettingsPanel onClose={() => undefined} slots={[]} />;
}

async function flush(ms = 0): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

function notice(): HTMLElement | null {
  return screen.queryByTestId("settings-sync-error");
}

beforeEach(() => {
  vi.useFakeTimers();
  localStorage.clear();
  __resetSettingsForTests();
  __resetSettingsSyncForTests();
});

afterEach(() => {
  cleanup();
  __resetSettingsSyncForTests();
  vi.useRealTimers();
  localStorage.clear();
  __resetSettingsForTests();
});

describe("R1758000 the settings dialog's notice of a failed account save", () => {
  it("R1758000 a load that fails shows the notice with Try again, outside the tabs, and Try again loads again and clears it", async () => {
    const api = flakyApi();
    api.fail = true;
    render(<Screen account={ready("p1")} api={api} />);
    await flush();
    expect(readSettingsSyncState().phase).toBe("error");
    expect(notice()).toHaveTextContent("Settings didn't save to your account.");
    expect(notice()?.closest('[role="tabpanel"]')).toBeNull();
    expect(screen.getByTestId("settings-sync-retry")).toHaveTextContent("Try again");

    api.fail = false;
    fireEvent.click(screen.getByTestId("settings-sync-retry"));
    expect(readSettingsSyncState().phase).toBe("syncing");
    expect(notice()).toBeNull();
    await flush();
    expect(api.load).toHaveBeenCalledTimes(2);
    expect(readSettingsSyncState().phase).toBe("saved");
    expect(notice()).toBeNull();
  });

  it("R1758000 a save that fails keeps the setting, shows the notice, and Try again sends it and clears the notice", async () => {
    const api = flakyApi();
    render(<Screen account={ready("p1")} api={api} />);
    await flush();
    expect(notice()).toBeNull();

    api.fail = true;
    const before = readSettings().confirmEndTurn;
    fireEvent.click(screen.getByTestId("setting-confirmEndTurn"));
    await flush(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(readSettings().confirmEndTurn).toBe(!before);
    expect(notice()).toBeInTheDocument();

    api.fail = false;
    fireEvent.click(screen.getByTestId("settings-sync-retry"));
    await flush();
    expect(api.save).toHaveBeenCalledTimes(2);
    expect(Object.keys((api.save.mock.calls[1] as [string, Record<string, PlayerSettingsGroup>])[1])).toEqual([
      "gameplay",
    ]);
    expect(notice()).toBeNull();
  });

  it("R1758000 shows no notice with nothing syncing, while a request is out, or once saved", async () => {
    const api = flakyApi();
    const view = render(<Screen account={{ kind: "anonymous" } as unknown as Account} api={api} />);
    await flush();
    expect(readSettingsSyncState().phase).toBe("signedOut");
    expect(notice()).toBeNull();
    expect(api.load).not.toHaveBeenCalled();

    let release: () => void = () => undefined;
    api.gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    view.rerender(<Screen account={ready("p1")} api={api} />);
    await flush();
    expect(readSettingsSyncState().phase).toBe("syncing");
    expect(notice()).toBeNull();

    api.gate = null;
    release();
    await flush();
    expect(readSettingsSyncState().phase).toBe("saved");
    expect(notice()).toBeNull();
  });

  it("R1758000 R634's automatic retry on coming back online clears the notice too", async () => {
    const api = flakyApi();
    api.fail = true;
    render(<Screen account={ready("p1")} api={api} />);
    await flush();
    expect(notice()).toBeInTheDocument();

    api.fail = false;
    await act(async () => {
      window.dispatchEvent(new Event("online"));
      await vi.advanceTimersByTimeAsync(0);
    });
    expect(api.load).toHaveBeenCalledTimes(2);
    expect(notice()).toBeNull();
  });
});

describe("R6984000 the settings dialog's notice of a switch the device refused to keep", () => {
  it("R6984000 a refused flip shows the notice beside its switch, holds for the page, and Try again keeps it with no notice", () => {
    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    const before = readSettings().confirmEndTurn;
    try {
      render(<SettingsPanel onClose={() => undefined} slots={[]} />);
      expect(screen.queryByTestId("storage-notice-confirmEndTurn")).toBeNull();
      fireEvent.click(screen.getByTestId("setting-confirmEndTurn"));
      expect(readSettings().confirmEndTurn).toBe(!before);
      expect(isSettingsUnsaved()).toBe(true);
      expect(screen.getByTestId("storage-notice-confirmEndTurn")).toHaveTextContent(
        "This device could not keep this setting",
      );
      expect(localStorage.getItem(SETTINGS_STORAGE_KEY)).toBeNull();
    } finally {
      setItem.mockRestore();
    }
    fireEvent.click(screen.getByTestId("storage-retry-confirmEndTurn"));
    expect(JSON.parse(localStorage.getItem(SETTINGS_STORAGE_KEY) ?? "null")).toMatchObject({
      confirmEndTurn: !before,
    });
    expect(isSettingsUnsaved()).toBe(false);
    expect(screen.queryByTestId("storage-notice-confirmEndTurn")).toBeNull();
  });

  it("R6984000 with storage working no notice appears after a flip", () => {
    render(<SettingsPanel onClose={() => undefined} slots={[]} />);
    fireEvent.click(screen.getByTestId("setting-confirmEndTurn"));
    expect(screen.queryByTestId("storage-notice-confirmEndTurn")).toBeNull();
    expect(isSettingsUnsaved()).toBe(false);
  });

  // docs/implicit-states.md M20
  it("R6984000 Try again with storage still refusing keeps the notice and the choice", () => {
    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    const before = readSettings().confirmEndTurn;
    try {
      render(<SettingsPanel onClose={() => undefined} slots={[]} />);
      fireEvent.click(screen.getByTestId("setting-confirmEndTurn"));
      expect(screen.getByTestId("storage-notice-confirmEndTurn")).toBeInTheDocument();

      fireEvent.click(screen.getByTestId("storage-retry-confirmEndTurn"));
      expect(isSettingsUnsaved()).toBe(true);
      expect(readSettings().confirmEndTurn).toBe(!before);
      expect(screen.getByTestId("storage-notice-confirmEndTurn")).toHaveTextContent(
        "This device could not keep this setting",
      );
      expect(localStorage.getItem(SETTINGS_STORAGE_KEY)).toBeNull();
    } finally {
      setItem.mockRestore();
    }
  });

  // docs/implicit-states.md M21
  it("R6984000 another tab's write clears the notice, and this tab takes that tab's value", () => {
    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    const before = readSettings().confirmEndTurn;
    try {
      render(<SettingsPanel onClose={() => undefined} slots={[]} />);
      fireEvent.click(screen.getByTestId("setting-confirmEndTurn"));
      expect(screen.getByTestId("storage-notice-confirmEndTurn")).toBeInTheDocument();
    } finally {
      setItem.mockRestore();
    }

    // Another tab kept its own choice under the key: storage holds something else now.
    act(() => {
      window.dispatchEvent(
        new StorageEvent("storage", {
          key: SETTINGS_STORAGE_KEY,
          newValue: JSON.stringify({ ...readSettings(), confirmEndTurn: before }),
        }),
      );
    });
    expect(isSettingsUnsaved()).toBe(false);
    expect(readSettings().confirmEndTurn).toBe(before);
    expect(screen.queryByTestId("storage-notice-confirmEndTurn")).toBeNull();
  });

  // docs/implicit-states.md M22
  it("R6984000 the account's copy taken in while the device refuses to keep it shows no notice", async () => {
    const api = flakyApi();
    const before = readSettings().confirmEndTurn;
    api.load.mockImplementation(async () => ({
      groups: { gameplay: { at: 1_000, values: { confirmEndTurn: !before } } },
    }) satisfies PlayerSettingsAccountCopy);
    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    try {
      render(<Screen account={ready("p1")} api={api} />);
      await flush();
      expect(api.load).toHaveBeenCalledTimes(1);
      expect(readSettings().confirmEndTurn, "adopted for the page").toBe(!before);
      expect(isSettingsUnsaved(), "the store knows the device did not keep it").toBe(true);
      expect(screen.queryByTestId("storage-notice-confirmEndTurn"), "adopting is not the player's flip").toBeNull();
      expect(api.save).not.toHaveBeenCalled();
    } finally {
      setItem.mockRestore();
    }
  });
});

describe("#7863 the bots opt-in (R7862003)", () => {
  it("R7862003 the Gameplay tab holds Match me against player bots only while the Bot API is live, off by default", () => {
    const { unmount } = render(<SettingsPanel onClose={() => undefined} slots={[]} botApi={false} />);
    expect(screen.queryByTestId("setting-matchPlayerBots")).toBeNull();
    unmount();

    render(<SettingsPanel onClose={() => undefined} slots={[]} botApi />);
    const control = screen.getByTestId("setting-matchPlayerBots");
    expect(readSettings().matchPlayerBots).toBe(false);
    fireEvent.click(control);
    expect(readSettings().matchPlayerBots).toBe(true);
    expect(JSON.parse(localStorage.getItem(SETTINGS_STORAGE_KEY) ?? "null")).toMatchObject({ matchPlayerBots: true });
  });
});
