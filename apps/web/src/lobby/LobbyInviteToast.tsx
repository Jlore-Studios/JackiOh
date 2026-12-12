// A friend's lobby invite (R3730005) as a toast with Open and Dismiss. R3729002: `inbox/invites.ts` keeps
// each invite, so Dismiss only sends the toast away and the bell's inbox lists it until `INBOX_INVITE_KEEP_MS`;
// Open is a join, so it drops the invite (and only hides the toast when a leave guard holds the move). The
// server sends the frame once, so a tab with no socket misses it. Rule 7: Open only goes to the lobby; the
// lobby's own screen enters it, and the server decides. R5476000: `lobbyInviteGone` drops the invite, toast
// and row alike.

import { useEffect, type ReactElement } from "react";

import { dropInvite, hideInviteToast, noteInvite, useInvites } from "../inbox/invites.ts";
import { t, useLocale } from "../i18n/i18n.ts";
import { navigate, paths } from "../net/navigate.ts";
import { onLobbyInviteGonePush, onLobbyInvitePush } from "../together/socialPoll.ts";
import { lobbyTestid } from "./testids.ts";
import "./lobby.css";

export function LobbyInviteToast(): ReactElement | null {
  useLocale();
  const invites = useInvites().filter((invite) => !invite.toastHidden);
  useEffect(() => {
    const offInvite = onLobbyInvitePush((invite) => noteInvite(invite));
    const offGone = onLobbyInviteGonePush((code) => dropInvite(code));
    return () => {
      offInvite();
      offGone();
    };
  }, []);
  if (invites.length === 0) return null;
  return (
    <div className="lobby-invite-toasts" role="region" aria-label={t("Lobby invites")}>
      {invites.map((invite) => (
        <div key={invite.code} className="lobby-invite-toast" role="status" data-testid={lobbyTestid.inviteToast}>
          <p>
            {invite.format === "coop"
              ? t("{name} invites you to a co-op lobby", { name: invite.from.username })
              : invite.format === "2v2"
                ? t("{name} invites you to a 2v2 lobby", { name: invite.from.username })
                : t("{name} invites you to a 1v1 lobby", { name: invite.from.username })}
          </p>
          <div className="lobby-invite-toast__actions">
            <button
              type="button"
              className="button-primary"
              data-testid={lobbyTestid.inviteOpen}
              onClick={() => {
                if (navigate(paths.lobby(invite.code))) dropInvite(invite.code);
                else hideInviteToast(invite.code);
              }}
            >
              {t("Open")}
            </button>
            <button
              type="button"
              className="button-secondary"
              data-testid={lobbyTestid.inviteDismiss}
              onClick={() => {
                hideInviteToast(invite.code);
              }}
            >
              {t("Dismiss")}
            </button>
          </div>
        </div>
      ))}
    </div>
  );
}
