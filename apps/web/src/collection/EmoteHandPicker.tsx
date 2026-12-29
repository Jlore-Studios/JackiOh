// R10041001: the hand of emotes the account brings into every game: its eight slots, and below them every emote that fits
// the chosen one, each voice line and free emoji and each collected emote (R10041002), locked until the account owns it. A
// press on an owned emote puts it in the slot, trading places with the slot it was in; the pick is kept by
// `emotes/picked.ts` and synced (R633). A locked emote's press, or a hold on any emoji, opens the fullscreen preview, which
// plays it, says how a collected one is earned and offers a held token (R2730000) or, for a chase, a full Chase Shard bar.
// The Settings panel's Emotes tab (settings/EmotesPanel.tsx) and the Collection's draw it. This decides nothing (CLAUDE.md
// rule 7): the server judges the hand and every spend. Until the account's ownership read answers nothing is drawn to press:
// a saved hand with a collected emote would read as no pick, and a press would write over it.

import { useEffect, useRef, useState, type ReactElement } from "react";

import {
  DEALT_EMOJI_EMOTE_IDS,
  DEFAULT_PORTRAIT,
  EMOJI_EMOTE_IDS,
  VOICE_EMOTE_IDS,
  isCollectedEmote,
  isVoiceEmote,
  type EmojiEmoteId,
  type EmoteId,
} from "@jackioh/shared";

import { getAudioEngine } from "../audio/index.ts";
import { INSPECT_KEY_SHORTCUT } from "../cards/index.ts";
import { cosmeticName } from "../cards/cosmeticNames.ts";
import { useOwnsAccountCosmetic, type Cosmetic } from "../cards/cosmetics.ts";
import GrantReveal, { type GrantItem } from "../economy/GrantReveal.tsx";
import { emoteCosmeticId, ownsEmote } from "../emotes/collected.ts";
import { EmojiArt, EMOJI_LABEL } from "../emotes/EmojiArt.tsx";
import { DEFAULT_EMOTE_HAND } from "../emotes/hand.ts";
import { EMOTE_SLOTS, handInSlots, slotsOf, useEmoteSlots, writeEmoteSlots } from "../emotes/picked.ts";
import { emoteShowInfo, playEmote } from "../emotes/play.ts";
import type { EmoteShow as EmoteShowState } from "../emotes/session.ts";
import { EmoteShow, VOICE_LABEL } from "../emotes/ui.tsx";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { t } from "../i18n/i18n.ts";
import { foldForSearch } from "../i18n/searchFold.ts";
import { readFailureOf } from "../net/gate.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { COSMETICS } from "../wire/generated/cosmetics.ts";
import { AccountCosmeticsRead } from "./AccountCosmeticsRead.tsx";
import { collectionTestid as T } from "./collection.ts";
import { browseTiles, type CosmeticsBrowse } from "./cosmeticsBrowse.ts";
import ItemPreview, { usePreviewHold } from "./ItemPreview.tsx";
import TokenOffer, { offerTier, useHeldTokens, useShardBar } from "./TokenOffer.tsx";

import "../settings/settings.css";
import "./collection.css";
import "./emoteHand.css";

const COLLECTED: readonly Cosmetic[] = COSMETICS.filter((cosmetic) => cosmetic.kind === "emote");

function labelOf(emote: EmoteId): string {
  return t(isVoiceEmote(emote) ? VOICE_LABEL[emote] : EMOJI_LABEL[emote]);
}

/** Every way a collected emote is earned (R10041002); no token covers a Mythic (R2728000), and the bar buys only a chase. */
function earnWords({ rarity, chase }: Cosmetic): string {
  if (!chase) return t("How to get it: a cosmetic pack, a duplicate card, or an Epic or Legendary token.");
  return rarity === "Mythic"
    ? t("How to get it: a cosmetic pack, a duplicate card or a full Chase Shard bar.")
    : t("How to get it: a cosmetic pack, a duplicate card, a Legendary token or a full Chase Shard bar.");
}

function cosmeticOf(emote: EmojiEmoteId): Cosmetic | null {
  if (!isCollectedEmote(emote)) return null;
  const id = emoteCosmeticId(emote);
  return COLLECTED.find((cosmetic) => cosmetic.id === id) ?? null;
}

/** The emoji `browse` keeps, the free ones first unless it asks for a rarity or for what is missing. */
function browsedEmoji(owns: (id: string) => boolean, browse: CosmeticsBrowse | undefined): readonly EmojiEmoteId[] {
  if (browse === undefined) return EMOJI_EMOTE_IDS;
  const words = foldForSearch(browse.search.trim()).split(/\s+/u).filter((word) => word.length > 0);
  const free =
    browse.rarities.size > 0 || browse.ownership === "missing"
      ? []
      : DEALT_EMOJI_EMOTE_IDS.filter((emote) => words.every((word) => foldForSearch(labelOf(emote)).includes(word)));
  const tiles = browseTiles(COLLECTED.map((cosmetic) => ({ cosmetic, owned: owns(cosmetic.id) })), browse);
  const collected = tiles.flatMap(({ cosmetic }) => EMOJI_EMOTE_IDS.filter((emote) => cosmeticOf(emote) === cosmetic));
  return [...free, ...collected];
}

/** `hand` with `emote` in slot `at`: it trades places with the slot that held it. */
export function withEmoteAt(hand: readonly EmoteId[], at: number, emote: EmoteId): readonly EmoteId[] {
  const was = hand[at];
  return hand.map((held, slot) => (slot === at ? emote : held === emote && was !== undefined ? was : held));
}

function EmojiOption({
  emote,
  owned,
  inHand,
  inSlot,
  onPick,
  onPreview,
}: {
  emote: EmojiEmoteId;
  owned: boolean;
  inHand: boolean;
  inSlot: boolean;
  onPick: () => void;
  onPreview: () => void;
}): ReactElement {
  const hold = usePreviewHold(`emote-${emote}`, onPreview);
  const cosmetic = cosmeticOf(emote);
  return (
    <li
      className="collection-tile emote-option"
      data-testid={T.emoteOption(emote)}
      data-owned={String(owned)}
      data-equipped={String(inHand)}
      data-rarity={cosmetic?.rarity}
    >
      <span className="emote-option__art" aria-hidden="true">
        <EmojiArt emoji={emote} />
      </span>
      <span className="collection-tile__name">{labelOf(emote)}</span>
      {cosmetic === null ? null : <span className="collection-tile__rarity">{t(cosmetic.rarity)}</span>}
      {owned ? null : <span className="collection-tile__lock">{t("Locked")}</span>}
      <button
        type="button"
        className="collection-tile__button"
        aria-label={owned ? labelOf(emote) : t("{name}, locked", { name: labelOf(emote) })}
        aria-pressed={owned ? inSlot : undefined}
        aria-keyshortcuts={INSPECT_KEY_SHORTCUT}
        {...hold}
        onClick={owned ? onPick : onPreview}
      />
    </li>
  );
}

/** The preview's sticker: still until Play shows it as a game does, with its sound. */
function usePlayedEmote(emote: EmojiEmoteId | null): { show: EmoteShowState | null; play: () => void } {
  const [show, setShow] = useState<EmoteShowState | null>(null);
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
      const info = emoteShowInfo(DEFAULT_PORTRAIT, emote);
      setShow({ key: seq.current, emote, text: info.text, until: Date.now() + info.holdMs });
      playEmote(getAudioEngine(), DEFAULT_PORTRAIT, emote);
    },
  };
}

type EmoteHandPickerProps = {
  token?: string | null;
  /** Issue #3734: the Cosmetics tab's search, rarity chips, view and sort; every emote without it. */
  browse?: CosmeticsBrowse;
  /** No account answers for what is owned (signed out): the stored hand is shown and edited as it is. */
  unjudged?: boolean;
};

export default function EmoteHandPicker(props: EmoteHandPickerProps): ReactElement {
  return (
    <AccountCosmeticsRead
      token={props.token ?? null}
      loading={<Skeleton variant="panel" label={t("Loading your emotes…")} testId={T.emoteLoading} />}
      failed={(cause, retry) => (
        <LoadFailed
          what={t("Your emotes didn't load.")}
          failure={readFailureOf(cause)}
          onRetry={retry}
          testId={T.emoteFailed}
          retryTestId={T.emoteRetry}
        />
      )}
    >
      <HandPicker {...props} />
    </AccountCosmeticsRead>
  );
}

function HandPicker({ token = null, browse, unjudged = false }: EmoteHandPickerProps): ReactElement {
  const slots = useEmoteSlots();
  const owns = useOwnsAccountCosmetic();
  const picked = handInSlots(slots, unjudged ? undefined : owns);
  // With no pick the slots show the hand a first change starts from.
  const hand = picked ?? DEFAULT_EMOTE_HAND;
  const [at, setAt] = useState(0);
  const [previewing, setPreviewing] = useState<EmojiEmoteId | null>(null);
  const [grant, setGrant] = useState<GrantItem | null>(null);
  const [held, setHeld] = useHeldTokens(COLLECTED.some((cosmetic) => !owns(cosmetic.id)) ? token : null);
  const [shard, setShard] = useShardBar(COLLECTED.some((cosmetic) => cosmetic.chase && !owns(cosmetic.id)) ? token : null);
  const played = usePlayedEmote(previewing);

  const chosen = hand[at];
  const voice = chosen !== undefined && isVoiceEmote(chosen);
  const emoji = voice ? [] : browsedEmoji(owns, browse);
  const shown = previewing === null ? null : cosmeticOf(previewing);
  const shownOwned = previewing !== null && ownsEmote(previewing, owns);
  const tier = shown === null || shownOwned ? null : offerTier(shown, held);
  const barBuys = shown !== null && !shownOwned && shown.chase && shard !== null && shard.points >= shard.size;

  const pick = (emote: EmoteId): void => {
    writeEmoteSlots(slotsOf(withEmoteAt(hand, at, emote)));
  };

  return (
    <div className="emote-hand" data-testid={T.emoteHand} data-picked={String(picked !== null)}>
      <p>
        {picked === null
          ? t("You get eight random emotes each game. Change one below to bring your own instead.")
          : t("You bring these eight emotes into every game. A change counts from your next game.")}
      </p>
      <div className="emote-hand__slots" role="group" aria-label={t("Your emotes")}>
        {hand.map((emote, slot) => {
          const name = EMOTE_SLOTS[slot] ?? "";
          return (
            <button
              key={name}
              type="button"
              className="button-secondary button-toggle emote-hand__slot"
              data-testid={T.emoteSlot(name)}
              data-emote={emote}
              data-kind={isVoiceEmote(emote) ? "voice" : "emoji"}
              aria-label={labelOf(emote)}
              aria-pressed={slot === at}
              onClick={() => {
                setAt(slot);
              }}
            >
              {isVoiceEmote(emote) ? labelOf(emote) : <EmojiArt emoji={emote} />}
            </button>
          );
        })}
      </div>
      <button
        type="button"
        className="button-secondary emote-hand__clear"
        data-testid={T.emoteClear}
        disabled={picked === null}
        onClick={() => {
          writeEmoteSlots({});
        }}
      >
        {t("Random emotes each game")}
      </button>

      <section className="collection-tiles" aria-label={voice ? t("Voice lines") : t("Emoji")}>
        <h3 className="collection-tiles__title">{voice ? t("Voice lines") : t("Emoji")}</h3>
        <p className="settings-hint">
          {voice
            ? t("Your deck's portrait speaks the line.")
            : t("Everyone has the first ones. The rest come from packs, cosmetic packs, tokens and the Chase Shard. Press a locked one, or hold any, to see and hear it.")}
        </p>
        {voice ? (
          <div className="emote-hand__voices">
            {VOICE_EMOTE_IDS.map((emote) => (
              <button
                key={emote}
                type="button"
                className="button-secondary button-toggle emote-hand__voice"
                data-testid={T.emoteOption(emote)}
                data-equipped={String(hand.includes(emote))}
                aria-pressed={chosen === emote}
                onClick={() => {
                  pick(emote);
                }}
              >
                {labelOf(emote)}
              </button>
            ))}
          </div>
        ) : (
          <ul className="collection-tiles__list emote-hand__options">
            {emoji.map((emote) => (
              <EmojiOption
                key={emote}
                emote={emote}
                owned={ownsEmote(emote, owns)}
                inHand={hand.includes(emote)}
                inSlot={chosen === emote}
                onPick={() => {
                  pick(emote);
                }}
                onPreview={() => {
                  setPreviewing(emote);
                }}
              />
            ))}
          </ul>
        )}
      </section>

      {previewing === null ? null : (
        <ItemPreview
          id={shown?.id ?? `emote-${previewing}`}
          name={labelOf(previewing)}
          rarity={shown?.rarity ?? "Free"}
          owned={shownOwned}
          picture={
            <span className="emote-hand__preview">
              {played.show === null ? <EmojiArt emoji={previewing} /> : <EmoteShow key={played.show.key} show={played.show} />}
            </span>
          }
          controls={
            <>
              <button type="button" className="button-secondary emote-hand__play" data-testid={T.emotePlay} onClick={played.play}>
                {t("Play the emote")}
              </button>
              {shown === null ? null : (
                <p className="collection-preview__meta" data-testid={T.emoteEarn}>
                  {earnWords(shown)}
                </p>
              )}
            </>
          }
          offer={
            shown === null || token === null || held === null || (tier === null && !barBuys) ? null : (
              <>
                {tier === null ? null : (
                  <TokenOffer
                    key={shown.id}
                    token={token}
                    spend={{ kind: "cosmetic", tier, cosmeticId: shown.id }}
                    held={held}
                    name={cosmeticName(shown.id)}
                    onRedeemed={setHeld}
                    onReveal={setGrant}
                  />
                )}
                {barBuys ? (
                  <TokenOffer
                    key={`${shown.id}-shard`}
                    token={token}
                    spend={{ kind: "chase", cosmeticId: shown.id }}
                    held={held}
                    name={cosmeticName(shown.id)}
                    onBar={setShard}
                    onReveal={setGrant}
                  />
                ) : null}
              </>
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
    </div>
  );
}
