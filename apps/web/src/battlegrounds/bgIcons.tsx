// Every Battlegrounds augment and hero power has an icon of its own (#9963): one pictogram per `icon`
// key of `augments.json` and `heroes.json`, drawn on the 16-grid the game's icons use. An augment's frame
// shows its tier by shape as well as color (Silver a rounded square, Gold a hexagon, Prismatic a diamond),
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
import { bgContent } from "./content.ts";
import { bgTestid } from "./testids.ts";

/** One pictogram's strokes, on the 16-grid; the caller frames and scales it. */
export function Pictogram({ icon }: { icon: string }): ReactElement {
  switch (icon) {
    case "coins":
      return (
        <>
          <ellipse cx="8" cy="4.6" rx="5" ry="2.4" />
          <path d="M3 4.6v6.8c0 1.3 2.2 2.4 5 2.4s5-1.1 5-2.4V4.6" />
          <path d="M3 8c0 1.3 2.2 2.4 5 2.4s5-1.1 5-2.4" />
        </>
      );
    case "trap-shield":
      return (
        <>
          <path d="M8 1.8l4.8 1.7v3.7c0 3-2.1 5-4.8 6-2.7-1-4.8-3-4.8-6V3.5z" />
          <path d="M5.8 7.2l1 1 1.2-1.2 1.2 1.2 1-1" />
        </>
      );
    case "refresh":
      return (
        <>
          <path d="M13.2 8A5.2 5.2 0 1 1 8 2.8c1.7 0 3.2.8 4.1 2" />
          <path d="M12.6 1.6v3.2h-3.2" />
        </>
      );
    case "shelf":
      return (
        <>
          <path d="M3 2.8v10.4M13 2.8v10.4M3 6h10M3 10.2h10" />
        </>
      );
    case "dumbbell":
      return (
        <>
          <path d="M2.5 8h11M4.5 5.2v5.6M11.5 5.2v5.6M6.8 6.6v2.8M9.2 6.6v2.8" />
        </>
      );
    case "scale":
      return (
        <>
          <path d="M8 2.5v11M5.5 13.5h5M4 4.5h8" />
          <path d="M4 4.5L2.8 8.2a1.4 1.4 0 0 0 2.4 0zM12 4.5l-1.2 3.7a1.4 1.4 0 0 0 2.4 0z" />
        </>
      );
    case "parcel":
      return (
        <>
          <path d="M2.5 5.6L8 2.5l5.5 3.1v4.9L8 13.6 2.5 10.5z" />
          <path d="M2.5 5.6L8 8.7l5.5-3.1M8 8.7v4.9" />
        </>
      );
    case "tear":
      return <path d="M8 2.2S3.8 7 3.8 10a4.2 4.2 0 0 0 8.4 0c0-3-4.2-7.8-4.2-7.8z" />;
    case "jar":
      return (
        <>
          <path d="M4.8 2.8h6.4M5.2 2.8v2.4h5.6V2.8" />
          <path d="M5 5.2h6v6a1.6 1.6 0 0 1-1.6 1.6H6.6A1.6 1.6 0 0 1 5 11.2z" />
        </>
      );
    case "mask":
      return (
        <>
          <path d="M2.8 5C4.8 3.8 11.2 3.8 13.2 5c0 3.8-2.2 6.4-5.2 6.4s-5.2-2.6-5.2-6.4z" />
          <path d="M5.6 7.4h.01M10.4 7.4h.01M6.2 9.6c1.2.9 2.4.9 3.6 0" />
        </>
      );
    case "tag":
      return (
        <>
          <path d="M2.5 2.5h4.2L13.5 9.3l-4.2 4.2-6.8-6.8z" />
          <path d="M6 6h.01" />
        </>
      );
    case "dice":
      return (
        <>
          <rect x="3" y="3" width="10" height="10" rx="2" />
          <path d="M6.2 6.2h.01M9.8 9.8h.01M9.8 6.2h.01M6.2 9.8h.01" />
        </>
      );
    case "skull":
      return (
        <>
          <path d="M5.2 8.3a2.8 2.8 0 1 1 5.6 0c0 1-.4 1.7-.9 2.1v1.6H6.1v-1.6c-.5-.4-.9-1.1-.9-2.1z" />
          <path d="M6.7 8h.01M9.3 8h.01M7 12v1M9 12v1" />
        </>
      );
    case "recycle":
      return (
        <>
          <path d="M5.5 4.5L8 3l2.5 1.5M8 3v.01" />
          <path d="M11.5 7.5L13 10l-2.5.5M13 10l.01-.01" />
          <path d="M6 12.5H3.5L5 11M3.5 12.5l.01-.01" />
        </>
      );
    case "flame":
      return <path d="M8 13.5a3.8 3.8 0 0 1-3.8-3.8c0-1.8 1.2-3.1 2.1-4 .3.9.9 1.6 1.7 2-.2-1.7.4-3.4 1.6-4.7 1.2 1.7 2.2 3.2 2.2 4.7a3.8 3.8 0 0 1-3.8 5.8z" />;
    case "coin-hand":
      return (
        <>
          <path d="M2.5 11.5V6h11v5.5" />
          <path d="M2.5 6.5L8 10l5.5-3.5" />
          <circle cx="11" cy="11" r="2.2" />
        </>
      );
    case "hook":
      return <path d="M9.5 2.5v5.2a3.2 3.2 0 1 1-6.4 0" />;
    case "sparkle":
      return <path d="M8 1.5C8 5.2 5.2 8 1.5 8c3.7 0 6.5 2.8 6.5 6.5 0-3.7 2.8-6.5 6.5-6.5-3.7 0-6.5-2.8-6.5-6.5z" />;
    case "door":
      return (
        <>
          <path d="M4.5 2.5h7v11h-7z" />
          <path d="M9.2 8h.01" />
        </>
      );
    case "nest":
      return (
        <>
          <path d="M2.8 9.5c0 2.6 2.3 4.2 5.2 4.2s5.2-1.6 5.2-4.2" />
          <path d="M4 9.5c1.2 1 2.5 1.4 4 1.4s2.8-.4 4-1.4" />
          <ellipse cx="8" cy="7" rx="1.6" ry="2" />
        </>
      );
    case "horns":
      return (
        <>
          <path d="M3.5 13.5V8.2L2 3.2l2.6 2.6M12.5 13.5V8.2l1.5-5-2.6 2.6" />
          <path d="M3.5 13.5h9" />
        </>
      );
    case "closed-sign":
      return (
        <>
          <path d="M4 1.5h8M5.5 1.5V4M10.5 1.5V4" />
          <rect x="3.5" y="4" width="9" height="7" rx="1" />
          <path d="M6 7.5h4" />
        </>
      );
    case "star":
      return <path d="M8 1.8l1.9 3.8 4.1.6-3 2.9.7 4.1L8 11.3l-3.7 1.9.7-4.1-3-2.9 4.1-.6z" />;
    case "swords":
      return (
        <>
          <path d="M3.5 3.5l6 6M12.5 3.5l-6 6" />
          <path d="M8.3 10.7l2.4-2.4M7.7 10.7l-2.4-2.4" />
        </>
      );
    case "wall":
      return (
        <>
          <rect x="2.5" y="5.5" width="11" height="5.5" rx=".8" />
          <path d="M2.5 8.2h11M6 5.5v2.7M10 5.5v2.7M4.2 8.2V11M8 8.2V11M11.8 8.2V11" />
        </>
      );
    case "badge":
      return (
        <>
          <circle cx="8" cy="6" r="2.8" />
          <path d="M6.2 8.2L4.8 13l2-1.4L8 13l1.2-1.4 2 1.4-1.4-4.8" />
        </>
      );
    case "candle":
      return (
        <>
          <path d="M6.5 8h3V13.5h-3z" />
          <path d="M8 8V6.8" />
          <path d="M8 1.8c-1 1.4-1.6 2.4-1.6 3.4a1.6 1.6 0 0 0 3.2 0c0-1-.6-2-1.6-3.4z" />
        </>
      );
    case "arrow-double":
      return <path d="M3.5 3.5L8 8l-4.5 4.5M8 3.5l4.5 4.5L8 12.5" />;
    case "bubble":
      return (
        <>
          <circle cx="8" cy="8" r="5.2" />
          <circle cx="8" cy="8" r="1.2" />
        </>
      );
    case "flags":
      return (
        <>
          <path d="M4.5 2.5v11M4.5 3.2h4.3L8 4.8l.8 1.6H4.5M11.5 5.5v8M11.5 6.2h3.2l-.6 1.2.6 1.2h-3.2" />
        </>
      );
    case "snare":
      return (
        <>
          <path d="M8 1.5v2.5" />
          <circle cx="8" cy="8" r="3.2" />
          <path d="M8 11.2v3.3" />
        </>
      );
    case "lane":
      return (
        <>
          <path d="M3 3v10M8 3v10M13 3v10" />
          <path d="M6.5 6.5h3v3h-3z" />
        </>
      );
    case "phoenix":
      return (
        <>
          <path d="M3 12.5c2.5.5 5-.5 6-2.5l4-4.5c-.5 2.5-2 4.5-4 5.5.5 1-.5 2-2 2.2-1.4.2-2.8 0-4-.7z" />
          <path d="M10.5 6h.01" />
        </>
      );
    case "globe":
      return (
        <>
          <circle cx="8" cy="8" r="5.5" />
          <path d="M2.5 8h11" />
          <path d="M8 2.5c-3.8 3.6-3.8 7.4 0 11 3.8-3.6 3.8-7.4 0-11z" />
        </>
      );
    case "bunk":
      return (
        <>
          <path d="M3.5 2.5v11M12.5 2.5v11M3.5 5.5h9M3.5 10h9" />
          <path d="M5 4v1.5h2.5M5 8.5V10h2.5" />
        </>
      );
    case "bell":
      return (
        <>
          <path d="M8 2.2a4.2 4.2 0 0 1 4.2 4.2c0 1.9.5 2.9 1 3.6H2.8c.5-.7 1-1.7 1-3.6A4.2 4.2 0 0 1 8 2.2z" />
          <path d="M6.6 12.4a1.5 1.5 0 0 0 2.8 0" />
        </>
      );
    case "flip":
      return (
        <>
          <circle cx="8" cy="8" r="2.8" />
          <path d="M2.5 4.8c1.6-1 2.8-1 4.2-.2M2.5 11.2c1.6 1 2.8 1 4.2.2M13.5 4.8c-1.6-1-2.8-1-4.2-.2M13.5 11.2c-1.6 1-2.8 1-4.2.2" />
        </>
      );
    case "bulwark":
      return (
        <>
          <path d="M8 1.5l4.5 1.6v3.6c0 2.9-2 4.9-4.5 5.8-2.5-.9-4.5-2.9-4.5-5.8V3.1z" />
          <path d="M5 6.3h6" />
          <circle cx="8" cy="8.4" r="1" />
        </>
      );
    case "copy":
      return (
        <>
          <rect x="5.5" y="5.5" width="7" height="7" rx="1" />
          <path d="M5.5 5.5V4a1 1 0 0 1 1-1h7a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1h-1" />
        </>
      );
    case "calendar":
      return (
        <>
          <rect x="3" y="4" width="10" height="9.5" rx="1" />
          <path d="M3 7h10M6 2.3v2.5M10 2.3v2.5" />
        </>
      );
    case "stairs-up":
      return (
        <>
          <path d="M2.5 13.5v-2.8h3V7.9h3V5.1h3V2.5" />
          <path d="M9.5 2.5h2v2" />
        </>
      );
    case "paw":
      return (
        <>
          <ellipse cx="8" cy="10.2" rx="2.4" ry="1.9" />
          <circle cx="4.6" cy="6.6" r=".95" />
          <circle cx="8" cy="5.6" r=".95" />
          <circle cx="11.4" cy="6.6" r=".95" />
        </>
      );
    case "mousetrap":
      return (
        <>
          <rect x="2.5" y="10.5" width="11" height="2.6" rx=".6" />
          <path d="M4.5 10.5L9 4.8" />
          <path d="M9 4.8l.4 2.4" />
          <circle cx="11.5" cy="8" r=".9" />
        </>
      );
    case "lamp":
      return (
        <>
          <path d="M3.5 10a4.5 4.5 0 0 0 9 0z" />
          <path d="M12.5 10l2-1.5M7 13.5h4" />
          <path d="M8 6.5c-.8-1-1.2-1.8-1.2-2.6a1.2 1.2 0 0 1 2.4 0c0 .8-.4 1.6-1.2 2.6z" />
        </>
      );
    case "letters":
      return (
        <>
          <rect x="2" y="5.5" width="5" height="5" rx="1" />
          <rect x="9" y="5.5" width="5" height="5" rx="1" />
          <path d="M3.6 8h1.8M10.6 8h1.8" />
        </>
      );
    case "eraser":
      return (
        <>
          <path d="M3.5 12.5l5-5 4 4-3.5 3.5h-5.5z" />
          <path d="M8.5 7.5l1.5-1.5 4 4-1.5 1.5" />
        </>
      );
    case "bolt":
      return <path d="M9 1.5L3.8 9H8l-1 5.5L12.2 7H8z" />;
    case "burst":
      return <path d="M8 1.5l1.1 2.9 2.9-1.2-1.2 2.9L14 7.2l-3.2 1.1 1.2 2.9-2.9-1.2L8 13l-1.1-3-2.9 1.2 1.2-2.9L2 7.2l3.2-1.1-1.2-2.9 2.9 1.2z" />;
    case "swap":
      return <path d="M2.5 5.5h8.5L9 3.5M13.5 10.5H5l2 2" />;
    case "potion":
      return (
        <>
          <path d="M6.8 2.5h2.4M7.4 2.5v3.4L4 11.3a1 1 0 0 0 .9 1.5h6.2a1 1 0 0 0 .9-1.5L8.6 5.9V2.5" />
          <path d="M5.4 10h5.2" />
        </>
      );
    case "ship":
      return (
        <>
          <path d="M8 1.5c1.4 1.9 2 4.3 2 6.8l1.8 3.2-3.8-.9-3.8.9L6 8.3c0-2.5.6-4.9 2-6.8z" />
          <circle cx="8" cy="7" r="1" />
        </>
      );
    case "egg":
      return (
        <>
          <path d="M8 2c2.6 0 4.2 3.2 4.2 6a4.2 4.2 0 0 1-8.4 0c0-2.8 1.6-6 4.2-6z" />
          <path d="M5.6 8.2l1.2.9 1.4-1.3 1.4 1.3 1-.9" />
        </>
      );
    default:
      return <path d="M8 2.5v11M2.5 8h11" />;
  }
}

/** An augment tier in words, for the pick, the dialog and the screen reader's icon label. */
export function augmentTierWord(tier: BgAugmentTier): string {
  if (tier === "silver") return t("Silver");
  return tier === "gold" ? t("Gold") : t("Prismatic");
}

/** What a combat perk's firing lights: the held augment whose passive grants it. Each combat perk type has
 * one granter (fights.rs builds warbands from these passives), so the perk names the augment. */
export function augmentForPerk(perk: WarbandPerk): string | null {
  const want = JSON.stringify(perk);
  for (const augment of Object.values(bgContent().augments)) {
    for (const passive of augment.passives ?? []) {
      if (passive.type === "perk" && JSON.stringify(passive.perk) === want) return augment.id;
    }
  }
  return null;
}

type IconOverlay = {
  title: string;
  sub: string;
  text: string;
  extra?: string;
  glyph: string;
  frame: ReactElement;
};

function overlayTitle(props: IconOverlay): string {
  return props.title;
}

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
      <div className="bg-iconsheet" data-testid={bgTestid.iconSheet} role="dialog" aria-modal="true" aria-label={overlayTitle(overlay)}>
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
export function AugmentIcon({ id, size = "sm", lit = false, px }: { id: string; size?: "lg" | "sm"; lit?: boolean; px?: number }): ReactElement | null {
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
          text: t(augment.text),
          glyph: augment.icon,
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
        {...inspect.handlers}
        {...iconKeyHandlers(key, inspect.openSheet)}
      >
        <AugmentFrame icon={augment.icon} tier={augment.tier} />
      </span>
      {inspect.overlay}
    </>
  );
}

/** The tier's frame around the pictogram: a rounded square for Silver, a hexagon for Gold, a diamond for
 * Prismatic, each in its color as well as its shape. */
export function AugmentFrame({ icon, tier }: { icon: string; tier: "silver" | "gold" | "prismatic" }): ReactElement {
  const frame =
    tier === "silver" ? (
      <rect x="1.2" y="1.2" width="13.6" height="13.6" rx="3.5" className="bg-augicon__frame" />
    ) : tier === "gold" ? (
      <path d="M8 1.2l5.1 3v6.1l-5.1 3-5.1-3V4.2z" className="bg-augicon__frame" />
    ) : (
      <path d="M8 1.2l6 6.8-6 6.8-6-6.8z" className="bg-augicon__frame" />
    );
  return (
    <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" focusable="false" className="bg-augicon__svg">
      {frame}
      <g transform="translate(3.6 3.6) scale(0.55)">
        <Pictogram icon={icon} />
      </g>
    </svg>
  );
}

/** What the viewer hears and reads of their hero power: its price in words, and, in the shop, whether it can
 * be used now and what is left of it. */
export function powerWords(heroId: string, showing?: { refusal?: string; usesLeft?: number | null; roundsLeft?: number }): string {
  const entry = bgContent().heroes[heroId];
  if (entry === undefined) return heroId;
  const price = entry.power.price === undefined ? t("Passive") : t("{amount} gold", { amount: formatNumber(entry.power.price) });
  const parts = [t(entry.power.name), price];
  if (showing?.refusal !== undefined) parts.push(t(showing.refusal));
  if (showing?.usesLeft !== undefined && showing.usesLeft !== null) {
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

/** The overlay a hero power icon inspects to: its name, price, text and what is left of it. */
function powerOverlay(
  entry: BgHero | undefined,
  showing: { refusal?: string; usesLeft?: number | null; roundsLeft?: number } | undefined,
): IconOverlay | null {
  if (entry === undefined) return null;
  const price = entry.power.price === undefined ? t("Passive") : t("{amount} gold", { amount: formatNumber(entry.power.price) });
  const extra = [
    showing?.usesLeft === undefined || showing.usesLeft === null ? "" : powerUsesLeftWord(showing.usesLeft),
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
    extra: extra.length === 0 ? undefined : extra.join(" "),
    glyph: entry.power.icon,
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
          className="button-secondary bg-powerbtn"
          data-testid={testId ?? bgTestid.powerIcon(hero)}
          data-size={size}
          data-state={state}
          data-bg-drag={drag}
          data-spent={spent === true ? "true" : undefined}
          aria-label={label}
          aria-keyshortcuts={INSPECT_KEY_SHORTCUT}
          style={style}
          onClick={onUse}
          {...inspect.handlers}
          {...iconKeyHandlers(key, inspect.openSheet)}
        >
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
        className="bg-power"
        data-testid={testId ?? bgTestid.powerIcon(hero)}
        data-size={size}
        data-state={state}
        role="img"
        tabIndex={0}
        aria-label={label}
        aria-keyshortcuts={INSPECT_KEY_SHORTCUT}
        style={style}
        {...inspect.handlers}
        {...iconKeyHandlers(key, inspect.openSheet)}
      >
        {badge}
      </span>
      {inspect.overlay}
    </>
  );
}

/** The round badge: the pictogram ringed, with the price on a coin. Passive powers wear no coin. */
export function PowerBadge({ icon, price, state }: { icon: string; price?: number; state: "usable" | "unusable" | "passive" }): ReactElement {
  return (
    <span className="bg-power__badge" data-state={state} aria-hidden="true">
      <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" focusable="false" className="bg-power__svg">
        <circle cx="8" cy="8" r="6.8" className="bg-power__ring" />
        <g transform="translate(3.9 3.9) scale(0.51)">
          <Pictogram icon={icon} />
        </g>
      </svg>
      {price !== undefined && <span className="bg-power__coin">{formatNumber(price)}</span>}
    </span>
  );
}
