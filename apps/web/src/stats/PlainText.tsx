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
import { getStored, setStored } from "../net/storage.ts";
import { statsTestid } from "./testids.ts";

import "./plainText.css";

/** R3887000: the localStorage key holding "1" while the page prints its cards as plain text. */
export const PLAIN_TEXT_KEY = "jackioh.plainText";

export function readPlainText(): boolean {
  return getStored(PLAIN_TEXT_KEY) === "1";
}

export type PlainText = { shown: boolean; toggle: () => void };

export function usePlainText(): PlainText {
  const [shown, setShown] = useState(readPlainText);
  return {
    shown,
    toggle: () => {
      const next = !shown;
      setStored(PLAIN_TEXT_KEY, next ? "1" : "0");
      setShown(next);
    },
  };
}

export function PlainTextButton({ shown, onToggle }: { shown: boolean; onToggle: () => void }): ReactElement {
  return (
    <div className="segmented">
      <button
        type="button"
        className={`segmented__item stats-view-btn ${shown ? "segmented__item--selected" : ""}`}
        data-testid={statsTestid.plainTextToggle}
        aria-pressed={shown}
        title={t("Every card prints as plain text, with no face")}
        onClick={onToggle}
      >
        {t("Plain text")}
      </button>
    </div>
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
