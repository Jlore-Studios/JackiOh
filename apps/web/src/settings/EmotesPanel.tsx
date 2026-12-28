// R10041001: the Emotes tab's body, the Collection's picker over what the signed-in account owns. The gear is on screens no
// gate covers too, so the ownership is read here; signed out, the free emotes alone may be picked, for practice.

import type { ReactElement } from "react";

import { ViewerAccountCosmetics } from "../cards/ownedFullArt.ts";
import EmoteHandPicker from "../collection/EmoteHandPicker.tsx";
import { t } from "../i18n/i18n.ts";
import { useAccount } from "../net/gate.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";

import "../auth/tavern.css";

export default function EmotesPanel(): ReactElement {
  const account = useAccount();
  if (account.kind === "loading") return <Skeleton variant="panel" label={t("Loading your emotes…")} />;
  const token = account.kind === "ready" && account.me.profile.status === "active" ? account.token : null;
  return (
    <div className="tavern app-shell emote-settings">
      <ViewerAccountCosmetics token={token}>
        <EmoteHandPicker token={token} />
      </ViewerAccountCosmetics>
    </div>
  );
}
