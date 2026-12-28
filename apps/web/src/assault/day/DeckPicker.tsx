// The deck one Assault attempt carries: a saved deck, a practice preset or the week's Assault deck (`dayDeck`). The validator
// supplies every refusal.

import { useMemo, type ReactElement } from "react";

import { DECK_SIZE } from "@jackioh/engine/config";
import type { AssaultDeckSource } from "@jackioh/run";

import { TryAgainButton } from "../../auth/AccountError.tsx";
import { formatNumber, t, together, useLocale } from "../../i18n/i18n.ts";
import { loginPath, paths } from "../../net/navigate.ts";
import {
  PRACTICE_PRESETS,
  isPlayableSavedDeck,
  presetById,
  savedDeckRefusal,
  type PracticeSavedDeck,
} from "../../practice/decks.ts";
import { DeckPreview } from "../../practice/DeckPreview.tsx";
import type { SavedDecks } from "../../practice/PracticeSetup.tsx";
import { followInApp } from "../../routes/nav.tsx";
import { assaultDayDeck, registeredCatalog } from "../../wasm/index.ts";
import type { AssaultLooks } from "../store.ts";
import { assaultTestid } from "../testids.ts";

export type AssaultDeckChoice = {
  key: string;
  cards: readonly string[];
  source: AssaultDeckSource;
  /** R9486000: a saved deck's own portrait, playmat, backdrop and card back. */
  looks?: AssaultLooks;
};

export function dayDeckChoice(date: string): AssaultDeckChoice {
  return { key: `day:${date}`, cards: assaultDayDeck(date), source: "dayDeck" };
}

const PRESET_KEY_PREFIX = "preset:";
const SAVED_KEY_PREFIX = "saved:";

/** Worked out when drawn, never stored, so a language switch never leaves it stale (R711000, #6312). A saved
 *  deck's name is the owner's own words and never passes through `t()`. */
function deckChoiceName(choice: AssaultDeckChoice, saved: SavedDecks): string {
  if (choice.source === "dayDeck") return t("This week's Assault deck");
  if (choice.source === "preset") {
    const preset = presetById(choice.key.slice(PRESET_KEY_PREFIX.length));
    return preset === undefined ? choice.key : t(preset.name);
  }
  const index = Number(choice.key.slice(SAVED_KEY_PREFIX.length));
  if (saved.kind === "ready" && Number.isInteger(index)) {
    const deck = saved.decks[index];
    if (deck !== undefined) return deck.name;
  }
  return choice.key;
}

type DeckPickerProps = {
  date: string;
  saved: SavedDecks;
  choice: AssaultDeckChoice;
  onChange(choice: AssaultDeckChoice): void;
};

function savedReason(deck: PracticeSavedDeck): string | null {
  const refusal = savedDeckRefusal(deck);
  if (refusal !== null) return t(refusal);
  if (isPlayableSavedDeck(deck)) return null;
  return t("{count} of {total} cards, not complete", {
    count: formatNumber(deck.cards.length),
    total: formatNumber(DECK_SIZE),
  });
}

function SavedChoices({ saved, choice, onChange }: Omit<DeckPickerProps, "date">): ReactElement {
  let body: ReactElement;
  switch (saved.kind) {
    case "ready":
      body = (
        <div className="assault-deck-options">
          {saved.decks.map((deck, index) => {
            const reason = savedReason(deck);
            const option: AssaultDeckChoice = {
              key: `saved:${String(index)}`,
              cards: deck.cards,
              source: "saved",
              looks: { portrait: deck.portrait ?? null, cosmetics: deck.cosmetics ?? null },
            };
            return (
              <label key={option.key} className="assault-deck-option" data-disabled={reason === null ? undefined : "true"}>
                <input
                  type="radio"
                  name="assault-deck"
                  checked={choice.key === option.key}
                  disabled={reason !== null}
                  data-testid={assaultTestid.option("saved", index)}
                  onChange={() => {
                    onChange(option);
                  }}
                />
                <span>
                  <span>{deck.name}</span>
                  {reason === null ? null : <span className="assault-deck-reason">{reason}</span>}
                </span>
              </label>
            );
          })}
        </div>
      );
      break;
    case "anonymous": {
      const to = loginPath();
      const [sentence = "", signIn = ""] = together("{signIn} and save a deck to bring one of your own decks.", "Sign in");
      const [before = "", after = ""] = sentence.split("{signIn}");
      body = (
        <p>
          {before}
          <a href={to} onClick={followInApp(to)}>{signIn}</a>
          {after}
        </p>
      );
      break;
    }
    case "checking":
      body = <p>{t("Looking for your saved decks…")}</p>;
      break;
    case "inactive":
      body = <p>{t("Your saved decks show up once your account is active.")}</p>;
      break;
    case "none": {
      const [sentence = "", decks = ""] = together("Save a deck in {decks} to play one of your own decks here.", "Decks");
      const [before = "", after = ""] = sentence.split("{decks}");
      body = (
        <p>
          {before}
          <a href={paths.decks} onClick={followInApp(paths.decks)}>{decks}</a>
          {after}
        </p>
      );
      break;
    }
    case "unavailable":
      body =
        saved.retry === undefined ? (
          <p>{t("Your saved decks didn't load. The other decks still play.")}</p>
        ) : (
          <p>
            {t("Your saved decks didn't load. The other decks still play.")}{" "}
            <TryAgainButton
              retryAfterMs={saved.retryAfterMs}
              onRetry={saved.retry}
              testId={assaultTestid.savedRetry}
            />
          </p>
        );
      break;
  }
  return (
    <fieldset className="assault-block" data-testid={assaultTestid.deckSaved}>
      <legend>{t("Saved decks")}</legend>
      {body}
    </fieldset>
  );
}

/** What the deck is, in a line: the week's deck, a preset's own words, or a saved deck. */
function deckChoiceIdentity(choice: AssaultDeckChoice): string {
  if (choice.source === "dayDeck") return t("The same deck for everyone this week.");
  if (choice.source === "preset") {
    const preset = presetById(choice.key.slice(PRESET_KEY_PREFIX.length));
    return preset === undefined ? "" : t(preset.identity);
  }
  return t("One of your saved decks, exactly as you saved it.");
}

export function DeckPicker({ date, saved, choice, onChange }: DeckPickerProps): ReactElement {
  useLocale();
  const day = useMemo(() => dayDeckChoice(date), [date]);
  return (
    <section className="assault-picker">
      <h2>{t("Choose your deck")}</h2>
      <SavedChoices saved={saved} choice={choice} onChange={onChange} />
      <fieldset className="assault-block" data-testid={assaultTestid.deckPreset}>
        <legend>{t("Practice decks")}</legend>
        <div className="assault-deck-options">
          {PRACTICE_PRESETS.map((preset, index) => {
            const option: AssaultDeckChoice = {
              key: `preset:${preset.id}`,
              cards: preset.cards,
              source: "preset",
            };
            return (
              <label key={preset.id} className="assault-deck-option">
                <input
                  type="radio"
                  name="assault-deck"
                  checked={choice.key === option.key}
                  data-testid={assaultTestid.option("preset", index)}
                  onChange={() => {
                    onChange(option);
                  }}
                />
                <span>{t(preset.name)}</span>
              </label>
            );
          })}
        </div>
      </fieldset>
      <fieldset className="assault-block" data-testid={assaultTestid.deckDay}>
        <legend>{t("Weekly deck")}</legend>
        <label className="assault-deck-option">
          <input
            type="radio"
            name="assault-deck"
            checked={choice.key === day.key}
            data-testid={assaultTestid.option("day", 0)}
            onChange={() => {
              onChange(day);
            }}
          />
          <span>
            <span>{deckChoiceName(day, saved)}</span>
            <span className="assault-deck-reason">{t("The same deck for everyone this week.")}</span>
          </span>
        </label>
      </fieldset>
      <DeckPreview
        title={deckChoiceName(choice, saved)}
        identity={deckChoiceIdentity(choice)}
        cards={choice.cards}
        defs={registeredCatalog()}
        defsFailed={false}
      />
    </section>
  );
}
