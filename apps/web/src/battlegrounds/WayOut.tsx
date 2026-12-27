// Off a live game, wherever a screen has room for it: the shop, the hero pick and the fight. What it asks is the route's.

import { useContext, type ReactElement } from "react";

import { t, useLocale } from "../i18n/i18n.ts";
import { Icon } from "../icons/Icon.tsx";
import { WayOutContext } from "./store.ts";
import { bgTestid } from "./testids.ts";

export function WayOut(): ReactElement | null {
  useLocale();
  const onPress = useContext(WayOutContext);
  if (onPress === null) return null;
  return (
    <button type="button" className="link-button bg-way-out" data-testid={bgTestid.wayOut} aria-label={t("Leave the game")} title={t("Leave the game")} onClick={onPress}>
      <Icon name="door" />
    </button>
  );
}
