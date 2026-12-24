// The inbox's bell (R3729002), in the shell's top bar and the landing's corner: one press opens everything waiting
// on the player (`InboxPanel.tsx`). Its badge counts what needs them (`order.ts`); until the daily list has been
// read, the social read's `dailyWaiting` stands for its games.
// R4039001: with nothing counted, a dot says the notification feed holds rows not yet read (the social read's
// `notificationsUnread`), and while the tab is hidden its title carries the count (`title.ts`).
//
// The bell adds no server state: it reads the social snapshot the shell already polls (`together/socialPoll.ts`)
// and, while shown, the daily list, the friends list and the shared replays (`store.ts`). It is hidden when no
// session is held, the server refused the session, or the first social read has not answered, as the Friends
// button is, and the panel is portalled to the page as the Friends panel is, so the bar's layout cannot clip it.
// #9059: the panel arrives lazily through `inboxPanelChunk.ts`, prefetched on bell intent and shown behind a
// rows skeleton while it loads; a failed download reaches the route's boundary (`main.tsx`). The sheet's
// stylesheets stay imported here, as the bell's own rules are among them.
//
// Rule 7: nothing here is a rule; the badge is a count of what the server said is waiting.

import { Suspense, useCallback, useId, useRef, useState, type ReactElement } from "react";
import { createPortal } from "react-dom";

import { useVisibleNow } from "../game/visibleNow.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { readSession } from "../net/session.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { useSocialReads } from "../together/socialPoll.ts";
import { INBOX_TICK_MS } from "./config.ts";
import { useInvites } from "./invites.ts";
import { inboxPanelChunk, prefetchInboxPanel } from "./inboxPanelChunk.ts";
import { inboxBadge, inboxItems } from "./order.ts";
import { inboxStatus, useInboxPoll, useInboxReads } from "./store.ts";
import { inboxTestid } from "./testids.ts";
import { useHiddenTitleCount } from "./title.ts";

import "../auth/tavern.css";
import "../routes/lobby.css";
import "../together/together.css";
import "../routes/top-bar.css";
import "./inbox.css";

export function InboxIcon(): ReactElement {
  return (
    <svg viewBox="0 0 24 24" width="20" height="20" focusable="false">
      <path d="M12 2.5a1.5 1.5 0 0 1 1.5 1.5v.6c2.7.7 4.5 3.1 4.5 6v3.3l1.8 2.7a1 1 0 0 1-.8 1.6H5a1 1 0 0 1-.8-1.6L6 13.9v-3.3c0-2.9 1.8-5.3 4.5-6V4A1.5 1.5 0 0 1 12 2.5z" fill="currentColor" />
      <path d="M9.5 19.5h5a2.5 2.5 0 0 1-5 0z" fill="currentColor" />
    </svg>
  );
}

export function InboxBell(): ReactElement | null {
  useLocale();
  const reads = useSocialReads();
  const inbox = useInboxReads();
  const invites = useInvites();
  const now = useVisibleNow(INBOX_TICK_MS);
  const panelId = useId();
  const button = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);

  const active = readSession() !== null && !reads.refused && reads.challengeReads > 0;
  useInboxPoll(active, reads.challengeReads);

  const closePanel = useCallback((): void => {
    setOpen(false);
    const element = button.current;
    if (element !== null && element.isConnected) element.focus({ preventScroll: true });
  }, []);

  const items = inboxItems(
    {
      challenges: reads.incoming,
      rush: reads.rush.incoming,
      invites,
      daily: inbox.daily,
      requests: Array.isArray(inbox.friends?.incoming) ? inbox.friends.incoming : [],
      shared: inbox.shared ?? [],
    },
    now,
  );
  const count = inboxBadge(items, inbox.seen) + (inbox.daily === null ? reads.dailyWaiting : 0);
  useHiddenTitleCount(active ? count : 0);

  if (!active) return null;

  // R4039001: the badge counts what waits; with nothing counted, the dot says something happened.
  const dot = count === 0 && reads.notificationsUnread > 0;

  return (
    <>
      <button
        ref={button}
        type="button"
        className="inbox-bell top-bar-button top-bar-button--round"
        data-testid={inboxTestid.bell}
        aria-label={count > 0 ? t("Inbox, {count} waiting for you", { count: formatNumber(count) }) : dot ? t("Inbox, new notifications") : t("Inbox")}
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-controls={open ? panelId : undefined}
        title={t("Inbox")}
        data-live={reads.live ? "true" : "false"}
        onClick={() => {
          setOpen(true);
        }}
        onPointerEnter={prefetchInboxPanel}
        onFocus={prefetchInboxPanel}
        onTouchStart={prefetchInboxPanel}
      >
        <span aria-hidden="true" className="inbox-bell__icon">
          <InboxIcon />
        </span>
        {count > 0 ? (
          <span className="together-badge inbox-bell__badge" data-testid={inboxTestid.badge} aria-hidden="true">
            {formatNumber(count)}
          </span>
        ) : null}
        {dot ? <span className="inbox-bell__dot" data-testid={inboxTestid.dot} aria-hidden="true" /> : null}
      </button>
      {open
        ? createPortal(
            <Suspense fallback={<Skeleton variant="rows" label={t("Loading…")} />}>
              <div className="tavern lobby together-screen inbox-layer">
                <inboxPanelChunk.Screen id={panelId} items={items} now={now} status={inboxStatus(inbox)} onClose={closePanel} />
              </div>
            </Suspense>,
            document.body,
          )
        : null}
    </>
  );
}
