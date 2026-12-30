// R3349000 (part of #3330, blocked by #3345): a variant-level grant (§14.3, §14.5, §14.6) reveals the card in
// its previous look, then wipes into the new level; several grants play in the order the caller sorted them
// (`packs.ts::orderGrantsRarestLast`), the rarest last.
//
// Rule 7: `items` are the server's grants. The previous look is the highest level below (`below`, R3015003),
// else in its ladder, else the normal face. By the level's own rarity (R1333000): Rare and Epic on the panel,
// Legendary dims it with its sting (R3332002), Mythic and a Legendary or Mythic chase take the screen
// (R3345000). R10042003: an account cosmetic sits on no card, so it arrives as what it is: a hero makes their entrance
// and says their greeting, an emote plays, a picture lands in the frame the account wears and a frame closes round its
// picture, with more light for a Legendary and a longer, larger moment for a Mythic; any of them is a still under
// Reduce motion, Low graphics or Big moments off. Reduced motion shows each reveal as a still before and after, and `bigMoments` short holds the
// full-screen ones briefly, off shows a still frame (R2785000). A tap, Enter, Space or Escape always moves on.

import { useEffect, useRef, useState, type CSSProperties, type ReactElement } from "react";

import { CATALOG } from "@jackioh/cards";

import { CardFace, FullScreenArt, faceModel } from "../cards/index.ts";
import { useModalOverlay } from "../cards/inspect/store.ts";
import { readerName } from "../cards/chinese.ts";
import { getAudioEngine } from "../audio/index.ts";
import { useSoundTables } from "../audio/soundTablesLoader.ts";
import { emoteOfCosmetic } from "../emotes/collected.ts";
import { HERO_ENTRANCE_PREVIEW_MS } from "../emotes/config.ts";
import { hasEntrance } from "../emotes/heroes/index.ts";
import { emoteShowInfo, playEmote } from "../emotes/play.ts";
import { portraitOfCosmetic } from "../emotes/portraitCosmetic.ts";
import { useFxSettings } from "../fx/settings.ts";
import { reducedMotionNow } from "../game/animations.ts";
import { t } from "../i18n/i18n.ts";
import { useSetting } from "../settings/store.ts";
import { WhenEngineReady } from "../wasm/WhenEngineReady.tsx";
import { NO_FULL_ART_ID } from "../collection/collection.ts";
import { CosmeticLook } from "../collection/CosmeticLook.tsx";
import { EmotePicture, HeroPicture, PreviewedFace, usePlayedEmote } from "../collection/CosmeticPreview.tsx";
import { ShownLevel } from "../collection/LookViews.tsx";
import { levelOf, levelsBelow } from "../cards/versions.ts";
import {
  GRANT_BEFORE_MS,
  GRANT_MYTHIC_ENTRANCE_MS,
  GRANT_MYTHIC_MS,
  GRANT_TAKEOVER_SHORT_MS,
  GRANT_WIPE_MS,
  playStinger,
  treatmentOf,
  type GrantTreatment,
} from "../packs/packs.ts";
import { COSMETICS, type CosmeticRarity } from "../wire/generated/cosmetics.ts";
import { DEFAULT_PORTRAIT, type EmojiEmoteId, type PortraitId } from "@jackioh/shared";

import "./grantReveal.css";
import { cosmeticName } from "../cards/cosmeticNames.ts";

/** One variant-level grant the server named. */
export type GrantItem = {
  cosmeticId: string;
  /** Null for an account cosmetic. */
  cardId: string | null;
  /** The level's own rarity, never the card's (R1333000). */
  rarity: CosmeticRarity;
  /** Whether a Chase Shard bar bought it: a Legendary or Mythic chase takes the screen. */
  chase?: boolean;
  /** R3015003: the levels an out-of-order pull granted with it, lowest first. */
  below?: string[];
  /** In the reader's language; the wire name stands in when it is missing. */
  name?: string;
};

export const grantTestid = {
  scene: "grant-scene",
  item: (index: number): string => `grant-item-${String(index)}`,
  before: (index: number): string => `grant-before-${String(index)}`,
  after: (index: number): string => `grant-after-${String(index)}`,
  name: (index: number): string => `grant-name-${String(index)}`,
  skip: "grant-skip",
} as const;

export function grantTreatmentOf(item: GrantItem): GrantTreatment {
  return treatmentOf(item.rarity, item.chase ?? false);
}

export function previousLookOf(item: GrantItem): string | null {
  return item.below?.at(-1) ?? levelsBelow(item.cosmeticId).at(-1) ?? null;
}

export function grantNameOf(item: GrantItem): string {
  if (item.name !== undefined) return item.name;
  return cosmeticName(item.cosmeticId);
}

/** The greeting every hero says as they arrive. */
const GREETING = "greetings";

/** Plays `sound` once as the reveal mounts. */
function useArrivalSound(portrait: PortraitId, sound: typeof GREETING | EmojiEmoteId): void {
  const played = useRef(false);
  useEffect(() => {
    if (played.current) return;
    played.current = true;
    playEmote(getAudioEngine(), portrait, sound);
  }, [portrait, sound]);
}

function ArrivingHero({ portrait, still, entranceMs }: { portrait: PortraitId; still: boolean; entranceMs: number }): ReactElement {
  const lines = useSoundTables()?.cardAudio;
  useArrivalSound(portrait, GREETING);
  // R10040002: only a Legendary or a Mythic hero has an entrance; an Epic one lands.
  const enters = hasEntrance(portrait) && !still;
  return (
    <>
      <span className={enters ? "grant-hero" : "grant-hero grant-land"} data-entrance={String(enters)}>
        <HeroPicture portrait={portrait} entrance={enters ? 1 : 0} entranceMs={entranceMs} still={still} />
      </span>
      <span className="grant-line">{emoteShowInfo(portrait, GREETING, lines).text}</span>
    </>
  );
}

function ArrivingEmote({ emote, still }: { emote: EmojiEmoteId; still: boolean }): ReactElement {
  const { show } = usePlayedEmote(emote, !still);
  useArrivalSound(DEFAULT_PORTRAIT, emote);
  return <EmotePicture emote={emote} show={show} still={still} />;
}

/** R10042003: what an account cosmetic arrives as; the others wipe in as their look. */
type ArrivalLook = "hero" | "emote" | "picture" | "frame";

export function arrivalLookOf(item: GrantItem): ArrivalLook | null {
  if (item.cardId !== null) return null;
  if (portraitOfCosmetic(item.cosmeticId) !== null) return "hero";
  if (emoteOfCosmetic(item.cosmeticId) !== null) return "emote";
  const kind = COSMETICS.find((cosmetic) => cosmetic.id === item.cosmeticId)?.kind;
  return kind === "profilePicture" ? "picture" : kind === "profileFrame" ? "frame" : null;
}

function Arrival({ item, still, entranceMs }: { item: GrantItem; still: boolean; entranceMs: number }): ReactElement {
  const portrait = portraitOfCosmetic(item.cosmeticId);
  if (portrait !== null) return <ArrivingHero portrait={portrait} still={still} entranceMs={entranceMs} />;
  const emote = emoteOfCosmetic(item.cosmeticId);
  if (emote !== null) return <ArrivingEmote emote={emote} still={still} />;
  return (
    <span className="grant-face grant-land">
      <PreviewedFace id={item.cosmeticId} still={still} />
    </span>
  );
}

function GrantedFace({ item, level }: { item: GrantItem; level: string | null }): ReactElement | null {
  if (item.cardId === null) {
    return level === null ? null : <CosmeticLook id={level} cardId={null} />;
  }
  const def = CATALOG[item.cardId];
  if (def === undefined) return null;
  // A granted level draws as the card wearing it; any other cosmetic draws its own look.
  if (level !== null && levelOf(level) === null) return <CosmeticLook id={level} cardId={item.cardId} />;
  const cardId = item.cardId;
  return (
    <WhenEngineReady>
      {() => (
        <ShownLevel defId={cardId} level={level ?? NO_FULL_ART_ID}>
          <CardFace face={faceModel({ defId: cardId, def: CATALOG[cardId], radiant: false })} />
        </ShownLevel>
      )}
    </WhenEngineReady>
  );
}

export default function GrantReveal({ items, onDone }: { items: readonly GrantItem[]; onDone?: () => void }): ReactElement | null {
  const [fx] = useFxSettings();
  const panelReduces = useSetting("reduceMotion");
  const reduced = panelReduces || reducedMotionNow(fx);
  const bigMoments = fx.bigMoments;
  const [index, setIndex] = useState(0);
  // An account cosmetic sits on no card, so it has no previous look: it starts revealed.
  const [stage, setStage] = useState<"before" | "after">(items[0]?.cardId == null ? "after" : "before");
  const sceneRef = useRef<HTMLDivElement>(null);
  const callbacks = useRef({ onDone });
  const stung = useRef<string | null>(null);
  useEffect(() => {
    callbacks.current = { onDone };
  });

  const item = items[index] ?? null;
  // The full-screen view needs the card: an account cosmetic grows in instead.
  const treatment = item === null ? "panel" : grantTreatmentOf(item) === "takeover" && item.cardId === null ? "grow" : grantTreatmentOf(item);
  // The full-screen view owns the moment: no before/after staging, a tap closes it.
  const takeover = treatment === "takeover" && item !== null && item.cardId !== null && !reduced && bigMoments !== "off";
  const shown = takeover ? "after" : stage;
  const look = item === null ? null : arrivalLookOf(item);
  const still = reduced || (look !== null && bigMoments === "off");
  // R10042003: a Mythic account cosmetic has no full-screen view, so its own arrival is longer and larger.
  const mythic = look !== null && item?.rarity === "Mythic" && !still && bigMoments === "full";

  const advance = (): void => {
    if (!takeover && stage === "before") {
      setStage("after");
      return;
    }
    const next = items[index + 1];
    if (next !== undefined) {
      setIndex(index + 1);
      setStage(next.cardId == null ? "after" : "before");
      return;
    }
    callbacks.current.onDone?.();
  };
  const advanceRef = useRef(advance);
  useEffect(() => {
    advanceRef.current = advance;
  });
  useModalOverlay(
    () => {
      advanceRef.current();
    },
    sceneRef,
    item !== null,
  );

  // One sting per grant; the full-screen view plays its own intro instead.
  const stingKey = item === null ? null : `${item.cosmeticId}:${String(item.cardId ?? "")}`;
  useEffect(() => {
    if (item === null || takeover || stung.current === stingKey) return;
    stung.current = stingKey;
    playStinger(item.rarity);
  });

  // A short Big moment holds the takeover briefly.
  useEffect(() => {
    if (item === null || reduced || stage !== "before") return undefined;
    if (takeover && bigMoments !== "short") return undefined;
    const timer = window.setTimeout(
      () => {
        advanceRef.current();
      },
      takeover ? GRANT_TAKEOVER_SHORT_MS : GRANT_BEFORE_MS,
    );
    return () => {
      window.clearTimeout(timer);
    };
  }, [item, reduced, stage, takeover, bigMoments]);

  if (item === null) return null;
  const def = item.cardId === null ? undefined : CATALOG[item.cardId];
  const cardName = def === undefined ? null : readerName(def);
  const title = cardName === null ? t("New cosmetic") : t("New cosmetic for {card}", { card: cardName });
  const style = {
    "--grant-wipe": `${String(mythic ? GRANT_MYTHIC_MS : GRANT_WIPE_MS)}ms`,
  } as CSSProperties;
  return (
    <div
      className="grant-scene"
      data-testid={grantTestid.scene}
      data-treatment={treatment}
      data-motion={still ? "reduce" : "full"}
      data-moment={mythic ? "mythic" : undefined}
      data-stage={shown}
      role="dialog"
      aria-modal="true"
      aria-label={title}
      ref={sceneRef}
      tabIndex={-1}
      style={style}
      onClick={advance}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          advance();
        }
      }}
    >
      {takeover && item.cardId !== null ? (
        <>
          <FullScreenArt defId={item.cardId} name={cardName ?? item.cardId} onClose={advance} />
          <p className="grant-name grant-name--over" data-testid={grantTestid.name(index)}>
            {grantNameOf(item)} · {t(item.rarity)}
            {item.chase === true ? ` · ${t("Chase")}` : null}
          </p>
        </>
      ) : (
        <div
          key={index}
          className="grant-item"
          data-testid={grantTestid.item(index)}
          data-stage={shown}
          data-rarity={item.rarity}
          data-chase={item.chase === true ? "true" : undefined}
        >
          {shown === "before" ? (
            <div key="before" className="grant-before" data-testid={grantTestid.before(index)}>
              <GrantedFace item={item} level={previousLookOf(item)} />
            </div>
          ) : look !== null ? (
            <div key="arrival" className="grant-arrival" data-testid={grantTestid.after(index)} data-look={look}>
              <Arrival item={item} still={still} entranceMs={mythic ? GRANT_MYTHIC_ENTRANCE_MS : HERO_ENTRANCE_PREVIEW_MS} />
            </div>
          ) : (
            <div key="after" className="grant-after grant-wipe" data-testid={grantTestid.after(index)}>
              <GrantedFace item={item} level={item.cosmeticId} />
            </div>
          )}
          <p className="grant-name" data-testid={grantTestid.name(index)}>
            {grantNameOf(item)} · {t(item.rarity)}
            {item.chase === true ? ` · ${t("Chase")}` : null}
          </p>
        </div>
      )}
      <div className="grant-actions">
        <button
          type="button"
          data-testid={grantTestid.skip}
          onClick={(event) => {
            event.stopPropagation();
            callbacks.current.onDone?.();
          }}
        >
          {t("Skip")}
        </button>
      </div>
    </div>
  );
}
