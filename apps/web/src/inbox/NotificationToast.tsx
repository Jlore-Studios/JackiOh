// R4039001: one toast for the newest row the server writes to the player's notification feed, mounted once beside
// the challenge and lobby invite toasts (`main.tsx`). Each row the social socket pushes replaces the toast before
// it (the Recent section keeps them all); a `lobbyInvite` has its own toast (`lobby/LobbyInviteToast.tsx`) and
// shows none here. R7325000: it is news, in the one stack, so it goes by itself after `TOAST_INFO_MS` on screen,
// and the stack holds it while a board is up and shows it once the board goes. Each push is also a desktop
// notification when the tab is hidden (`desktop.ts`).
// R5535000: a `notificationGone` push takes the toast away when it is of the friend request or daily challenge
// its sender took back (the same kind and subject), shown or held behind a board; a desktop notification stays.
// R5659000: the player's own accept or decline of that request or challenge in this tab (`notificationAnswered`)
// takes it the same way. Rule 7: Open goes where the row names; the screen there reads its own state.

import { useEffect, useState, type ReactElement } from "react";

import { t, useLocale } from "../i18n/i18n.ts";
import { navigate } from "../net/navigate.ts";
import type { FeedNotification } from "../net/notifications.ts";
import { TOAST_INFO_MS } from "../toast/stack.ts";
import { Toast } from "../toast/Toast.tsx";
import { onNotificationGonePush, onNotificationPush } from "../together/socialPoll.ts";
import { Named } from "../together/words.tsx";
import { notifyDesktop } from "./desktop.ts";
import { feedHasActor, feedLine, feedName, feedPath, feedSentence } from "./feed.ts";
import { inboxTestid } from "./testids.ts";

export function NotificationToast(): ReactElement | null {
  useLocale();
  const [pending, setPending] = useState<FeedNotification | null>(null);

  useEffect(() => {
    const offRow = onNotificationPush((row) => {
      notifyDesktop(row);
      if (row.kind !== "lobbyInvite") setPending(row);
    });
    const offGone = onNotificationGonePush((kind, subject) => {
      setPending((held) => (held !== null && held.kind === kind && held.subject === subject ? null : held));
    });
    return () => {
      offRow();
      offGone();
    };
  }, []);

  if (pending === null) return null;
  const path = feedPath(pending);
  return (
    <Toast
      key={pending.id}
      kind="notification"
      label={t("Notification")}
      testid={inboxTestid.toast}
      data={{ "data-kind": pending.kind }}
      title={feedHasActor(pending) ? <Named text={feedSentence(pending)} name={feedName(pending)} /> : feedLine(pending)}
      actions={
        path === null ? undefined : (
          <button
            type="button"
            className="button-primary"
            data-testid={inboxTestid.toastOpen}
            onClick={() => {
              if (navigate(path)) setPending(null);
            }}
          >
            {t("Open")}
          </button>
        )
      }
      timeoutMs={TOAST_INFO_MS}
      dismissTestid={inboxTestid.toastDismiss}
      onDismiss={() => {
        setPending(null);
      }}
    />
  );
}
