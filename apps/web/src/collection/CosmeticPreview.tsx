// R10042003: how a cosmetic is looked at before it is owned: a hero with its entrance and its five voice lines, an emote
// that plays with its sound, a picture in the frame the account wears (or a frame round its picture), and any other as
// its look. The Collection's heroes (R10040002) and emotes (R10041002) and the Shop's offers draw these parts, and the
// pack's reveal (economy/GrantReveal.tsx) the hero and the sticker. This decides nothing (CLAUDE.md rule 7).

import { useEffect, useRef, useState, type ReactElement } from "react";

import { DEFAULT_PORTRAIT, PORTRAITS, VOICE_EMOTE_IDS, type EmojiEmoteId, type PortraitId, type VoiceEmoteId } from "@jackioh/shared";

import { getAudioEngine } from "../audio/index.ts";
import { useSoundTables } from "../audio/soundTablesLoader.ts";
import { emoteOfCosmetic } from "../emotes/collected.ts";
import { HERO_ENTRANCE_PREVIEW_MS } from "../emotes/config.ts";
import { EmojiArt } from "../emotes/EmojiArt.tsx";
import { HeroDressing } from "../emotes/heroes/HeroDressing.tsx";
import { HeroEntrance, useEntrancesPlay } from "../emotes/heroes/HeroEntrance.tsx";
import { hasEntrance } from "../emotes/heroes/index.ts";
import { emoteShowInfo, playEmote } from "../emotes/play.ts";
import { portraitOfCosmetic } from "../emotes/portraitCosmetic.ts";
import { PortraitArt } from "../emotes/PortraitArt.tsx";
import type { EmoteShow as EmoteShowState } from "../emotes/session.ts";
import { EmoteShow, VOICE_LABEL } from "../emotes/ui.tsx";
import { t } from "../i18n/i18n.ts";
import { FACE_SLOT_KINDS } from "../profile/face.ts";
import { useOwnFace } from "../profile/ownFace.ts";
import { ProfileFace } from "../profile/ProfileFace.tsx";
import { WhenEngineReady } from "../wasm/WhenEngineReady.tsx";
import { COSMETICS } from "../wire/generated/cosmetics.ts";
import { collectionTestid as T } from "./collection.ts";
import { CosmeticLook } from "./CosmeticLook.tsx";

import "./cosmeticPreview.css";

/** A hero's portrait large, with what a Mythic one wears round it; each `entrance` over 0 is one playing of it. */
export function HeroPicture({
  portrait,
  entrance,
  entranceMs = HERO_ENTRANCE_PREVIEW_MS,
  still = false,
}: {
  portrait: PortraitId;
  entrance: number;
  entranceMs?: number;
  /** Hold the idle and the dressing still (a reveal's, R10042003). */
  still?: boolean;
}): ReactElement {
  return (
    <span className="hero-preview">
      <span className="hero-preview-portrait">
        <HeroDressing portrait={portrait} mood="idle" still={still} />
        {/* A hero's card picture is the module's (#778), which the Shop does not wait for. */}
        <WhenEngineReady>{() => <PortraitArt portrait={portrait} still={still} />}</WhenEngineReady>
        {entrance === 0 ? null : <HeroEntrance key={entrance} portrait={portrait} durationMs={entranceMs} />}
      </span>
    </span>
  );
}

/** Under a hero's picture: its words, the caller's own `action` beside Play entrance, and the five lines, said as in a match. */
export function HeroControls({
  portrait,
  onEntrance,
  action = null,
  notice = null,
}: {
  portrait: PortraitId;
  onEntrance: () => void;
  action?: ReactElement | null;
  notice?: ReactElement | null;
}): ReactElement {
  const entrancesPlay = useEntrancesPlay();
  // The lines' words come with the voice table, which no other part of this screen may have loaded yet.
  const lines = useSoundTables()?.cardAudio;
  const say = (emote: VoiceEmoteId): void => playEmote(getAudioEngine(), portrait, emote);
  return (
    <>
      <p className="collection-preview__meta">{t(PORTRAITS[portrait].flavour)}</p>
      <div className="hero-preview-actions">
        {action}
        {hasEntrance(portrait) ? (
          <button type="button" data-testid={T.heroEntrance} disabled={!entrancesPlay} onClick={onEntrance}>
            {entrancesPlay ? t("Play entrance") : t("Entrances are off with Reduce motion or Low graphics")}
          </button>
        ) : null}
      </div>
      {notice}
      <ul className="hero-preview-lines" aria-label={t("Voice lines")}>
        {VOICE_EMOTE_IDS.map((emote) => (
          <li key={emote}>
            <button type="button" className="hero-preview-line" data-testid={T.heroLine(emote)} onClick={() => say(emote)}>
              <span className="hero-preview-line-kind">{t(VOICE_LABEL[emote])}</span>
              {emoteShowInfo(portrait, emote, lines).text}
            </button>
          </li>
        ))}
      </ul>
    </>
  );
}

function showOf(emote: EmojiEmoteId, key: number): EmoteShowState {
  const info = emoteShowInfo(DEFAULT_PORTRAIT, emote);
  return { key, emote, text: info.text, until: Date.now() + info.holdMs };
}

/**
 * A sticker that is still until `play` shows it as a game does, with its sound. With `started` it is already playing
 * when it mounts, and the caller makes its sound (a reveal's, R10042003).
 */
export function usePlayedEmote(emote: EmojiEmoteId | null, started = false): { show: EmoteShowState | null; play: () => void } {
  const [show, setShow] = useState<EmoteShowState | null>(() => (started && emote !== null ? showOf(emote, 0) : null));
  const seq = useRef(0);
  useEffect(() => {
    if (show === null) return undefined;
    const timer = window.setTimeout(() => {
      setShow((now) => (now === show ? null : now));
    }, Math.max(0, show.until - Date.now()));
    return () => {
      window.clearTimeout(timer);
    };
  }, [show]);
  return {
    show: show !== null && show.emote === emote ? show : null,
    play: () => {
      if (emote === null) return;
      seq.current += 1;
      setShow(showOf(emote, seq.current));
      playEmote(getAudioEngine(), DEFAULT_PORTRAIT, emote);
    },
  };
}

export function EmotePicture({
  emote,
  show,
  still = false,
}: {
  emote: EmojiEmoteId;
  show: EmoteShowState | null;
  /** Hold the sticker's parts still (a reveal's, R10042003). */
  still?: boolean;
}): ReactElement {
  return (
    <span className="emote-hand__preview" data-still={still ? "true" : undefined}>
      {show === null ? <EmojiArt emoji={emote} /> : <EmoteShow key={show.key} show={show} />}
    </span>
  );
}

export function EmotePlay({ onPlay }: { onPlay: () => void }): ReactElement {
  return (
    <button type="button" className="button-secondary emote-hand__play" data-testid={T.emotePlay} onClick={onPlay}>
      {t("Play the emote")}
    </button>
  );
}

function HeroPreview({ portrait }: { portrait: PortraitId }): ReactElement {
  const [entrance, setEntrance] = useState(0);
  return (
    <>
      <span aria-hidden="true">
        <HeroPicture portrait={portrait} entrance={entrance} />
      </span>
      <HeroControls
        portrait={portrait}
        onEntrance={() => {
          setEntrance((played) => played + 1);
        }}
      />
    </>
  );
}

function EmotePreview({ emote }: { emote: EmojiEmoteId }): ReactElement {
  const { show, play } = usePlayedEmote(emote);
  return (
    <>
      <span aria-hidden="true">
        <EmotePicture emote={emote} show={show} />
      </span>
      <EmotePlay onPlay={play} />
    </>
  );
}

/** The face `id`, a picture or a frame, is shown on: `beside`'s other half where the caller names one (a bundle's), else the account's own. */
export function PreviewedFace({
  id,
  beside,
  still = false,
}: {
  id: string;
  beside?: { picture?: string; frame?: string };
  /** Hold a Legendary or Mythic one still (a reveal's, R10042003). */
  still?: boolean;
}): ReactElement {
  const own = useOwnFace(beside === undefined);
  const picture = COSMETICS.find((cosmetic) => cosmetic.id === id)?.kind === "profilePicture";
  const other = beside ?? own ?? {};
  return <ProfileFace face={picture ? { frame: other.frame, picture: id } : { picture: other.picture, frame: id }} size="header" still={still} />;
}

/** One account cosmetic, looked at and tried whole. The caller keys it by `id`. */
export function CosmeticPreview({ id, beside }: { id: string; beside?: { picture?: string; frame?: string } }): ReactElement | null {
  const portrait = portraitOfCosmetic(id);
  if (portrait !== null) return <HeroPreview portrait={portrait} />;
  const emote = emoteOfCosmetic(id);
  if (emote !== null) return <EmotePreview emote={emote} />;
  const kind = COSMETICS.find((cosmetic) => cosmetic.id === id)?.kind;
  return (
    <span className="cosmetic-preview__look" aria-hidden="true">
      {FACE_SLOT_KINDS.some((slot) => slot === kind) ? <PreviewedFace id={id} beside={beside} /> : <CosmeticLook id={id} cardId={null} />}
    </span>
  );
}
