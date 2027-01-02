// Every Battlegrounds augment and hero power has an icon of its own (#9963): one picture per `icon`
// key of `augments.json` and `heroes.json` (iconArt.tsx). An augment's frame
// shows its tier by shape as well as color (Silver a rounded square, Gold a hexagon, Prismatic a cut gem),
// a hero power's badge is round with its price on a coin, so one is never taken for the other.

import { useId, useLayoutEffect, useMemo, useRef, type CSSProperties, type FocusEvent, type KeyboardEvent, type ReactElement, type ReactNode } from "react";
import { createPortal } from "react-dom";

import type { BgAugmentTier, BgHero, WarbandPerk } from "@jackioh/run";

import { INSPECT_KEY_SHORTCUT, isInspectKey } from "../cards/inspect/keys.ts";
import { OVERLAY_ROOT_PROPS, closeHoverFor, openInspect, useModalOverlay } from "../cards/inspect/store.ts";
import { placePreview, rectOf } from "../cards/inspect/placement.ts";
import { useInspectTrigger, type InspectOverlayState } from "../cards/inspect/useInspectTrigger.tsx";
import { DialogClose } from "../game/Dialog.tsx";
import { powerUsesLeftWord } from "../game/countWords.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { Coin } from "./Coin.tsx";
import { goldWords } from "./gold.ts";
import { augmentText } from "./augmentText.ts";
import { bgContent } from "./content.ts";
import { AugmentFrame, PowerArt } from "./iconArt.tsx";
import { bgTestid } from "./testids.ts";
import "./icons.css";

export { Pictogram } from "./iconArt.tsx";

/** An augment tier in words, for the pick, the dialog and the screen reader's icon label. */
export function augmentTierWord(tier: BgAugmentTier): string {
  if (tier === "silver") return t("Silver");
  return tier === "gold" ? t("Gold") : t("Prismatic");
}

/** A tavern tier in words, wherever the mode reads one out. */
export function tierWords(tier: number): string {
  return t("Tier {tier}", { tier: formatNumber(tier) });
}

/** What a combat perk's firing lights: the held augment whose passive grants it. Each combat perk type has
 * one granter (fights.rs builds warbands from these passives), so the perk names the augment. */
export function augmentForPerk(perk: WarbandPerk): string | null {
  for (const augment of Object.values(bgContent().augments)) {
    for (const passive of augment.passives ?? []) {
      if (passive.type === "perk" && passive.perk.type === perk.type) return augment.id;
    }
  }
  return null;
}

type IconOverlay = {
  title: string;
  sub: string;
  text: string;
  extra?: string;
  frame: ReactElement;
};

/** The hover preview: the name, the tier or price, and the full text beside the anchor. It takes no pointer
 * events and is aria-hidden, like the card preview, so it never covers what a click aims at. */
function IconPreview({ overlay, anchor }: { overlay: IconOverlay; anchor: { left: number; top: number; width: number; height: number } }): ReactElement {
  const ref = useRef<HTMLDivElement>(null);
  const placed = placePreview(anchor, { width: window.innerWidth, height: window.innerHeight }, { width: 260, height: 120 }, "beside");
  useLayoutEffect(() => {
    const element = ref.current;
    if (element === null) return;
    const width = element.offsetWidth;
    const height = element.offsetHeight;
    if (width === 0 || height === 0) return;
    const measured = placePreview(anchor, { width: window.innerWidth, height: window.innerHeight }, { width, height }, "beside");
    element.style.left = `${String(measured.left)}px`;
    element.style.top = `${String(measured.top)}px`;
  }, [anchor]);
  return createPortal(
    <div
      ref={ref}
      className="bg-iconpreview"
      data-testid={bgTestid.iconPreview}
      aria-hidden="true"
      style={{ position: "fixed", left: placed.left, top: placed.top, pointerEvents: "none" }}
      {...OVERLAY_ROOT_PROPS}
    >
      <div className="bg-iconpreview__frame" aria-hidden="true">
        {overlay.frame}
      </div>
      <div className="bg-iconpreview__words">
        <p className="bg-iconpreview__title">{overlay.title}</p>
        <p className="bg-iconpreview__sub">{overlay.sub}</p>
        <p className="bg-iconpreview__text">{overlay.text}</p>
        {overlay.extra !== undefined && <p className="bg-iconpreview__extra">{overlay.extra}</p>}
      </div>
    </div>,
    document.body,
  );
}

/** The sheet a hold or the inspect key opens: the same words, with a close. */
function IconSheetDialog({ overlay, onClose }: { overlay: IconOverlay; onClose: () => void }): ReactElement {
  useLocale();
  const closeButton = useRef<HTMLButtonElement>(null);
  const modal = useModalOverlay(onClose, closeButton);
  return createPortal(
    <div className="inspect-layer inspect-layer--sheet" {...modal.layerProps}>
      <div className="inspect-scrim" data-testid={bgTestid.iconScrim} aria-hidden="true" {...modal.dismissProps} />
      <div className="bg-iconsheet" data-testid={bgTestid.iconSheet} role="dialog" aria-modal="true" aria-label={overlay.title}>
        <div className="bg-iconsheet__frame" aria-hidden="true">
          {overlay.frame}
        </div>
        <p className="bg-iconsheet__title">{overlay.title}</p>
        <p className="bg-iconsheet__sub">{overlay.sub}</p>
        <p className="bg-iconsheet__text">{overlay.text}</p>
        {overlay.extra !== undefined && <p className="bg-iconsheet__extra">{overlay.extra}</p>}
        <DialogClose buttonRef={closeButton} testid={bgTestid.iconClose} {...modal.dismissProps} />
      </div>
    </div>,
    document.body,
  );
}

/** A render subject the trigger's hover, hold and inspect key open without using anything. */
function useIconInspect(overlay: IconOverlay | null, key: string) {
  const subject = useMemo(
    () =>
      overlay === null
        ? null
        : {
            key,
            render: ({ mode, anchor, close }: InspectOverlayState) =>
              mode === "hover" ? <IconPreview overlay={overlay} anchor={anchor} /> : <IconSheetDialog overlay={overlay} onClose={close} />,
          },
    [overlay, key],
  );
  return useInspectTrigger(subject, { touchSheet: true });
}

/** Keyboard and focus handling every icon trigger shares: focus previews, the inspect key sheets, and neither
 * uses anything. */
function iconKeyHandlers(key: string, openSheet: (element: Element) => void): {
  onFocus: (event: FocusEvent<HTMLElement>) => void;
  onBlur: () => void;
  onKeyDown: (event: KeyboardEvent<HTMLElement>) => void;
} {
  return {
    onFocus: (event) => {
      openInspect({ key, mode: "hover", anchor: rectOf(event.currentTarget) });
    },
    onBlur: () => {
      closeHoverFor(key);
    },
    onKeyDown: (event) => {
      if (!isInspectKey(event)) return;
      event.preventDefault();
      event.stopPropagation();
      openSheet(event.currentTarget);
    },
  };
}

/** An augment's icon in its tier's frame, with its name, tier and text a hover, a hold or keyboard focus away.
 * A screen reader hears the name and the tier. `lit` while its perk's step plays in a fight. */
export function AugmentIcon({
  id,
  size = "sm",
  lit = false,
  px,
  numbers,
}: {
  id: string;
  size?: "lg" | "sm";
  lit?: boolean;
  px?: number;
  numbers?: Readonly<Record<string, number>>;
}): ReactElement | null {
  useLocale();
  const uid = useId();
  const augment = bgContent().augments[id];
  const key = useMemo(() => `bg-augment-${id}-${uid}`, [id, uid]);
  const overlay: IconOverlay | null =
    augment === undefined
      ? null
      : {
          title: t(augment.name),
          sub: augmentTierWord(augment.tier),
          text: augmentText(augment, numbers),
          frame: <AugmentFrame icon={augment.icon} tier={augment.tier} />,
        };
  const inspect = useIconInspect(overlay, key);
  if (augment === undefined || overlay === null) return null;
  const style = px === undefined ? undefined : ({ width: px, height: px } as CSSProperties);
  return (
    <>
      <span
        className="bg-augicon"
        data-testid={bgTestid.augmentIcon(id)}
        data-tier={augment.tier}
        data-size={size}
        data-lit={lit ? "true" : undefined}
        role="img"
        tabIndex={0}
        aria-label={[t(augment.name), augmentTierWord(augment.tier)].join(", ")}
        aria-keyshortcuts={INSPECT_KEY_SHORTCUT}
        style={style}
        onClick={(event) => {
          inspect.openSheet(event.currentTarget);
        }}
        {...inspect.handlers}
        {...iconKeyHandlers(key, inspect.openSheet)}
      >
        <AugmentFrame icon={augment.icon} tier={augment.tier} />
      </span>
      {inspect.overlay}
    </>
  );
}

/** Used up, which its refusal says whole. */
function isSpent({ refusal, usesLeft }: { refusal?: string; usesLeft?: number | null }): boolean {
  return usesLeft === 0 && refusal !== undefined;
}

/** What the viewer hears and reads of their hero power: its price in words, and, in the shop, whether it can
 * be used now and what is left of it. */
export function powerWords(heroId: string, showing?: { refusal?: string; usesLeft?: number | null; roundsLeft?: number }): string {
  const entry = bgContent().heroes[heroId];
  if (entry === undefined) return heroId;
  const price = entry.power.price === undefined ? t("Passive") : goldWords(entry.power.price);
  const parts = [t(entry.power.name), price];
  if (showing?.refusal !== undefined) parts.push(t(showing.refusal));
  if (showing?.usesLeft !== undefined && showing.usesLeft !== null && !isSpent(showing)) {
    parts.push(powerUsesLeftWord(showing.usesLeft));
  }
  if ((showing?.roundsLeft ?? 0) > 0) {
    parts.push(
      showing?.roundsLeft === 1
        ? t("Usable again next round")
        : t("Usable again in {count} rounds", { count: formatNumber(showing?.roundsLeft ?? 0) }),
    );
  }
  return parts.join(", ");
}

/** The viewer's hero power as the shop sees it: why it refuses, and what is left of it. */
export function ownPowerShowing(view: { seats: readonly { hero?: string }[]; seat: number; round: number; own: { powerRefusal?: string; powerUses: number; powerRound: number } }): {
  refusal?: string;
  usesLeft: number | null;
  roundsLeft: number;
} | null {
  const hero = view.seats[view.seat]?.hero;
  const entry = hero === undefined ? undefined : bgContent().heroes[hero];
  if (entry === undefined) return null;
  return {
    refusal: view.own.powerRefusal ?? undefined,
    usesLeft: entry.power.uses === undefined ? null : entry.power.uses - view.own.powerUses,
    roundsLeft: Math.max(0, view.own.powerRound - view.round),
  };
}

/** A hero power's countdown badge: "Next round" when it returns next round, "In N rounds" while
 * it recharges longer, then "{count} left" for its remaining uses (0 left included). Nothing when
 * the power has no use limit and is not recharging. It takes the counts `ownPowerShowing`
 * already computed, never `powerRound` or `round`, so the badge and the note cannot disagree. */
export function PowerLeft({ usesLeft, roundsLeft }: { usesLeft: number | null; roundsLeft: number }): ReactElement | null {
  useLocale();
  if (roundsLeft === 1) {
    return (
      <span className="bg-power__left" aria-hidden="true">
        {t("Next round")}
      </span>
    );
  }
  if (roundsLeft > 1) {
    return (
      <span className="bg-power__left" aria-hidden="true">
        {t("In {count} rounds", { count: formatNumber(roundsLeft) })}
      </span>
    );
  }
  if (usesLeft !== null) {
    return (
      <span className="bg-power__left" aria-hidden="true">
        {t("{count} left", { count: formatNumber(usesLeft) })}
      </span>
    );
  }
  return null;
}

/** The overlay a hero power icon inspects to: its name, price, text and what is left of it. */
function powerOverlay(
  entry: BgHero | undefined,
  showing: { refusal?: string; usesLeft?: number | null; roundsLeft?: number } | undefined,
): IconOverlay | null {
  if (entry === undefined) return null;
  const price = entry.power.price === undefined ? t("Passive") : goldWords(entry.power.price);
  const extra = [
    showing?.usesLeft === undefined || showing.usesLeft === null || isSpent(showing) ? "" : powerUsesLeftWord(showing.usesLeft),
    (showing?.roundsLeft ?? 0) <= 0
      ? ""
      : showing?.roundsLeft === 1
        ? t("Usable again next round")
        : t("Usable again in {count} rounds", { count: formatNumber(showing?.roundsLeft ?? 0) }),
    showing?.refusal === undefined ? "" : t(showing.refusal),
  ].filter((line) => line !== "");
  return {
    title: t(entry.power.name),
    sub: price,
    text: t(entry.power.text),
    extra: extra.length === 0 ? undefined : extra.join("\n"),
    frame: <PowerBadge icon={entry.power.icon} price={entry.power.price} state={entry.power.price === undefined ? "passive" : showing?.refusal === undefined ? "usable" : "unusable"} />,
  };
}

/** A hero power's round badge with its price on a coin, with its name, price and full text a hover, a hold or
 * keyboard focus away. A tap still uses it where `onUse` is given. A passive power wears no coin and looks it. */
export function HeroPowerIcon({
  hero,
  size = "sm",
  px,
  showing,
  onUse,
  drag,
  spent,
  aiming,
  testId,
  children,
}: {
  hero: string;
  size?: "lg" | "sm";
  px?: number;
  showing?: { refusal?: string; usesLeft?: number | null; roundsLeft?: number };
  /** In the shop: what a tap asks for. Elsewhere the icon only inspects. */
  onUse?: () => void;
  drag?: string;
  spent?: boolean;
  aiming?: boolean;
  testId?: string;
  children?: ReactNode;
}): ReactElement | null {
  useLocale();
  const uid = useId();
  const entry = bgContent().heroes[hero];
  const key = useMemo(() => `bg-power-${hero}-${uid}`, [hero, uid]);
  const overlay = powerOverlay(entry, showing);
  const inspect = useIconInspect(overlay, key);
  if (entry === undefined || overlay === null) return null;
  const state = entry.power.price === undefined ? "passive" : showing?.refusal === undefined ? "usable" : "unusable";
  const style = px === undefined ? undefined : ({ width: px, height: px } as CSSProperties);
  const badge = <PowerBadge icon={entry.power.icon} price={entry.power.price} state={state} />;
  const label = powerWords(hero, showing);
  if (onUse !== undefined) {
    return (
      <>
        <button
          type="button"
          className="button-secondary bg-power"
          data-testid={testId ?? bgTestid.powerIcon(hero)}
          data-state={state}
          data-bg-drag={drag}
          data-spent={spent === true ? "true" : undefined}
          data-aiming={aiming === true ? "true" : undefined}
          aria-keyshortcuts={INSPECT_KEY_SHORTCUT}
          style={style}
          onClick={onUse}
          {...inspect.handlers}
          {...iconKeyHandlers(key, inspect.openSheet)}
        >
          <span className="bg-heard">{label}</span>
          {badge}
          {children}
        </button>
        {inspect.overlay}
      </>
    );
  }
  return (
    <>
      <span
        className="bg-powericon"
        data-testid={testId ?? bgTestid.powerIcon(hero)}
        data-size={size}
        data-state={state}
        role="img"
        tabIndex={0}
        aria-label={label}
        aria-keyshortcuts={INSPECT_KEY_SHORTCUT}
        style={style}
        onClick={(event) => {
          inspect.openSheet(event.currentTarget);
        }}
        {...inspect.handlers}
        {...iconKeyHandlers(key, inspect.openSheet)}
      >
        {badge}
        {children}
      </span>
      {inspect.overlay}
    </>
  );
}

/** The round badge: the pictogram ringed, with the price on a coin. Passive powers wear no coin. */
export function PowerBadge({ icon, price, state }: { icon: string; price?: number; state: "usable" | "unusable" | "passive" }): ReactElement {
  return (
    <span className="bg-power__badge" data-state={state} aria-hidden="true">
      <PowerArt icon={icon} />
      {price !== undefined && (
        <span className="bg-power__coin">
          <Coin amount={price} />
        </span>
      )}
    </span>
  );
}
