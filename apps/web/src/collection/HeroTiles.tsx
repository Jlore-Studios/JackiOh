// The heroes as preview tiles (R10040000, R10040001, R10040002): every one there is, owned or not, each opening a
// preview with the portrait large, its entrance and its five voice lines, so a player sees a hero before spending on it.
// An owned hero's star, or its preview, marks it as a favorite, one of several (R10043000), or lets it go; a locked one's
// preview says how it is got and offers a held token, as AccountCosmeticTiles does. This decides nothing (CLAUDE.md rule 7).

import { useState, type ReactElement } from "react";

import type { PortraitId, VoiceEmoteId } from "@jackioh/shared";
import { PORTRAITS, VOICE_EMOTE_IDS } from "@jackioh/shared";

import { getAudioEngine } from "../audio/index.ts";
import { useSoundTables } from "../audio/soundTablesLoader.ts";
import { cosmeticName } from "../cards/cosmeticNames.ts";
import { useOwnsAccountCosmetic, writeCosmetics } from "../cards/cosmetics.ts";
import { HERO_ENTRANCE_PREVIEW_MS } from "../emotes/config.ts";
import { HeroEntrance, useEntrancesPlay } from "../emotes/heroes/HeroEntrance.tsx";
import { HeroDressing } from "../emotes/heroes/HeroDressing.tsx";
import { hasEntrance } from "../emotes/heroes/index.ts";
import { portraitOfCosmetic } from "../emotes/portraitCosmetic.ts";
import { emoteShowInfo, playEmote } from "../emotes/play.ts";
import { PortraitArt } from "../emotes/PortraitArt.tsx";
import { VOICE_LABEL } from "../emotes/ui.tsx";
import { t } from "../i18n/i18n.ts";
import { collectionTestid as T, wardrobeTiles, type AccountTile } from "./collection.ts";
import { CosmeticPreview } from "./CosmeticPreview.tsx";
import { browseTiles, type CosmeticsBrowse } from "./cosmeticsBrowse.ts";
import { useEquipNotice } from "./equipNotice.ts";
import WardrobeTile from "./WardrobeTile.tsx";
import { useNewMark, useWearing } from "./wardrobeWear.ts";

import "../settings/settings.css";

type HeroTile = AccountTile & { portrait: PortraitId };

/** What a preview does: the favorite, the entrance and the five lines, each line said as in a match. */
function HeroControls({ tile, onEntrance }: { tile: HeroTile; onEntrance: () => void }): ReactElement {
  const { cosmetic, owned, portrait } = tile;
  const { worn, only, mark } = useFavoriteHeroes();
  const favorite = worn.includes(cosmetic.id);
  const entrancesPlay = useEntrancesPlay();
  // The lines' words come with the voice table, which no other part of this screen may have loaded yet.
  const lines = useSoundTables()?.cardAudio;
  // R6984000: the notice when the device refused to keep the pick, with Try again.
  const kept = useEquipNotice(cosmetic.id);
  const say = (emote: VoiceEmoteId): void => playEmote(getAudioEngine(), portrait, emote);
  return (
    <>
      <p className="collection-preview__meta">{t(PORTRAITS[portrait].flavour)}</p>
      <div className="hero-preview-actions">
        {owned ? (
          <button
            type="button"
            data-testid={T.heroFavorite}
            aria-pressed={favorite}
            onClick={() => {
              mark(cosmetic.id);
              kept.afterWrite();
            }}
          >
            {favorite ? (worn.length > 1 ? t("One of your favorites") : t("Your favorite")) : t("Make favorite")}
          </button>
        ) : null}
        {owned && worn.some((id) => id !== cosmetic.id) ? (
          <button
            type="button"
            data-testid={T.heroOnly}
            onClick={() => {
              only(cosmetic.id);
              kept.afterWrite();
            }}
          >
            {t("Always bring this one")}
          </button>
        ) : null}
        {hasEntrance(portrait) ? (
          <button type="button" data-testid={T.heroEntrance} disabled={!entrancesPlay} onClick={onEntrance}>
            {entrancesPlay ? t("Play entrance") : t("Entrances are off with Reduce motion or Low graphics")}
          </button>
        ) : null}
      </div>
      {kept.notice}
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

/** The heroes a deck with none of its own may bring (R10040000, R10043000). Outside the wardrobe there is one, and marking another replaces it. */
function useFavoriteHeroes(): { worn: readonly string[]; only: (id: string) => void; mark: (id: string) => void } {
  const { worn, only, toggle } = useWearing("portrait");
  return {
    worn,
    only,
    mark:
      toggle ??
      ((id) => {
        writeCosmetics({ portrait: worn.includes(id) ? null : id });
      }),
  };
}

export default function HeroTiles({ token = null, browse }: { token?: string | null; browse?: CosmeticsBrowse }): ReactElement {
  const owns = useOwnsAccountCosmetic();
  const { worn } = useFavoriteHeroes();
  const { toggle } = useWearing("portrait");
  const { isNew, seen } = useNewMark();
  const all = wardrobeTiles("portrait", owns);
  // A hero this client cannot draw (a newer server's) is no tile.
  const drawn = (tiles: readonly AccountTile[]): HeroTile[] =>
    tiles.flatMap((tile) => {
      const portrait = portraitOfCosmetic(tile.cosmetic.id);
      return portrait === null ? [] : [{ ...tile, portrait }];
    });
  const [previewing, setPreviewing] = useState<PortraitId | null>(null);
  // Each press of Play entrance is a new one, so a second press starts it over.
  const [entrance, setEntrance] = useState(0);
  const preview = (portrait: PortraitId): void => {
    setEntrance(0);
    setPreviewing(portrait);
  };
  const shown = drawn(all).find(({ portrait }) => portrait === previewing) ?? null;
  const tiles = drawn(browse === undefined ? all : browseTiles(all, browse));
  return (
    <>
      <section className="collection-tiles" data-testid={T.tiles("portrait")} aria-label={t("Heroes")}>
        <ul className="collection-tiles__list">
          {tiles.map(({ cosmetic, owned, portrait }) => (
            <WardrobeTile
              key={portrait}
              cosmetic={cosmetic}
              owned={owned}
              worn={worn.includes(cosmetic.id)}
              wornWords={t("Favorite")}
              picture={
                <span className="hero-tile-portrait" aria-hidden="true">
                  <PortraitArt portrait={portrait} still />
                </span>
              }
              label={t("Look at {name}", { name: cosmeticName(cosmetic.id) })}
              picks={false}
              isNew={isNew(cosmetic.id)}
              onPress={() => {
                preview(portrait);
              }}
              onPreview={() => {
                preview(portrait);
              }}
              star={
                toggle === null
                  ? null
                  : {
                      on: worn.includes(cosmetic.id),
                      onPress: () => {
                        toggle(cosmetic.id);
                        seen(cosmetic.id);
                      },
                    }
              }
            />
          ))}
        </ul>
      </section>
      {shown === null ? null : (
        <CosmeticPreview
          cosmetic={shown.cosmetic}
          owned={shown.owned}
          token={token}
          picture={
            <span className="hero-preview">
              <span className="hero-preview-portrait">
                <HeroDressing portrait={shown.portrait} mood="idle" />
                <PortraitArt portrait={shown.portrait} />
                {entrance === 0 ? null : <HeroEntrance key={entrance} portrait={shown.portrait} durationMs={HERO_ENTRANCE_PREVIEW_MS} />}
              </span>
            </span>
          }
          controls={
            <HeroControls
              key={shown.portrait}
              tile={shown}
              onEntrance={() => {
                setEntrance((played) => played + 1);
              }}
            />
          }
          onClose={() => {
            setPreviewing(null);
          }}
        />
      )}
    </>
  );
}
