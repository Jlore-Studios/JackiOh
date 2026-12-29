// The heroes as preview tiles (R10040000, R10040001, R10040002): every one there is, owned or not, each opening a
// preview with the portrait large, its entrance and its five voice lines, so a player sees a hero before spending on it.
// An owned hero's preview picks it as the account's favorite (`emotes/favorite.ts`), or lets it go; a locked one
// offers a held token, as AccountCosmeticTiles does. This decides nothing (CLAUDE.md rule 7).

import { useState, type ReactElement } from "react";

import type { PortraitId, VoiceEmoteId } from "@jackioh/shared";
import { PORTRAITS, VOICE_EMOTE_IDS } from "@jackioh/shared";

import { getAudioEngine } from "../audio/index.ts";
import { useSoundTables } from "../audio/soundTablesLoader.ts";
import { INSPECT_KEY_SHORTCUT } from "../cards/index.ts";
import { cosmeticName } from "../cards/cosmeticNames.ts";
import { useOwnsAccountCosmetic } from "../cards/cosmetics.ts";
import GrantReveal, { type GrantItem } from "../economy/GrantReveal.tsx";
import { HERO_ENTRANCE_PREVIEW_MS } from "../emotes/config.ts";
import { useFavoritePortrait, writeFavoritePortrait } from "../emotes/favorite.ts";
import { HeroEntrance, useEntrancesPlay } from "../emotes/heroes/HeroEntrance.tsx";
import { HeroDressing } from "../emotes/heroes/HeroDressing.tsx";
import { hasEntrance } from "../emotes/heroes/index.ts";
import { portraitOfCosmetic } from "../emotes/portraitCosmetic.ts";
import { emoteShowInfo, playEmote } from "../emotes/play.ts";
import { PortraitArt } from "../emotes/PortraitArt.tsx";
import { VOICE_LABEL } from "../emotes/ui.tsx";
import { t } from "../i18n/i18n.ts";
import { collectionTestid as T, heroTiles, type AccountTile } from "./collection.ts";
import { browseTiles, type CosmeticsBrowse } from "./cosmeticsBrowse.ts";
import { useEquipNotice } from "./equipNotice.ts";
import ItemPreview, { usePreviewHold } from "./ItemPreview.tsx";
import TokenOffer, { offerTier, useHeldTokens } from "./TokenOffer.tsx";

import "../settings/settings.css";

type HeroTile = AccountTile & { portrait: PortraitId };

function Tile({ tile, favorite, onPreview }: { tile: HeroTile; favorite: boolean; onPreview: (id: PortraitId) => void }): ReactElement {
  const { cosmetic, owned, portrait } = tile;
  const open = (): void => onPreview(portrait);
  const hold = usePreviewHold(`tile-${cosmetic.id}`, open);
  return (
    <li
      className="collection-tile"
      data-testid={T.tile(cosmetic.id)}
      data-owned={String(owned)}
      data-equipped={String(favorite)}
      data-rarity={cosmetic.rarity}
    >
      <span className="hero-tile-portrait" aria-hidden="true">
        <PortraitArt portrait={portrait} still />
      </span>
      <span className="collection-tile__name">{cosmeticName(cosmetic.id)}</span>
      <span className="collection-tile__rarity">{t(cosmetic.rarity)}</span>
      {owned ? (favorite ? <span className="collection-tile__lock">{t("Favorite")}</span> : null) : <span className="collection-tile__lock">{t("Locked")}</span>}
      <button
        type="button"
        className="collection-tile__button"
        aria-label={t("Look at {name}", { name: cosmeticName(cosmetic.id) })}
        aria-haspopup="dialog"
        aria-keyshortcuts={INSPECT_KEY_SHORTCUT}
        {...hold}
        onClick={open}
      />
    </li>
  );
}

/** What a preview does: the favorite, the entrance and the five lines, each line said as in a match. */
function HeroControls({ tile, favorite, onEntrance }: { tile: HeroTile; favorite: boolean; onEntrance: () => void }): ReactElement {
  const { cosmetic, owned, portrait } = tile;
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
              writeFavoritePortrait(favorite ? null : portrait);
              kept.afterWrite();
            }}
          >
            {favorite ? t("Your favorite") : t("Make favorite")}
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

export default function HeroTiles({ token = null, browse }: { token?: string | null; browse?: CosmeticsBrowse }): ReactElement {
  const owns = useOwnsAccountCosmetic();
  const favorite = useFavoritePortrait();
  const all = heroTiles(owns);
  // A hero this client cannot draw (a newer server's) is no tile.
  const drawn = (tiles: readonly AccountTile[]): HeroTile[] =>
    tiles.flatMap((tile) => {
      const portrait = portraitOfCosmetic(tile.cosmetic.id);
      return portrait === null ? [] : [{ ...tile, portrait }];
    });
  const [held, setHeld] = useHeldTokens(all.some(({ owned }) => !owned) ? token : null);
  const [previewing, setPreviewing] = useState<PortraitId | null>(null);
  const [grant, setGrant] = useState<GrantItem | null>(null);
  // Each press of Play entrance is a new one, so a second press starts it over.
  const [entrance, setEntrance] = useState(0);
  const preview = (portrait: PortraitId): void => {
    setEntrance(0);
    setPreviewing(portrait);
  };
  const shown = drawn(all).find(({ portrait }) => portrait === previewing) ?? null;
  const shownTier = shown === null || shown.owned ? null : offerTier(shown.cosmetic, held);
  const tiles = drawn(browse === undefined ? all : browseTiles(all, browse));
  return (
    <>
      <section className="collection-tiles" data-testid={T.tiles("portrait")} aria-label={t("Heroes")}>
        <ul className="collection-tiles__list">
          {tiles.map((tile) => (
            <Tile key={tile.portrait} tile={tile} favorite={tile.portrait === favorite} onPreview={preview} />
          ))}
        </ul>
      </section>
      {shown === null ? null : (
        <ItemPreview
          id={shown.cosmetic.id}
          name={cosmeticName(shown.cosmetic.id)}
          rarity={shown.cosmetic.rarity}
          owned={shown.owned}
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
              favorite={shown.portrait === favorite}
              onEntrance={() => {
                setEntrance((played) => played + 1);
              }}
            />
          }
          offer={
            shown.owned || token === null || held === null || shownTier === null ? null : (
              <TokenOffer
                key={shown.cosmetic.id}
                token={token}
                spend={{ kind: "cosmetic", tier: shownTier, cosmeticId: shown.cosmetic.id }}
                held={held}
                name={cosmeticName(shown.cosmetic.id)}
                onRedeemed={setHeld}
                onReveal={setGrant}
              />
            )
          }
          onClose={() => {
            setPreviewing(null);
          }}
        />
      )}
      {grant === null ? null : (
        <GrantReveal
          items={[grant]}
          onDone={() => {
            setGrant(null);
            setPreviewing(null);
          }}
        />
      )}
    </>
  );
}
