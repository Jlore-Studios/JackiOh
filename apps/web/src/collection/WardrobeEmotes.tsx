// The wardrobe's Emotes tab (R10043002): the hand the account brings, or that it is random, and every emote there is to
// collect, each looked at whole. Nothing is picked or unlocked here: that is the Settings panel's Emotes tab (R10041001),
// which the button opens.

import { useState, type ReactElement } from "react";

import { DEFAULT_PORTRAIT, isVoiceEmote, type EmoteId } from "@jackioh/shared";

import { useOwnsAccountCosmetic } from "../cards/cosmetics.ts";
import { emoteOfCosmetic } from "../emotes/collected.ts";
import { EmojiArt, EMOJI_LABEL } from "../emotes/EmojiArt.tsx";
import { handInSlots, useEmoteSlots } from "../emotes/picked.ts";
import { EmoteShow, VOICE_LABEL } from "../emotes/ui.tsx";
import { usePlayedEmote } from "../emotes/usePlayedEmote.ts";
import { t } from "../i18n/i18n.ts";
import SettingsButton from "../settings/SettingsButton.tsx";
import { collectionTestid as T, wardrobeTiles, type AccountTile } from "./collection.ts";
import { CosmeticPreview } from "./CosmeticPreview.tsx";
import { browseTiles, type CosmeticsBrowse } from "./cosmeticsBrowse.ts";
import WardrobeTile from "./WardrobeTile.tsx";
import { useNewMark } from "./wardrobeWear.ts";

import "./emoteHand.css";

const labelOf = (emote: EmoteId): string => t(isVoiceEmote(emote) ? VOICE_LABEL[emote] : EMOJI_LABEL[emote]);

export default function WardrobeEmotes({ browse }: { browse: CosmeticsBrowse }): ReactElement {
  const owns = useOwnsAccountCosmetic();
  const hand = handInSlots(useEmoteSlots(), owns);
  const { isNew } = useNewMark();
  const { show, play } = usePlayedEmote();
  const [previewing, setPreviewing] = useState<AccountTile | null>(null);
  const looked = previewing === null ? null : emoteOfCosmetic(previewing.cosmetic.id);
  const tiles = browseTiles(wardrobeTiles("emote", owns), browse);
  return (
    <div className="emote-hand" data-testid={T.emoteHand} data-picked={String(hand !== null)}>
      <p>{hand === null ? t("You get eight random emotes each game.") : t("You bring these eight emotes into every game.")}</p>
      {hand === null ? null : (
        <ul className="wardrobe-hand" aria-label={t("Your emotes")}>
          {hand.map((emote) => (
            <li key={emote} data-testid={T.emoteSlot(emote)}>
              {isVoiceEmote(emote) ? null : <EmojiArt emoji={emote} />}
              <span>{labelOf(emote)}</span>
            </li>
          ))}
        </ul>
      )}
      <SettingsButton placement="nav" tab="emotes" label={t("Choose and unlock emotes")} />
      {tiles.length === 0 ? null : (
        <section className="collection-tiles" data-testid={T.tiles("emote")} aria-label={t("Emotes to collect")}>
          <h3 className="collection-tiles__title">{t("Emotes to collect")}</h3>
          <ul className="collection-tiles__list">
            {tiles.map((tile) => {
              const emote = emoteOfCosmetic(tile.cosmetic.id);
              const open = (): void => {
                setPreviewing(tile);
              };
              return emote === null ? null : (
                <WardrobeTile
                  key={tile.cosmetic.id}
                  cosmetic={tile.cosmetic}
                  owned={tile.owned}
                  worn={hand?.includes(emote) === true}
                  className="emote-option"
                  picture={
                    <span className="emote-option__art" aria-hidden="true">
                      <EmojiArt emoji={emote} />
                    </span>
                  }
                  picks={false}
                  isNew={isNew(tile.cosmetic.id)}
                  onPress={open}
                  onPreview={open}
                />
              );
            })}
          </ul>
        </section>
      )}
      {previewing === null || looked === null ? null : (
        <CosmeticPreview
          cosmetic={previewing.cosmetic}
          owned={owns(previewing.cosmetic.id)}
          token={null}
          picture={
            <span className="emote-hand__preview">
              {show === null || show.emote !== looked ? <EmojiArt emoji={looked} /> : <EmoteShow key={show.key} show={show} />}
            </span>
          }
          controls={
            <button
              type="button"
              className="button-secondary emote-hand__play"
              data-testid={T.emotePlay}
              onClick={() => {
                play(DEFAULT_PORTRAIT, looked);
              }}
            >
              {t("Play the emote")}
            </button>
          }
          onClose={() => {
            setPreviewing(null);
          }}
        />
      )}
    </div>
  );
}
