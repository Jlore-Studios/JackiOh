// Practice setup (§9.9); AI tiers derive from `AI_DIFFICULTY` (rule 9). R1373, R924000: only the player's
// Random deck can lean toward a set. R6372000: it also takes the Format picker, which holds both decks and the
// game's pools to one format. R2882000: Play today's deal starts the UTC day's deal.

import { useId, useState, type FormEvent, type ReactElement } from "react";
import { createPortal } from "react-dom";

import {
  AI_DIFFICULTY,
  DECK_SIZE,
  DIFFICULTIES,
  DRAWS_PER_TURN,
  HUMAN_HANDICAP,
  type Difficulty,
  type Handicap,
} from "@jackioh/engine/config";

import { FORMAT_ALL, leanInFormat, type CardDefs, type FormatPick, type LeanPick } from "@jackioh/shared";

import { TryAgainButton } from "../auth/AccountError.tsx";
import { FormatPicker } from "../game/FormatPicker.tsx";
import { LeanSetPicker } from "../game/LeanNewest.tsx";
import { formatNumber, t, together } from "../i18n/i18n.ts";
import { cardsWord } from "../game/countWords.ts";
import { loginPath, paths } from "../net/navigate.ts";
import { useTimeToReset } from "../resetClock.ts";
import { followInApp } from "../routes/nav.tsx";
import { useToastClearance } from "../toast/Toast.tsx";
import { DeckPreview } from "./DeckPreview.tsx";
import {
  deckChoiceFromValue,
  deckOptions,
  isPlayableSavedDeck,
  presetById,
  randomDeckIdentity,
  savedDeckOf,
  savedDeckRefusal,
  savedDeckValueOf,
  type PracticeSavedDeck,
} from "./decks.ts";
import type { PracticeDeckChoice } from "./protocol.ts";
import { practiceTestid } from "./testids.ts";
import { DIFFICULTY_LABEL, DIFFICULTY_TAGLINE, TierCrest } from "./Tier.tsx";
import "./practice.css";

/** The random deck's pick (R1373, R924000), the sandbox (R923000). */
export type PracticeSetupChoice = {
  difficulty: Difficulty;
  deck: PracticeDeckChoice;
  /** R9143000: a saved deck's id, which the setup remembers in place of `deck`. */
  deckId?: string;
  leanSet?: LeanPick | null;
  /** R6372000: the Format pick, remembered whichever deck was picked; sent only with a Random deck. */
  format?: FormatPick;
  sandbox?: boolean;
  /** R2882000: today's deal on `difficulty` and `leanSet`; never a sandbox. */
  dailyDeal?: true;
};

/** What the account offers the deck picker: a signed-in player is never told to sign in. */
export type SavedDecks =
  | { kind: "anonymous" }
  | { kind: "checking" }
  /** Not active yet (an invite code is owed) or may not play. */
  | { kind: "inactive" }
  | { kind: "none" }
  /** `retry` reads them again (#1691) after `retryAfterMs`, a rate limit's wait (R192). */
  | { kind: "unavailable"; retry?: () => void; retryAfterMs?: number }
  /** `GET /api/decks`'s decks, oldest first (R250). */
  | { kind: "ready"; decks: readonly PracticeSavedDeck[] };

/** The picker's value, or (R9143000) a saved deck's id, which then decides. */
type DeckPick = { deck: string; deckId?: string };

type PracticeSetupProps = {
  saved: SavedDecks;
  initial: DeckPick & { difficulty: Difficulty; leanSet?: LeanPick | null; format?: FormatPick };
  /** Null while it loads or when it could not be read. */
  defs: CardDefs | null;
  defsFailed: boolean;
  /** #1691: asks for the catalog again. */
  onRetryDefs?: () => void;
  onStart(choice: PracticeSetupChoice): void;
  /** R7326001: the dock under the scrolling region for Start game; without one Start ends the form. */
  dock?: HTMLElement | null;
};

function savedHint(saved: SavedDecks): ReactElement | null {
  switch (saved.kind) {
    case "ready": {
      // §9.9: name each complete deck the worker would refuse, and where to fix it.
      const reasons = saved.decks.map((deck) => savedDeckRefusal(deck)).filter((reason): reason is string => reason !== null);
      if (reasons.length === 0) return null;
      const [sentence = "", decks = ""] = together(
        reasons.length === 1 ? "Fix it in {decks} to play it here." : "Fix them in {decks} to play them here.",
        "Decks",
      );
      const [before = "", after = ""] = sentence.split("{decks}");
      return (
        <>
          {reasons.map((reason) => `${t(reason)} `).join("")}
          {before}
          <a href={paths.decks} onClick={followInApp(paths.decks)}>{decks}</a>
          {after}
        </>
      );
    }
    case "anonymous": {
      const to = loginPath();
      const [sentence = "", signIn = ""] = together("{signIn} and save a deck to play one of your own decks here.", "Sign in");
      const [before = "", after = ""] = sentence.split("{signIn}");
      return (
        <>
          {before}
          <a href={to} onClick={followInApp(to)}>{signIn}</a>
          {after}
        </>
      );
    }
    case "checking":
      return <>{t("Looking for your saved decks…")}</>;
    case "inactive":
      return <>{t("Your saved decks show up here once your account is active.")}</>;
    case "none": {
      // Split around the link, so English keeps the text nodes it always had.
      const [sentence = "", decks = ""] = together("Save a deck in {decks} to play one of your own decks here.", "Decks");
      const [before = "", after = ""] = sentence.split("{decks}");
      return (
        <>
          {before}
          <a href={paths.decks} onClick={followInApp(paths.decks)}>{decks}</a>
          {after}
        </>
      );
    }
    case "unavailable":
      return (
        <>
          {t("Your saved decks didn't load. The decks above still play.")}
          {saved.retry === undefined ? null : (
            <>
              {" "}
              <TryAgainButton retryAfterMs={saved.retryAfterMs} onRetry={saved.retry} testId={practiceTestid.savedRetry} />
            </>
          )}
        </>
      );
  }
}

function previewFor(
  choice: PracticeDeckChoice,
  saved: readonly PracticeSavedDeck[] | null,
): { title: string; identity: string; cards: readonly string[] | null } {
  switch (choice.kind) {
    case "random":
      return { title: t("Random deck"), identity: randomDeckIdentity(), cards: null };
    case "preset": {
      const preset = presetById(choice.id);
      return preset === undefined
        ? { title: choice.id, identity: "", cards: null }
        : { title: t(preset.name), identity: t(preset.identity), cards: preset.cards };
    }
    case "saved":
      return {
        title: saved?.[choice.index - 1]?.name ?? t("Saved deck {n}", { n: formatNumber(choice.index) }),
        identity: t("One of your saved decks, exactly as you saved it."),
        cards: choice.cards,
      };
  }
}

function cardCount(count: number): string {
  return cardsWord(count);
}

/** A saved deck's name is its player's own and stays as written. */
function optionLabel(value: string, label: string, saved: readonly PracticeSavedDeck[] | null): string {
  const deck = savedDeckOf(value, saved);
  if (deck === undefined) return t(label);
  if (savedDeckRefusal(deck) !== null) return t("{name} (needs a fix)", { name: deck.name });
  if (isPlayableSavedDeck(deck)) return deck.name;
  return t("{name} ({count} of {total} cards, not complete)", {
    name: deck.name,
    count: formatNumber(deck.cards.length),
    total: formatNumber(DECK_SIZE),
  });
}

type TierStat = { key: string; label: string; value: string; ahead: boolean };

function tierStats(handicap: Handicap): TierStat[] {
  const human = HUMAN_HANDICAP;
  return [
    {
      key: "deck",
      label: t("Deck"),
      value: cardCount(handicap.deckSize),
      ahead: handicap.deckSize !== human.deckSize,
    },
    {
      key: "mana",
      label: t("Mana"),
      value:
        handicap.manaBonus > 0
          ? t("+{bonus}, up to {cap}", { bonus: formatNumber(handicap.manaBonus), cap: formatNumber(handicap.manaCap) })
          : t("up to {cap}", { cap: formatNumber(handicap.manaCap) }),
      ahead: handicap.manaBonus !== human.manaBonus || handicap.manaCap !== human.manaCap,
    },
    {
      key: "hand",
      label: t("Opening hand"),
      value:
        handicap.extraOpeningCards > 0
          ? `+${cardsWord(handicap.extraOpeningCards)}`
          : t("as yours"),
      ahead: handicap.extraOpeningCards !== human.extraOpeningCards,
    },
    {
      key: "draws",
      label: t("Draws"),
      value: t("{count} per turn", { count: formatNumber(DRAWS_PER_TURN + handicap.extraDrawsPerTurn) }),
      ahead: handicap.extraDrawsPerTurn !== human.extraDrawsPerTurn,
    },
  ];
}

/** When today's deal turns over, and that it earns nothing (R2882000, R9987002). */
function DealNote(): ReactElement {
  return <>{t("New deal in {time}. No Jlore or XP.", { time: useTimeToReset("day") })}</>;
}

export function PracticeSetup({
  saved,
  initial,
  defs,
  defsFailed,
  onRetryDefs,
  onStart,
  dock = null,
}: PracticeSetupProps): ReactElement {
  const [difficulty, setDifficulty] = useState<Difficulty>(initial.difficulty);
  const [pick, setPick] = useState<DeckPick>(initial);
  const [lean, setLean] = useState<LeanPick | null>(initial.leanSet ?? null);
  const [format, setFormat] = useState<FormatPick>(initial.format ?? FORMAT_ALL);
  const [sandbox, setSandbox] = useState(false);
  const baseId = useId();
  const formId = `${baseId}-form`;
  // R7325000: the toasts' stack sits above Start's dock.
  const clearOfToasts = useToastClearance("bottom");

  const savedDecks = saved.kind === "ready" ? saved.decks : null;
  const options = deckOptions(savedDecks);
  // R9143000: an id is looked up in the list as it now stands, on every render, so a list that arrives late never
  // overwrites a pick. A deck that is gone, not complete, refused or not loaded falls back to random.
  const wanted = pick.deckId === undefined ? pick.deck : savedDeckValueOf(pick.deckId, savedDecks);
  const selected = options.find((option) => option.value === wanted && !option.disabled)?.value ?? "random";
  const picked: PracticeDeckChoice = deckChoiceFromValue(selected, savedDecks) ?? { kind: "random" };
  // R6372000: a remembered lean outside the format reads as none and is kept, so All sets restores it.
  const dealtLean = leanInFormat(lean, format);
  const choice: PracticeDeckChoice =
    picked.kind === "random" && dealtLean !== null ? { kind: "random", leanSet: dealtLean } : picked;
  const preview = previewFor(choice, savedDecks);
  const hint = savedHint(saved);
  const chosenId = savedDeckOf(selected, savedDecks)?.id;
  const chosen = { difficulty, deck: choice, ...(chosenId === undefined ? {} : { deckId: chosenId }), leanSet: lean, format };

  function submit(event: FormEvent<HTMLFormElement>): void {
    event.preventDefault();
    onStart({ ...chosen, ...(sandbox ? { sandbox: true } : {}) });
  }

  /** R2882000: today's deal; the deck picked is only remembered. */
  function startDailyDeal(): void {
    onStart({ ...chosen, dailyDeal: true });
  }

  const start = (
    <button type="submit" form={formId} className="practice-play button-primary" data-testid={practiceTestid.start} ref={clearOfToasts}>
      {t("Start game")}
    </button>
  );

  return (
    <form id={formId} className="practice-setup" data-testid={practiceTestid.setup} onSubmit={submit}>
      <fieldset className="practice-setup__difficulties">
        <legend className="practice-setup__legend">
          <h2 className="section-heading">{t("Choose your opponent")}</h2>
        </legend>
        <div className="practice-tiers">
          {DIFFICULTIES.map((d) => {
            const nameId = `${baseId}-${d}-name`;
            const statsId = `${baseId}-${d}-stats`;
            return (
              <label key={d} className="practice-tier" data-tier={d} data-selected={difficulty === d ? "true" : "false"}>
                <input
                  className="practice-tier__radio"
                  type="radio"
                  name="practice-difficulty"
                  value={d}
                  checked={difficulty === d}
                  onChange={() => {
                    setDifficulty(d);
                  }}
                  aria-labelledby={nameId}
                  aria-describedby={statsId}
                  data-testid={practiceTestid.difficulty(d)}
                />
                <span className="practice-tier__socket" aria-hidden="true" />
                <span className="practice-tier__crest">
                  <TierCrest tier={d} />
                </span>
                <span className="practice-tier__heading">
                  <span className="practice-tier__name" id={nameId}>
                    {t(DIFFICULTY_LABEL[d])}
                  </span>
                  <span className="practice-tier__tagline">{t(DIFFICULTY_TAGLINE[d])}</span>
                </span>
                <span className="practice-tier__stats" id={statsId}>
                  {tierStats(AI_DIFFICULTY[d]).map((stat) => (
                    <span key={stat.key} className="practice-tier__stat" data-ahead={stat.ahead ? "true" : "false"}>
                      <span className="practice-tier__stat-label">{stat.label}</span>{" "}
                      <span className="practice-tier__stat-value">{stat.value}</span>
                    </span>
                  ))}
                </span>
              </label>
            );
          })}
        </div>
      </fieldset>

      <div className="practice-setup__footer">
        <div className="practice-setup__deck">
          <h2 className="section-heading">
            <label className="practice-setup__deck-label" htmlFor={`${baseId}-deck`}>
              {t("Your deck")}
            </label>
          </h2>
          <span className="practice-select">
            <select
              id={`${baseId}-deck`}
              data-testid={practiceTestid.deck}
              value={selected}
              onChange={(event) => {
                const { value } = event.target;
                const id = savedDeckOf(value, savedDecks)?.id;
                setPick(id === undefined ? { deck: value } : { deck: value, deckId: id });
              }}
            >
              {options.map((option) => (
                <option key={option.value} value={option.value} disabled={option.disabled}>
                  {optionLabel(option.value, option.label, savedDecks)}
                </option>
              ))}
            </select>
          </span>
          {hint === null ? null : (
            <p className="practice-setup__hint" data-testid={practiceTestid.deckHint}>
              {hint}
            </p>
          )}
          {choice.kind === "random" ? (
            <>
              <FormatPicker value={format} testid={practiceTestid.format} onChange={setFormat} />
              <LeanSetPicker value={lean} testid={practiceTestid.leanNewest} onChange={setLean} format={format} />
            </>
          ) : null}
          <DeckPreview
            title={preview.title}
            identity={preview.identity}
            cards={preview.cards}
            defs={defs}
            defsFailed={defsFailed}
            onRetry={onRetryDefs}
          />
        </div>

        <label className="practice-setup__sandbox">
          <input
            type="checkbox"
            data-testid={practiceTestid.sandbox}
            checked={sandbox}
            aria-describedby={`${baseId}-sandbox-note`}
            onChange={(event) => setSandbox(event.currentTarget.checked)}
          />
          <span>
            <span className="practice-setup__sandbox-label">{t("Sandbox")}</span>
            <span className="practice-setup__sandbox-note" id={`${baseId}-sandbox-note`}>
              {t("Spawn any card. Not counted.")}
            </span>
          </span>
        </label>

        <div className="practice-setup__daily">
          <button
            type="button"
            className="practice-daily"
            data-testid={practiceTestid.dailyDeal}
            aria-describedby={`${baseId}-daily-note`}
            onClick={startDailyDeal}
          >
            {t("Play today's deal")}
          </button>
          <span className="practice-setup__sandbox-note" id={`${baseId}-daily-note`}>
            <DealNote />
          </span>
        </div>

        {dock === null ? start : createPortal(start, dock)}
      </div>
    </form>
  );
}
