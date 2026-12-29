// R10041001: the Emotes tab's body, the Collection's picker over what the signed-in account owns. The gear is on screens no
// gate covers too, so the ownership is read here; signed out, the free emotes alone may be picked, for practice, into
// the hand this device holds. An account that did not load is not signed out: its hand is left alone.

import type { ReactElement } from "react";

import { ViewerAccountCosmetics } from "../cards/ownedFullArt.ts";
import EmoteHandPicker from "../collection/EmoteHandPicker.tsx";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { t } from "../i18n/i18n.ts";
import { useAccount } from "../net/gate.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";

import "../auth/tavern.css";

export default function EmotesPanel(): ReactElement {
  const account = useAccount();
  if (account.kind === "loading") return <Skeleton variant="panel" label={t("Loading your emotes…")} />;
  if (account.kind === "error") {
    return (
      <div className="tavern app-shell emote-settings">
        <LoadFailed
          what={t("Your account didn't load.")}
          failure={account}
          onRetry={() => account.retry?.()}
          testId="settings-emotes-account-failed"
          retryTestId="settings-emotes-account-retry"
        />
      </div>
    );
  }
  const token = account.kind === "ready" && account.me.profile.status === "active" ? account.token : null;
  return (
    <div className="tavern app-shell emote-settings">
      <ViewerAccountCosmetics token={token}>
        <EmoteHandPicker token={token} unjudged={token === null} />
      </ViewerAccountCosmetics>
    </div>
  );
}
