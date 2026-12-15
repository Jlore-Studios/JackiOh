// The Field guide (§9.10, R2205002): every mechanic the lessons let a player find, in lesson order, each
// met one with its rule, each unmet one as "?" under its lesson. The dialog gives focus back to its opener.

import { useRef, useState, type ReactElement } from "react";
import { createPortal } from "react-dom";

import { Dialog } from "../game/Dialog.tsx";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { ruleSentence } from "./coach.ts";
import { FIELD_GUIDE } from "./discoveries.ts";
import { lessonById } from "./lessons.ts";
import { fieldGuideOf, useTutorialProgress } from "./progress.ts";
import { tutorialTestid } from "./testids.ts";
import "./tutorial.css";

/** R711000: the Field guide button's count, grouped as every other amount the client prints. */
export function fieldGuideLabel(found: number, total: number): string {
  return t("Field guide {found}/{total}", { found: formatNumber(found), total: formatNumber(total) });
}

function FieldGuideDialog({ met, onClose }: { met: readonly string[]; onClose(): void }): ReactElement {
  // R3221000: drawn through Dialog.tsx, whose ✕ takes the focus and whose keys (R2126000 adds no key
  // handler on a board route) close it on Escape, Back and the scrim, keeping Tab inside.
  return (
    <Dialog
      role="dialog"
      testid={tutorialTestid.fieldGuide}
      closeTestid={tutorialTestid.fieldGuideClose}
      className="field-guide"
      title={t("Field guide")}
      description={t("{found} of {total} found", { found: formatNumber(met.length), total: formatNumber(FIELD_GUIDE.length) })}
      onClose={onClose}
      actions={[]}
    >
      <ul className="field-guide__entries">
        {FIELD_GUIDE.map((entry) => {
          const found = met.includes(entry.id);
          const lesson = lessonById(entry.lesson);
          return (
            <li
              key={entry.id}
              className="field-guide__entry"
              data-testid={tutorialTestid.fieldGuideEntry(entry.id)}
              data-found={found ? "true" : "false"}
            >
              {found ? (
                <>
                  <strong className="field-guide__name">{t(entry.name)}</strong>
                  <span className="field-guide__rule">{ruleSentence(entry)}</span>
                </>
              ) : (
                <>
                  <strong className="field-guide__name" aria-label={t("Not found yet")}>
                    ?
                  </strong>
                  <span className="field-guide__rule">
                    {lesson === undefined
                      ? t("Not found yet")
                      : t("Waiting in lesson {number}: {title}", { number: formatNumber(lesson.number), title: t(lesson.title) })}
                  </span>
                </>
              )}
            </li>
          );
        })}
      </ul>
    </Dialog>
  );
}

export function FieldGuideButton({ testid, compact = false }: { testid: string; compact?: boolean }): ReactElement {
  useLocale();
  const progress = useTutorialProgress();
  const met = fieldGuideOf(progress);
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const label = fieldGuideLabel(met.length, FIELD_GUIDE.length);
  return (
    <>
      <button
        ref={button}
        type="button"
        className="field-guide-button"
        data-testid={testid}
        aria-haspopup="dialog"
        aria-label={label}
        onClick={() => {
          setOpen(true);
        }}
      >
        <span aria-hidden="true">{compact ? t("Guide") : label}</span>
      </button>
      {/* On the page itself: the HUD it opens from is a containing block that would clip it. */}
      {open
        ? createPortal(
            <FieldGuideDialog
              met={met}
              onClose={() => {
                setOpen(false);
                button.current?.focus();
              }}
            />,
            document.body,
          )
        : null}
    </>
  );
}
