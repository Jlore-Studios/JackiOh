// The emote UI (issue §2, §5): your hand's menu (R1343, R10041000), also `inline` in `HeroInspect.tsx` (R1449,
// R1330), the opponent's "Mute emotes" menu, and a hero's bubble/sticker. All cosmetic (R643).

import { useEffect, useLayoutEffect, useRef, useState, type ReactElement, type RefObject } from "react";

import type { EmojiEmoteId, EmoteId, VoiceEmoteId } from "@jackioh/shared";
import { isCollectedEmote, isVoiceEmote, type EmoteGate } from "@jackioh/shared";

import { useVisibleNow } from "../game/visibleNow.ts";
import { DEFAULT_LOCALE, getLocale, t } from "../i18n/i18n.ts";
import { BackLayer } from "../net/backLayers.ts";
import { chaseRarityOf } from "./collected.ts";
import { EmojiArt, EMOJI_LABEL } from "./EmojiArt.tsx";
import { CHASE_BURST_RAYS, EMOTE_MENU_EDGE_PX, EMOTE_MENU_TICK_MS } from "./config.ts";
import type { EmoteShow as EmoteShowState } from "./session.ts";
import "./emotes.css";

export const VOICE_LABEL: Record<VoiceEmoteId, string> = {
  greetings: "Greetings",
  wellPlayed: "Well played",
  oops: "Oops",
  thanks: "Thanks",
  threaten: "Threaten",
};

/** The voice buttons' arc: an item `d` from the middle dips `ARC_CURVE_PX × d²` (`--emote-arc-drop`). */
const ARC_CURVE_PX = 3.5;

export function arcDrop(index: number, count: number): number {
  const fromMiddle = index - (count - 1) / 2;
  return Math.round(ARC_CURVE_PX * fromMiddle * fromMiddle);
}

/**
 * Closes on an outside press, Escape or a drag beginning elsewhere. A press on the menu's own portrait is
 * not outside (R1449): its click toggles the menu, so closing on its pointerdown would reopen it. Back
 * closes it too (R2127000) through a `BackLayer`, which closes only on Back, so a tap never fires both closes;
 * `inline` mounts none, since the inspect view is the layer.
 */
function useMenuLifetime(open: boolean, onClose: () => void, menu: RefObject<HTMLDivElement | null>): void {
  useEffect(() => {
    if (!open) return undefined;
    const onPointerDown = (event: PointerEvent): void => {
      const target = event.target as Element | null;
      const inside = target?.closest?.("[data-emote-menu]");
      if (inside !== null && inside !== undefined) return;
      const portrait = menu.current?.parentElement;
      if (target instanceof Node && portrait?.contains(target) === true) return;
      onClose();
    };
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("pointerdown", onPointerDown, true);
    window.addEventListener("keydown", onKeyDown, true);
    return () => {
      window.removeEventListener("pointerdown", onPointerDown, true);
      window.removeEventListener("keydown", onKeyDown, true);
    };
  }, [open, onClose, menu]);
}

/** The slide that keeps a centered menu `margin` px inside the viewport (#219). */
export function menuShift(rect: { left: number; right: number }, viewportWidth: number, margin: number): number {
  if (rect.left < margin) return margin - rect.left;
  if (rect.right > viewportWidth - margin) return Math.max(viewportWidth - margin - rect.right, margin - rect.left);
  return 0;
}

/**
 * Keeps an open menu on the screen (#219) in a layout effect, so it never paints off. The measure first puts
 * the shift back to 0, or a StrictMode replay would take the slid menu for centered and write 0 back (the rect
 * carries the transform).
 */
function useKeepOnScreen(ref: RefObject<HTMLDivElement | null>, enabled: boolean): void {
  useLayoutEffect(() => {
    if (!enabled) return;
    const menu = ref.current;
    if (menu === null) return;
    menu.style.setProperty("--emote-menu-shift", "0px");
    const rect = menu.getBoundingClientRect();
    const viewportWidth = document.documentElement.clientWidth;
    // No layout (jsdom, or a hidden board): nothing to measure, so the menu stays centered.
    if (rect.width === 0 || viewportWidth === 0) {
      menu.style.removeProperty("--emote-menu-shift");
      return;
    }
    menu.style.setProperty("--emote-menu-shift", `${menuShift(rect, viewportWidth, EMOTE_MENU_EDGE_PX)}px`);
  }, [ref, enabled]);
}

/**
 * Your portrait's menu (R1343). While `gate` is limited the items grey, carry the wait and report nothing
 * (R643); re-polled every EMOTE_MENU_TICK_MS, and a hidden tab's tick draws nothing (R3205000).
 */
export function EmoteMenu({
  side,
  hand,
  gate,
  onPick,
  onClose,
  inline = false,
  disabled = false,
}: {
  side: "you" | "opponent";
  /** The seat's hand, picked (R10041000) or dealt (R1341): the menu shows these and nothing else. */
  hand: readonly EmoteId[];
  gate: () => EmoteGate;
  onPick: (emote: EmoteId) => void;
  onClose: () => void;
  /** In the hero's inspect view (R1330), which owns its lifetime and placement. */
  inline?: boolean;
  /** R7097000: sending is not possible now (the match socket is down): every item greys and a press reports nothing. */
  disabled?: boolean;
}): ReactElement {
  const menuRef = useRef<HTMLDivElement>(null);
  useMenuLifetime(!inline, onClose, menuRef);
  useKeepOnScreen(menuRef, !inline);
  // R3205000: showing the tab draws the caught-up wait at once.
  useVisibleNow(EMOTE_MENU_TICK_MS);
  const state = gate();
  const waitS = state.ok === false ? Math.ceil(state.retryAfterMs / 1000) : 0;
  const limited = state.ok === false;
  const voices = hand.filter((emote): emote is VoiceEmoteId => isVoiceEmote(emote));
  const emoji = hand.filter((emote): emote is EmojiEmoteId => !isVoiceEmote(emote));

  const pick = (emote: EmoteId) => () => {
    if (disabled || gate().ok === false) return;
    onPick(emote);
    onClose();
  };

  return (
    <div
      ref={menuRef}
      className={`emote-menu emote-menu-${side}${inline ? " emote-menu--inline" : ""}`}
      data-emote-menu="true"
      data-testid="emote-menu"
      data-offline={disabled ? "true" : undefined}
      role="menu"
      aria-label={t("Emotes")}
      onPointerDown={(event) => event.stopPropagation()}
      // A click reaching .hero's onClick would reopen the menu the pick just closed (issue §2).
      onClick={(event) => event.stopPropagation()}
    >
      {inline ? null : <BackLayer onClose={onClose} />}
      <div className="emote-voice-arc" role="none">
        {voices.map((emote, index) => (
          <button
            key={emote}
            type="button"
            role="menuitem"
            className="emote-item emote-voice"
            data-testid={`emote-${emote}`}
            data-limited={limited ? "true" : undefined}
            disabled={limited || disabled}
            style={{ "--emote-arc-drop": `${arcDrop(index, voices.length)}px` } as React.CSSProperties}
            onClick={pick(emote)}
          >
            {t(VOICE_LABEL[emote])}
            {limited && waitS > 0 ? <span className="emote-wait">{waitS}</span> : null}
          </button>
        ))}
      </div>
      <div className="emote-emoji-row" role="none">
        {emoji.map((emote) => (
          <button
            key={emote}
            type="button"
            role="menuitem"
            className="emote-item emote-emoji-pick"
            data-testid={`emote-${emote}`}
            data-limited={limited ? "true" : undefined}
            disabled={limited || disabled}
            title={t(EMOJI_LABEL[emote])}
            aria-label={t(EMOJI_LABEL[emote])}
            onClick={pick(emote)}
          >
            <EmojiArt emoji={emote} />
            {limited && waitS > 0 ? <span className="emote-wait">{waitS}</span> : null}
          </button>
        ))}
      </div>
    </div>
  );
}

/** The opponent's "Mute emotes" menu (issue §5); already muted, it does nothing. */
export function MuteMenu({
  muted,
  onMute,
  onClose,
  inline = false,
}: {
  muted: boolean;
  onMute: () => void;
  onClose: () => void;
  /** As `EmoteMenu`'s `inline` (R1330). */
  inline?: boolean;
}): ReactElement {
  const menuRef = useRef<HTMLDivElement>(null);
  useMenuLifetime(!inline, onClose, menuRef);
  useKeepOnScreen(menuRef, !inline);
  return (
    <div
      ref={menuRef}
      className={`emote-menu emote-menu-mute${inline ? " emote-menu--inline" : ""}`}
      data-emote-menu="true"
      data-testid="emote-mute-menu"
      role="menu"
      aria-label={t("Opponent emotes")}
      onPointerDown={(event) => event.stopPropagation()}
      // Same bubbling guard as the emote menu: a click that reached the hero would reopen it.
      onClick={(event) => event.stopPropagation()}
    >
      {inline ? null : <BackLayer onClose={onClose} />}
      <button
        type="button"
        role="menuitem"
        className="emote-item emote-mute"
        data-testid="emote-mute"
        disabled={muted}
        onClick={() => {
          onMute();
          onClose();
        }}
      >
        {muted ? t("Emotes muted") : t("Mute emotes")}
      </button>
    </div>
  );
}

/**
 * The voice line as it was recorded, for an English reader; for a reader of any other language the line's
 * label in their words (#711), since the recording itself stays English.
 */
function bubbleText(show: EmoteShowState): string | null {
  if (show.text === null || getLocale() === DEFAULT_LOCALE || !isVoiceEmote(show.emote)) return show.text;
  return t(VOICE_LABEL[show.emote]);
}

/** R10041003: the rays that burst behind a Legendary or Mythic sticker (collected.css). */
function ChaseBurst(): ReactElement {
  return (
    <span className="emote-burst" aria-hidden="true">
      <svg viewBox="0 0 48 48">
        {Array.from({ length: CHASE_BURST_RAYS }, (_, at) => (
          <path key={at} d="M24 -2 l2.6 15 h-5.2 z" fill="var(--pal-gold-300)" transform={`rotate(${String((at * 360) / CHASE_BURST_RAYS)} 24 24)`} />
        ))}
      </svg>
    </span>
  );
}

/** A voice line's bubble or an emoji's sticker (issue §4), lasting as long as the show via `--emote-hold`. */
export function EmoteShow({ show }: { show: EmoteShowState }): ReactElement {
  const isVoice = isVoiceEmote(show.emote);
  const chase = isCollectedEmote(show.emote) ? chaseRarityOf(show.emote) : null;
  // Read once: every caller keys this by `show.key`, so a new show mounts afresh.
  const [holdMs] = useState(() => Math.max(0, show.until - Date.now()));
  return (
    <span
      className={isVoice ? "emote-show emote-bubble" : "emote-show emote-sticker"}
      data-testid="emote-bubble"
      data-emoji={isVoice ? undefined : show.emote}
      data-rarity={chase ?? undefined}
      style={{ "--emote-hold": `${holdMs}ms` } as React.CSSProperties}
      role={isVoice ? "status" : undefined}
    >
      {isVoice ? (
        bubbleText(show)
      ) : (
        <>
          {chase === null ? null : <ChaseBurst />}
          <EmojiArt emoji={show.emote as EmojiEmoteId} />
        </>
      )}
    </span>
  );
}
