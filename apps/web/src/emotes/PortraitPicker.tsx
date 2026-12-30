// The deck builder's portrait picker (issue §8, R641): the owned portraits and the deck's own, in
// roster order (R1827000), after the account's favorite hero, which a deck with no hero of its own brings
// (R10040000). Preview lists MN03's twenty-four in that voice (R1343; a collected
// emote is previewed where it is picked, R10041001) and plays it through the
// board's own pieces, so a preview can't drift from a match. A pick is saved through the deck store (D5),
// which the server refuses for a portrait the account does not own.

import { useCallback, useEffect, useId, useRef, useState, type ReactElement } from "react";

import type { EmoteId, PortraitId } from "@jackioh/shared";
import { DEALT_EMOJI_EMOTE_IDS, PORTRAITS, VOICE_EMOTE_IDS } from "@jackioh/shared";

import { getAudioEngine } from "../audio/index.ts";
import { readerName } from "../cards/chinese.ts";
import { useCosmetics, useOwnsAccountCosmetic } from "../cards/cosmetics.ts";
import { useFavorites, wornFavorites } from "../collection/favorites.ts";
import { t } from "../i18n/i18n.ts";
import { BackLayer } from "../net/backLayers.ts";
import { wardrobePath } from "../net/navigate.ts";
import { readSession } from "../net/session.ts";
import { followInApp } from "../routes/nav.tsx";
import { EmojiArt, EMOJI_LABEL } from "./EmojiArt.tsx";
import { heroOfDeck, useFavoritePortrait } from "./favorite.ts";
import { useOfferedPortraits } from "./ownedPortraits.ts";
import { emoteShowInfo, playEmote } from "./play.ts";
import { PortraitArt } from "./PortraitArt.tsx";
import { portraitDefs } from "./portraits.ts";
import type { EmoteShow as EmoteShowState } from "./session.ts";
import { EmoteShow, VOICE_LABEL } from "./ui.tsx";

/** One portrait's tile: its oval art (R1332) and controls. */
function PortraitTile({
  portrait,
  selected,
  previewing,
  panelId,
  onPick,
  onPreview,
}: {
  portrait: PortraitId;
  selected: boolean;
  previewing: boolean;
  /** The picker's one preview panel, which this tile's Preview shows while `previewing`. */
  panelId: string;
  onPick: () => void;
  onPreview: () => void;
}): ReactElement {
  const { def } = portraitDefs()[portrait];
  const name = readerName(def);
  return (
    <div className="portrait-tile" data-portrait={portrait} data-selected={selected ? "true" : undefined}>
      <button
        type="button"
        className="portrait-pick"
        data-testid={`portrait-pick-${portrait}`}
        aria-pressed={selected}
        title={t("{name} — {flavour}", { name, flavour: t(PORTRAITS[portrait].flavour) })}
        onClick={onPick}
      >
        <PortraitArt portrait={portrait} still={!selected} />
        <span className="portrait-name">{name}</span>
      </button>
      <button
        type="button"
        className="portrait-preview-toggle"
        data-testid={`portrait-preview-${portrait}`}
        aria-expanded={previewing}
        aria-controls={previewing ? panelId : undefined}
        onClick={onPreview}
      >
        {t("Preview")}
      </button>
    </div>
  );
}

/** What a deck with no hero of its own brings: one of several favorites the server draws from (R10043000), the one, or none. */
function FavoriteWords({ favorite, name }: { favorite: PortraitId | null; name: string }): ReactElement {
  const picks = useCosmetics();
  const owns = useOwnsAccountCosmetic();
  const { lists } = useFavorites(readSession()?.accessToken ?? null);
  // A list not read yet says the one pick, as it was before.
  if (wornFavorites("portrait", lists ?? {}, picks, owns).length > 1) return <>{t("One of your favorites")}</>;
  return <>{favorite === null ? t("No hero picked ({name})", { name }) : t("Your favorite ({name})", { name })}</>;
}

/** `portrait` is the deck's own hero, null while it has none: it then brings the favorite, else `vanilla`. */
export function PortraitPicker({
  portrait: own,
  onPick,
}: {
  portrait: PortraitId | null;
  onPick: (portrait: PortraitId | null) => void;
}): ReactElement {
  const favorite = useFavoritePortrait();
  const portrait = heroOfDeck(own, favorite);
  const [open, setOpen] = useState(false);
  const [previewing, setPreviewing] = useState<PortraitId | null>(null);
  const [show, setShow] = useState<EmoteShowState | null>(null);
  const seq = useRef(0);
  const root = useRef<HTMLDivElement>(null);
  const toggle = useRef<HTMLButtonElement>(null);
  const menuId = useId();
  const panelId = useId();
  const offered = useOfferedPortraits(portrait);

  // Escape and Back (R2127000) give the focus back to the portrait button unless the player has put
  // it elsewhere on the page (#1569).
  const closeMenu = useCallback((): void => {
    setOpen(false);
    const focused = document.activeElement;
    if (focused === null || focused === document.body || root.current?.contains(focused) === true) {
      toggle.current?.focus({ preventScroll: true });
    }
  }, []);

  // Outside press and Escape close it like the match's emote menu (issue §2); an outside press leaves
  // the focus where the press put it.
  useEffect(() => {
    if (!open) return undefined;
    const onPointerDown = (event: PointerEvent): void => {
      if (root.current !== null && !root.current.contains(event.target as Node)) setOpen(false);
    };
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.key !== "Escape") return;
      closeMenu();
    };
    window.addEventListener("pointerdown", onPointerDown, true);
    window.addEventListener("keydown", onKeyDown, true);
    return () => {
      window.removeEventListener("pointerdown", onPointerDown, true);
      window.removeEventListener("keydown", onKeyDown, true);
    };
  }, [open, closeMenu]);

  // A preview's show expires on its own span, as on the board (a one-shot here).
  useEffect(() => {
    if (show === null) return undefined;
    const key = show.key;
    const holdMs = Math.max(0, show.until - Date.now());
    const timer = window.setTimeout(() => {
      setShow((current) => (current?.key === key ? null : current));
    }, holdMs);
    return () => window.clearTimeout(timer);
  }, [show]);

  const preview = useCallback((emote: EmoteId, forPortrait: PortraitId) => {
    seq.current += 1;
    const info = emoteShowInfo(forPortrait, emote);
    setShow({ key: seq.current, emote, text: info.text, until: Date.now() + info.holdMs });
    playEmote(getAudioEngine(), forPortrait, emote);
  }, []);

  const pick = (next: PortraitId | null): void => {
    // Issue #6601: the deck's own already, so close without a pick: no Undo step and no save.
    if (next === own) {
      closeMenu();
      return;
    }
    onPick(next);
    setOpen(false);
    // The tile goes with the menu, so the focus goes back to the portrait button (#1569).
    toggle.current?.focus({ preventScroll: true });
  };

  const { def } = portraitDefs()[portrait];
  const favoriteName = readerName(portraitDefs()[heroOfDeck(null, favorite)].def);
  return (
    <div className="portrait-picker" ref={root} data-testid="portrait-picker">
      <button
        ref={toggle}
        type="button"
        className="portrait-current"
        data-testid="portrait-current"
        aria-expanded={open}
        aria-controls={open ? menuId : undefined}
        aria-haspopup="dialog"
        title={t("Hero portrait: {name}", { name: readerName(def) })}
        onClick={() => {
          setOpen((was) => !was);
        }}
      >
        <PortraitArt portrait={portrait} />
        <span className="portrait-current-label">{t("Portrait")}</span>
      </button>

      {open ? (
        <div className="portrait-menu" id={menuId} role="dialog" aria-label={t("Choose a hero portrait")}>
          <BackLayer onClose={closeMenu} />
          <button
            type="button"
            className="portrait-favorite"
            data-testid="portrait-pick-favorite"
            aria-pressed={own === null}
            onClick={() => {
              pick(null);
            }}
          >
            <FavoriteWords favorite={favorite} name={favoriteName} />
          </button>
          <a
            className="portrait-wardrobe"
            href={wardrobePath("portrait")}
            data-testid="portrait-wardrobe"
            onClick={followInApp(wardrobePath("portrait"))}
          >
            {t("Choose your favorites in the wardrobe")}
          </a>
          <div className="portrait-grid" role="listbox" aria-label={t("Portraits")}>
            {offered.map((id) => (
              <PortraitTile
                key={id}
                portrait={id}
                selected={id === own}
                previewing={previewing === id}
                panelId={panelId}
                onPick={() => {
                  pick(id);
                }}
                onPreview={() => {
                  setPreviewing((was) => (was === id ? null : id));
                }}
              />
            ))}
          </div>

          {previewing === null ? null : (
            <div className="portrait-preview" id={panelId} data-testid="portrait-preview-panel">
              <span className="portrait-preview-show">
                {show === null ? null : <EmoteShow key={show.key} show={show} />}
              </span>
              <div className="portrait-preview-lines" role="group" aria-label={t("{name}'s emotes", { name: readerName(portraitDefs()[previewing].def) })}>
                {VOICE_EMOTE_IDS.map((emote) => (
                  <button
                    key={emote}
                    type="button"
                    className="emote-item emote-voice"
                    data-testid={`emote-preview-${emote}`}
                    onClick={() => {
                      preview(emote, previewing);
                    }}
                  >
                    {t(VOICE_LABEL[emote])}
                  </button>
                ))}
              </div>
              <div className="portrait-preview-emojis" role="group" aria-label={t("Emoji")}>
                {DEALT_EMOJI_EMOTE_IDS.map((emote) => (
                  <button
                    key={emote}
                    type="button"
                    className="emote-item emote-emoji-pick"
                    data-testid={`emote-preview-${emote}`}
                    title={t(EMOJI_LABEL[emote])}
                    aria-label={t(EMOJI_LABEL[emote])}
                    onClick={() => {
                      preview(emote, previewing);
                    }}
                  >
                    <EmojiArt emoji={emote} />
                  </button>
                ))}
              </div>
            </div>
          )}
        </div>
      ) : null}
    </div>
  );
}
