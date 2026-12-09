// The held-packs tray (#5820, part 4 of #5816): the way into the pack-opening scene from the
// Shop's Card Packs category. A collapsed entry names the total held; opened, it is a full-width
// shelf of one `PackObject` stack per held kind, whose depth hints at the count with the count
// labeled beside it. Choosing a stack brings that pack forward with the same Open and Open all
// the panel always had (up to `PACKS_OPEN_ALL_MAX`, R3212000), through the same `onOpen` the scene
// plays exactly as today: the tray sends no request itself (R3211000, R2378000).
//
// THE TRAY IS OPENED FROM OUTSIDE ITS PANEL: the top bar's badge and the Featured hero's "Open now"
// open it and bring a pack forward, so the open state and that pack (the shelf's own choice too)
// live in this module store (`net/spending.ts`' pattern), not in the panel. THE CLIENT DECIDES
// NOTHING (CLAUDE.md rule 7): every count and label reads the `info` the server's `GET /api/packs`
// answered.

import { useSyncExternalStore, type CSSProperties, type ReactElement } from "react";

import { PACKS_OPEN_ALL_MAX } from "@jackioh/server-config";

import { EmptyState } from "../empty/EmptyState.tsx";
import { DialogClose } from "../game/Dialog.tsx";
import { t } from "../i18n/i18n.ts";
import type { PacksResponse } from "../net/api.ts";
import { shopPath } from "../shop/storefront.ts";
import PackObject from "./PackObject.tsx";
import { PACK_TRAY_DEPTH_MAX, packName, packTestid } from "./packs.ts";

type TrayState = { open: boolean; pack: string | null };

let tray: TrayState = { open: false, pack: null };

const listeners = new Set<() => void>();

function subscribe(onChange: () => void): () => void {
  listeners.add(onChange);
  return () => {
    listeners.delete(onChange);
  };
}

function snapshot(): TrayState {
  return tray;
}

function snapshotServer(): TrayState {
  return { open: false, pack: null };
}

function notify(): void {
  for (const listener of [...listeners]) listener();
}

/** Opens the tray, bringing `pack` forward when named (the badge names none, Open now its bought kind). */
export function openTray(pack?: string): void {
  tray = { open: true, pack: pack ?? null };
  notify();
}

/**
 * Brings `pack` forward on the open tray, the shelf's own choice. It lives in the store with Open
 * now's, so whichever came last wins: a stack picked by hand never hides the kind Open now names.
 */
export function selectTray(pack: string): void {
  tray = { ...tray, pack };
  notify();
}

/** Closes the tray, forgetting what it brought forward. */
export function closeTray(): void {
  tray = { open: false, pack: null };
  notify();
}

/** The tray's state, for the panel that draws it. */
export function useTray(): TrayState {
  return useSyncExternalStore(subscribe, snapshot, snapshotServer);
}

/** A closed tray with nothing brought forward, for tests. */
export function resetTrayForTests(): void {
  tray = { open: false, pack: null };
}

export default function HeldPacksTray({
  info,
  waiting,
  selected,
  onSelect,
  onOpen,
  open,
  onToggle,
}: {
  /** The server's `GET /api/packs` answer: every kind held and its count. */
  info: PacksResponse;
  /** One of the tab's spends is out: Open and Open all wait, as the panel's always did (R2378000). */
  waiting: boolean;
  /** The kind brought forward, or null while the shelf waits for a choice. */
  selected: string | null;
  onSelect: (pack: string) => void;
  /** The panel's `start`: the scene and its requests run exactly as without the tray. */
  onOpen: (pack: string, count: number) => void;
  /** The store's open state, or true while nothing is held so the empty shelf shows. */
  open: boolean;
  onToggle: () => void;
}): ReactElement {
  if (info.unopened.length === 0) {
    return (
      <section className="packs-tray" data-testid={packTestid.tray} aria-label={t("Held packs")}>
        <EmptyState
          text={t("No unopened packs.")}
          testId={packTestid.none}
          action={{ to: shopPath("packs"), label: t("Card packs"), testId: packTestid.trayPacks }}
        />
      </section>
    );
  }
  if (!open) {
    const total = info.unopened.reduce((sum, entry) => sum + entry.count, 0);
    return (
      <button
        type="button"
        className="packs-tray__entry"
        data-testid={packTestid.trayEntry}
        onClick={() => {
          openTray();
        }}
      >
        {t("Held packs: {total}", { total })}
      </button>
    );
  }
  const chosen = selected === null ? null : (info.unopened.find((entry) => entry.pack === selected) ?? null);
  return (
    <section className="packs-tray" data-testid={packTestid.tray} aria-label={t("Held packs")}>
      <div className="packs-tray__shelf">
        {info.unopened.map(({ pack, count }) => (
          <button
            key={pack}
            type="button"
            className="packs-tray__stack"
            data-testid={packTestid.stack(pack)}
            data-selected={pack === chosen?.pack ? "true" : undefined}
            aria-pressed={pack === chosen?.pack}
            onClick={() => {
              onSelect(pack);
            }}
          >
            <span
              className="packs-tray__layers"
              aria-hidden="true"
              style={{ "--tray-depth": Math.min(count, PACK_TRAY_DEPTH_MAX) - 1 } as CSSProperties}
            >
              <PackObject pack={pack} size="shelf" />
            </span>
            <span className="packs-tray__count" data-testid={packTestid.heldRow(pack)}>
              {t("{pack}: {count} unopened", { pack: packName(pack), count })}
            </span>
          </button>
        ))}
      </div>
      {chosen === null ? null : (
        <div className="packs-tray__forward">
          <button
            type="button"
            className="spend-wait"
            data-testid={packTestid.open(chosen.pack)}
            disabled={waiting}
            aria-busy={waiting}
            onClick={() => {
              onOpen(chosen.pack, 1);
            }}
          >
            {t("Open")}
          </button>
          {chosen.count > 1 ? (
            <button
              type="button"
              className="spend-wait"
              data-testid={packTestid.openAll(chosen.pack)}
              disabled={waiting}
              aria-busy={waiting}
              onClick={() => {
                onOpen(chosen.pack, Math.min(chosen.count, PACKS_OPEN_ALL_MAX));
              }}
            >
              {t("Open all {count}", { count: Math.min(chosen.count, PACKS_OPEN_ALL_MAX) })}
            </button>
          ) : null}
        </div>
      )}
      <DialogClose testid={packTestid.trayClose} onClick={onToggle} />
    </section>
  );
}
