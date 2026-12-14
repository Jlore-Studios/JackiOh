// R3887000: /stats' "Plain text" button (the Segmented's look, R3324003) and a card as plain text: its name, cost,
// type and tags, Attack and Health, rules text and Radiant text, from the face model (#3106) through `RulesText`, so
// terms and Radiant marks print as they do everywhere else. Kept on the device apart from "Show card text"; it never
// writes the Full-art cards setting or touches a game. Rule 7: presentation of the public catalog only.

import { useMemo, useState, type ReactElement } from "react";

import type { CardDef } from "@jackioh/shared";

import { readerName } from "../cards/chinese.ts";
import { faceModel, type FaceModel } from "../cards/model.ts";
import { RulesText } from "../cards/RulesText.tsx";
import { t, useLocale } from "../i18n/i18n.ts";
import { setStored } from "../net/storage.ts";
import { useKeptNotice } from "../settings/StorageNotice.tsx";
import { statsTestid } from "./testids.ts";

import "./plainText.css";

/** R3887000: the localStorage key holding "1" while the page prints its cards as plain text. */
export const PLAIN_TEXT_KEY = "jackioh.plainText";

/** R6984000: the choice storage refused to keep, and what storage held then (`undefined`: unreadable). */
let fallback: { value: boolean; raw: string | null | undefined } | null = null;

const listeners = new Set<() => void>();

function notify(): void {
  for (const listener of [...listeners]) listener();
}

function onStorage(event: StorageEvent): void {
  // A null key is another tab's `localStorage.clear()`.
  if (typeof event.key === "string" && event.key !== PLAIN_TEXT_KEY) return;
  notify();
}

/** `null` when empty, `undefined` when storage is unusable. */
function readRaw(): string | null | undefined {
  try {
    return window.localStorage.getItem(PLAIN_TEXT_KEY);
  } catch {
    return undefined;
  }
}

export function readPlainText(): boolean {
  const raw = readRaw();
  if (fallback !== null) {
    // A refused write holds for the page until storage holds something else.
    if (raw === undefined || raw === fallback.raw) return fallback.value;
    fallback = null;
  }
  return raw === "1";
}

/** R6984000: keeps the new choice on the device (in memory where it cannot), remembering a refusal. */
function persistPlainText(next: boolean): void {
  fallback = setStored(PLAIN_TEXT_KEY, next ? "1" : "0") ? null : { value: next, raw: readRaw() };
  notify();
}

export type PlainText = { shown: boolean; toggle: () => void };

export function usePlainText(): PlainText {
  const [shown, setShown] = useState(readPlainText);
  return {
    shown,
    toggle: () => {
      const next = !shown;
      // R6984000: the refusal is remembered, so the button that was pressed can say so.
      persistPlainText(next);
      setShown(next);
    },
  };
}

export function subscribePlainText(listener: () => void): () => void {
  listeners.add(listener);
  // The DOM keeps one listener however many subscribe.
  window.addEventListener("storage", onStorage);
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0) window.removeEventListener("storage", onStorage);
  };
}

/** R6984000: whether the device refused the in-memory choice; reading heals one storage has since replaced. */
export function isPlainTextUnsaved(): boolean {
  readPlainText();
  return fallback !== null;
}

/** R6984000: keeps the refused choice again (never a reset to off); false while storage still refuses. */
export function retryPlainTextPersist(): boolean {
  if (!isPlainTextUnsaved() || fallback === null) return true;
  if (setStored(PLAIN_TEXT_KEY, fallback.value ? "1" : "0")) fallback = null;
  notify();
  return fallback === null;
}

/** Test seam: drops a refused write and its listeners. */
export function resetPlainTextForTests(): void {
  fallback = null;
  listeners.clear();
  window.removeEventListener("storage", onStorage);
}

export function PlainTextButton({ shown, onToggle }: { shown: boolean; onToggle: () => void }): ReactElement {
  // R6984000: the notice when the device refused to keep this button's flip, with Try again.
  const kept = useKeptNotice({
    subscribe: subscribePlainText,
    isUnsaved: isPlainTextUnsaved,
    retryPersist: retryPlainTextPersist,
    testId: `storage-notice-${statsTestid.plainTextToggle}`,
    retryTestId: `storage-retry-${statsTestid.plainTextToggle}`,
  });
  const press = (): void => {
    onToggle();
    kept.afterWrite();
  };
  // R6984000: beside the pressed button, never inside the Segmented's look; nothing renders
  // until this button's own refused write arms it.
  return (
    <>
      <div className="segmented">
        <button
          type="button"
          className={`segmented__item stats-view-btn ${shown ? "segmented__item--selected" : ""}`}
          data-testid={statsTestid.plainTextToggle}
          aria-pressed={shown}
          title={t("Every card prints as plain text, with no face")}
          onClick={press}
        >
          {t("Plain text")}
        </button>
      </div>
      {kept.notice}
    </>
  );
}

function FaceLines({ face, label, typeLine }: { face: FaceModel; label?: string; typeLine?: string }): ReactElement {
  return (
    <div className="plain-card__face" data-face={face.radiant ? "radiant" : "base"}>
      {label === undefined ? null : <p className="plain-card__label">{label}</p>}
      {typeLine === undefined ? null : <p className="plain-card__line">{typeLine}</p>}
      {face.stats === null ? null : (
        <p className="plain-card__stats">
          {`${t("Attack")} ${face.stats.attack} · ${t("Health")} ${face.stats.health}`}
        </p>
      )}
      {face.text.full === "" ? null : (
        <p className="plain-card__text">
          <RulesText rich={face.text} />
        </p>
      )}
      {face.creditsLine === "" ? null : <p className="plain-card__text">{face.creditsLine}</p>}
    </div>
  );
}

/**
 * R3887000: a catalog card as plain text: name, cost, type and tags, its base face, then its Radiant face (its own
 * type when that differs). A printed face has no gained line or grants.
 */
export function PlainCard({ def }: { def: CardDef }): ReactElement {
  const locale = useLocale();
  const { base, radiant } = useMemo(() => {
    void locale;
    return {
      base: faceModel({ defId: def.id, def, radiant: false }),
      radiant: faceModel({ defId: def.id, def, radiant: true }),
    };
  }, [def, locale]);
  return (
    <div className="plain-card" data-testid={statsTestid.plainCard} data-card-id={def.id}>
      <p className="plain-card__head">
        <strong className="plain-card__name">{readerName(def)}</strong>
        <span className="plain-card__cost">{`${t("Cost")} ${base.cost.text}`}</span>
      </p>
      <p className="plain-card__line">{[base.typeLine, ...base.tagChips.map((chip) => chip.full)].join(" · ")}</p>
      <FaceLines face={base} />
      <FaceLines
        face={radiant}
        label={t("Radiant")}
        typeLine={radiant.typeLine !== base.typeLine ? radiant.typeLine : undefined}
      />
    </div>
  );
}
