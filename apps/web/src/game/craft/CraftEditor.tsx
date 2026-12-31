import { useEffect, useRef, useState } from "react";

import type { ActionBody } from "@jackioh/shared";

import type {
  CardDef,
  CardType,
  CraftEffect,
  CraftHatKind,
  CraftMode,
  CraftRecipe,
  CraftVerb,
  Keyword,
  PendingOption,
  PendingPromptView,
} from "../../wire/index.ts";
import {
  CRAFT_ADJECTIVES,
  CRAFT_HAT_PRICES,
  CRAFT_KEYWORD_PRICES,
  CRAFT_MAX_N,
  CRAFT_NOUNS,
  CRAFT_VERB_PRICES,
} from "../../wire/engineConfig.ts";
import { craftPreview } from "../../wire/engine.ts";
import { PHONE_SHEET_QUERY } from "../../breakpoints.ts";
import { CardFace, useInspectTrigger } from "../../cards/index.ts";
import { readerTerms } from "../../cards/chinese.ts";
import { formatNumber, t, useLocale } from "../../i18n/i18n.ts";
import { linesWord, pointsWord } from "../countWords.ts";
import { testid } from "../contract.ts";
import { useFaceModel } from "../faces.ts";
import { queryList } from "../mediaQuery.ts";
import { PromptCountdown } from "../PromptCountdown.tsx";
import { useKept } from "../useKept.ts";

import {
  HAT_LABELS,
  VERB_LABELS,
  addEffect,
  addHat,
  blankRecipe,
  frameOf,
  moveEffect,
  offeredHats,
  offeredKeywords,
  offeredVerbs,
  removeEffect,
  removeHat,
  setEffectSlot,
  setType,
  stepKeywordN,
  stepN,
  stepStat,
  takesHat,
  takesKeyword,
  toggleKeyword,
} from "./recipe.ts";
import { codeWord, parseRecipeText, recipeText } from "./recipeText.ts";
import "./craft.css";

/** ME-CRAFT (Meditative #17, R880–R883): the Scratch-style block editor. The meters and the face
 * are the engine's own `craftPreview`, so the client decides nothing (CLAUDE.md rule 7). The turn
 * clock keeps running while the player crafts (R79): this is an answer like any other, and the
 * opponent sees only that a prompt is open. Every drag has a click, tap and keyboard equivalent.
 *
 * The prompt's `craftMode` (Meditative+, #1182) changes the frame, never the rules: `potion` and
 * `hugePotion` pin a Spell whose one hat is its When cast (Jazakus and Jazakus Prime, R1182000,
 * R1182001, R1563008), with no type or hat palette; `scratch` opens a code editor, the recipe typed
 * as text (R1563010, Scratch Pad, R1182002). The verdict is the engine's on the answer, its frame
 * and offer included. */

const TYPES: readonly CardType[] = ["Unit", "Spell", "Field Spell", "Trap"];

/** The phone sheet query (`PHONE_SHEET_QUERY`). Read through `queryList` (`game/mediaQuery.ts`). */
const CRAFT_SHEET_QUERY = PHONE_SHEET_QUERY;

function sheetQuery(): MediaQueryList | null {
  return queryList(CRAFT_SHEET_QUERY);
}

type DragPayload =
  | { from: "palette-hat"; hat: CraftHatKind }
  | { from: "palette-effect"; verb: CraftVerb }
  | { from: "canvas"; hat: number; effect: number };

type DragState = { payload: DragPayload; label: string; x: number; y: number; moved: boolean };

/** A card type in the card frame's own words in the reader's language (cards/chinese.ts, R1303). */
function typeName(type: CardType): string {
  return readerTerms()?.types[type] ?? type;
}

function keywordName(kind: Keyword["kind"]): string {
  return readerTerms()?.keywords[kind] ?? kind;
}

function linesText(lines: number): string {
  return linesWord(lines);
}

function pointsText(points: number | string): string {
  return pointsWord(points);
}

// The prices are read where they are drawn, never at module scope, so a language switch changes them.
function verbPriceText(verb: CraftVerb): string {
  const row = CRAFT_VERB_PRICES.find((entry) => entry.verb === verb);
  if (row === undefined) return "";
  const points = row.perN > 0 ? `${row.points}+${row.perN}×N` : row.points;
  const halved = row.halve ? t(", halved") : "";
  return `${pointsText(points)}${halved} · ${linesText(row.lines)}${row.targeted ? ` · ${t("targets")}` : ""}`;
}

function keywordPriceText(kind: Keyword["kind"]): string {
  const row = CRAFT_KEYWORD_PRICES.find((entry) => entry.kind === kind);
  if (row === undefined) return "";
  return pointsText(row.perN > 0 ? `${row.perN}×N` : row.points);
}

function hatPriceText(hat: CraftHatKind): string {
  const row = CRAFT_HAT_PRICES.find((entry) => entry.hat === hat);
  if (row === undefined) return "";
  return `${linesText(row.lines)}${row.multiplier > 1 ? ` · ×${pointsWord(row.multiplier)}` : ""}`;
}

function effectText(effect: CraftEffect): string {
  const label = t(VERB_LABELS[effect.verb]);
  if (effect.n !== undefined) return t("{label} {n}", { label, n: formatNumber(effect.n) });
  if (effect.keyword !== undefined) return t("{label}: {keyword}", { label, keyword: keywordName(effect.keyword) });
  if (effect.cardType !== undefined) return t("{label}: {type}", { label, type: typeName(effect.cardType) });
  return label;
}

function titleOf(mode: CraftMode | undefined): string {
  if (mode === "scratch") return t("Code a card from scratch");
  if (mode === "potion") return t("Craft a Potion");
  if (mode === "hugePotion") return t("Craft a HUGE Potion");
  return t("Craft a card");
}

/** `preview.def` while its contents do not change, as `sameJson` in `../faces.ts` compares them. */
function sameCraftDef(kept: CardDef, next: CardDef): boolean {
  return JSON.stringify(kept) === JSON.stringify(next);
}

export function CraftEditor(props: {
  pending: PendingPromptView;
  onAction: (body: ActionBody) => void;
  /** As `Prompt`'s. */
  promptEndsAt?: number | null | undefined;
}) {
  useLocale();
  const mode = props.pending.craftMode;
  const frame = frameOf(mode);
  // R1182002: from scratch, nothing helps — no suggestion, price, tooltip or refusal reason.
  const scratch = mode === "scratch";
  const presets: PendingOption[] = scratch ? [] : props.pending.options;
  const cost = props.pending.budget ?? 0;
  const radiant = props.pending.options.some((option) => option.radiant === true);
  const [recipe, setRecipe] = useState<CraftRecipe>(
    () => presets.find((option) => option.recipe !== undefined)?.recipe ?? blankRecipe(cost, frame),
  );
  // R1563010: from scratch the recipe is code; the card shown is the last code that read.
  const [code, setCode] = useState(() => recipeText(blankRecipe(cost)));
  const [codeRecipe, setCodeRecipe] = useState<CraftRecipe>(() => blankRecipe(cost));
  const codeArea = useRef<HTMLTextAreaElement>(null);
  const [selectedHat, setSelectedHat] = useState(0);
  // The keyword a press on a greyed block last named. Only the kind is kept: the line's words are built at
  // render from the type now held, so a type change never leaves a reason naming the old type.
  const [refusedKeyword, setRefusedKeyword] = useState<Keyword["kind"] | null>(null);
  const [drag, setDrag] = useState<DragState | null>(null);
  const [sheet, setSheet] = useState(() => sheetQuery()?.matches === true);
  const suppressClick = useRef(false);
  const dragMoved = useRef(false);
  const dragStart = useRef<{ x: number; y: number; pointerId: number; payload: DragPayload } | null>(null);
  const ghostRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const query = sheetQuery();
    if (query === null) return;
    const onChange = (): void => setSheet(query.matches);
    query.addEventListener("change", onChange);
    return () => query.removeEventListener("change", onChange);
  }, []);

  // R1563007: the palette is the prompt's offer; Scratch Pad's prompt has none, so it is every block.
  const offer = props.pending.craftOffer;
  const keywordKinds = offeredKeywords(offer);
  const hatKinds = offeredHats(offer);
  const verbs = offeredVerbs(offer);

  const parsed = scratch ? parseRecipeText(code, cost) : null;
  const shown = scratch ? codeRecipe : recipe;
  const preview = craftPreview(shown, cost, props.pending);
  const craftable = preview.valid && parsed?.ok !== false;
  const hatCount = recipe.hats.length;
  const hatIndex = Math.min(selectedHat, Math.max(0, hatCount - 1));

  function send(): void {
    if (!craftable) return;
    props.onAction({
      type: "answer",
      choiceId: props.pending.choiceId,
      selection: [{ pick: "craft", recipe: shown }],
    });
  }

  function editCode(text: string): void {
    setCode(text);
    const read = parseRecipeText(text, cost);
    if (read.ok) setCodeRecipe(read.recipe);
  }

  function insertCode(snippet: string): void {
    const area = codeArea.current;
    const start = area?.selectionStart ?? code.length;
    const end = area?.selectionEnd ?? code.length;
    editCode(`${code.slice(0, start)}${snippet}${code.slice(end)}`);
    requestAnimationFrame(() => {
      area?.focus();
      area?.setSelectionRange(start + snippet.length, start + snippet.length);
    });
  }

  function drop(payload: DragPayload, target: Element | null): void {
    const hatAttr = target?.closest("[data-drop-hat]")?.getAttribute("data-drop-hat");
    const atAttr = target?.closest("[data-drop-at]")?.getAttribute("data-drop-at");
    const toPalette = target?.closest("[data-drop-palette]") !== null;
    if (payload.from === "palette-hat") {
      setRecipe((prev) => addHat(prev, payload.hat));
      return;
    }
    if (payload.from === "palette-effect") {
      if (hatAttr === null || hatAttr === undefined) return;
      const hat = Number(hatAttr);
      const at = atAttr === null || atAttr === undefined ? undefined : Number(atAttr);
      setRecipe((prev) => {
        if (prev.hats[hat] === undefined) return prev;
        const withEffect = addEffect(prev, hat, payload.verb);
        const placed = withEffect.hats[hat];
        if (at === undefined || placed === undefined) return withEffect;
        const from = { hat, effect: placed.effects.length - 1 };
        return moveEffect(withEffect, from, { hat, effect: at });
      });
      setSelectedHat(hat);
      return;
    }
    if (toPalette) {
      setRecipe((prev) => removeEffect(prev, payload.hat, payload.effect));
      return;
    }
    if (hatAttr === null || hatAttr === undefined) return;
    const toHat = Number(hatAttr);
    const at = atAttr === null || atAttr === undefined ? undefined : Number(atAttr);
    setRecipe((prev) => moveEffect(prev, { hat: payload.hat, effect: payload.effect }, { hat: toHat, effect: at }));
    setSelectedHat(toHat);
  }

  // Pointer drag, as Scratch does: press and hold still is a click (or a tap); moving past
  // 8px is a drag whose ghost follows the pointer until release. `dragMoved` is a ref because the
  // release handler reads it, not the render. A scroll-cancelled touch (`pointercancel`) or a lost
  // window (`blur`) ends the press with no drop, no ghost and no swallowed click (R6169000).
  useEffect(() => {
    if (dragStart.current === null) return;
    const start = dragStart.current;
    let raf: number | null = null;
    let pendingPointer: { x: number; y: number } | null = null;

    function flushFrame(): void {
      raf = null;
      const pointer = pendingPointer;
      pendingPointer = null;
      const ghost = ghostRef.current;
      if (pointer === null || ghost === null) return;
      ghost.style.translate = `${pointer.x}px ${pointer.y}px`;
    }

    function scheduleFrame(pointer: { x: number; y: number }): void {
      pendingPointer = pointer;
      if (raf !== null) return;
      if (typeof window.requestAnimationFrame !== "function") {
        flushFrame();
        return;
      }
      raf = window.requestAnimationFrame(flushFrame);
    }

    function cancelFrame(): void {
      if (raf === null) return;
      if (typeof window.cancelAnimationFrame === "function") window.cancelAnimationFrame(raf);
      raf = null;
      pendingPointer = null;
    }

    function forget(): void {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", onCancel);
      window.removeEventListener("blur", onBlur);
    }
    function onMove(event: PointerEvent): void {
      if (event.pointerId !== start.pointerId) return;
      if (Math.abs(event.clientX - start.x) <= 8 && Math.abs(event.clientY - start.y) <= 8) return;
      const pointer = { x: event.clientX, y: event.clientY };
      if (!dragMoved.current) {
        dragMoved.current = true;
        setDrag((prev) =>
          prev === null ? null : { payload: prev.payload, label: prev.label, x: pointer.x, y: pointer.y, moved: true },
        );
        return;
      }
      scheduleFrame(pointer);
    }
    function onUp(event: PointerEvent): void {
      if (event.pointerId !== start.pointerId) return;
      const target = document.elementFromPoint(event.clientX, event.clientY);
      const wasDrag = dragMoved.current;
      dragMoved.current = false;
      dragStart.current = null;
      cancelFrame();
      setDrag(null);
      if (wasDrag) {
        suppressClick.current = true;
        drop(start.payload, target);
      }
      forget();
    }
    // A cancelled press drops nothing: the press clears, `suppressClick` stays unset, and the
    // listeners go with it, so a later tap starts fresh.
    function endWithoutDrop(): void {
      dragMoved.current = false;
      dragStart.current = null;
      cancelFrame();
      setDrag(null);
      forget();
    }
    function onCancel(event: PointerEvent): void {
      if (event.pointerId !== start.pointerId) return;
      endWithoutDrop();
    }
    function onBlur(): void {
      endWithoutDrop();
    }
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onCancel);
    window.addEventListener("blur", onBlur);
    return () => {
      cancelFrame();
      forget();
    };
  });

  function beginDrag(event: React.PointerEvent, payload: DragPayload, label: string): void {
    if (event.pointerType === "mouse" && event.button !== 0) return;
    dragMoved.current = false;
    dragStart.current = { x: event.clientX, y: event.clientY, pointerId: event.pointerId, payload };
    setDrag({ payload, label, x: event.clientX, y: event.clientY, moved: false });
  }

  function clickGuard(run: () => void): void {
    if (suppressClick.current) {
      suppressClick.current = false;
      return;
    }
    run();
  }

  const def = preview.def;
  // #8678: the preview face memoized on what it prints: `craftPreview` hands back a fresh `def`
  // object every render, so the memo keeps the definition while its contents do not change, and a
  // keystroke that reads no new recipe (an invalid code edit, a refused block) builds no face.
  // The reader's language stays a key (R711000), as `useFaceModel` keeps it.
  const keptDef = useKept(def, sameCraftDef);
  const face = useFaceModel({ defId: def.id, def: keptDef, radiant });
  // #552: the card being crafted is read as any card is, so the words its blocks print are a press
  // away. Lines of code is a hidden stat in matches (the meters above say this card's). From scratch
  // the glossary is a hint, so the face is shown and nothing more (R1182002).
  const inspect = useInspectTrigger({ key: "craft-preview", face }, { prefer: "above", showLoc: false });
  /** A price or a refusal, shown except from scratch (R1182002). */
  const hint = (text: string): string | undefined => (scratch ? undefined : text);
  const title = titleOf(mode);
  const grantable = keywordKinds.filter((kind) => kind !== "Armor");
  return (
    <div className="prompt-scrim" data-testid="prompt-scrim">
      <div
        className="prompt craft-editor"
        data-testid="prompt-modal"
        data-prompt-kind="craft"
        data-craft-mode={mode ?? "free"}
        data-layout={sheet ? "sheet" : "panel"}
        role="dialog"
        aria-modal="true"
        aria-label={title}
      >
        <header className="craft-head">
          <p className="prompt-title">{title}</p>
          <PromptCountdown endsAt={props.promptEndsAt} />
          <p className="craft-meters">
            <span data-testid="craft-points" data-over={preview.points > preview.pointsBudget}>
              {t("{points}/{budget} pts", { points: formatNumber(preview.points), budget: formatNumber(preview.pointsBudget) })}
            </span>
            <span data-testid="craft-loc" data-over={preview.loc > preview.locBudget}>
              {t("{loc}/{budget} lines", { loc: formatNumber(preview.loc), budget: formatNumber(preview.locBudget) })}
            </span>
          </p>
        </header>
        <div className="craft-columns">
          <aside className="craft-side">
            <span className="craft-face" data-testid="craft-face" {...(scratch ? {} : inspect.handlers)}>
              <CardFace face={face} />
            </span>
            {!scratch && inspect.overlay}
            {!scratch && (
              <ul className="craft-reasons" role="status" aria-label={t("Why this recipe is refused")}>
                {preview.reasons.map((reason) => (
                  <li key={reason}>{t(reason)}</li>
                ))}
              </ul>
            )}
            {/* R880, R1563007: the presets under a heading of their own, as the palette's sections are, so
                they read as suggestions and not as the card's caption (#4294). */}
            {!scratch && presets.some((option) => option.recipe !== undefined) && (
              <section className="craft-suggestions" aria-label={t("Suggestions")}>
                <h3>{t("Suggestions")}</h3>
                <div className="craft-row">
                  {presets.map((option, index) =>
                    option.recipe === undefined ? null : (
                      <button
                        key={option.key}
                        type="button"
                        data-testid={`craft-preset-${index}`}
                        onClick={() => setRecipe(option.recipe ?? blankRecipe(cost, frame))}
                      >
                        {option.label}
                      </button>
                    ),
                  )}
                </div>
              </section>
            )}
          </aside>
          {scratch ? (
            <section className="craft-code" aria-label={t("Your card's code")}>
              <textarea
                ref={codeArea}
                data-testid="craft-code"
                className="craft-code-text"
                spellCheck={false}
                autoCapitalize="off"
                autoCorrect="off"
                aria-label={t("Your card's code")}
                aria-invalid={parsed?.ok === false}
                value={code}
                onChange={(event) => editCode(event.target.value)}
              />
              {/* A compiler's error, not the engine's verdict: the text does not read as a recipe. */}
              <p className="craft-code-error" role="status" data-testid="craft-code-error">
                {parsed?.ok === false ? parsed.errors.join("; ") : ""}
              </p>
              {/* R1182002: the blocks by name, which type themselves at the caret. */}
              <nav className="craft-code-names" aria-label={t("Blocks")}>
                <div className="craft-row">
                  {(["Unit", "Spell", "FieldSpell", "Trap"] as const).map((word) => (
                    <button key={word} type="button" className="craft-block" onClick={() => insertCode(word)}>
                      {word}
                    </button>
                  ))}
                  <button type="button" className="craft-block" onClick={() => insertCode("stats(, )")}>
                    stats
                  </button>
                  <button type="button" className="craft-block" onClick={() => insertCode("echo()")}>
                    echo
                  </button>
                </div>
                <div className="craft-row">
                  {keywordKinds.map((kind) => (
                    <button key={kind} type="button" className="craft-block" onClick={() => insertCode(`keyword(${codeWord(kind)})`)}>
                      {codeWord(kind)}
                    </button>
                  ))}
                </div>
                <div className="craft-row">
                  {hatKinds.map((hat) => (
                    <button key={hat} type="button" className="craft-block" onClick={() => insertCode(`${hat} {\n    \n  }`)}>
                      {hat}
                    </button>
                  ))}
                </div>
                <div className="craft-row">
                  {verbs.map((verb) => (
                    <button key={verb} type="button" className="craft-block" onClick={() => insertCode(`${verb}()`)}>
                      {verb}
                    </button>
                  ))}
                </div>
              </nav>
            </section>
          ) : (
            <>
              <div className="craft-canvas" aria-label={t("Your card")}>
                {recipe.hats.length === 0 && <p className="craft-empty">{t("Add a hat, then snap effects under it")}</p>}
                {recipe.hats.map((hat, hi) => (
                  <section
                    key={`${hat.hat}-${hi}`}
                    className="craft-hat"
                    data-drop-hat={hi}
                    aria-pressed={hi === hatIndex}
                    aria-label={t("{hat} hat", { hat: t(HAT_LABELS[hat.hat]) })}
                    onClick={() => setSelectedHat(hi)}
                  >
                    <header>
                      <strong>{t(HAT_LABELS[hat.hat])}</strong>
                      {/* R1182000, R1563008: a Potion's When cast is its frame, pinned to the canvas. */}
                      {frame === undefined && (
                        <button type="button" aria-label={t("Remove {hat} hat", { hat: t(HAT_LABELS[hat.hat]) })} onClick={() => setRecipe((prev) => removeHat(prev, hi))}>
                          ×
                        </button>
                      )}
                    </header>
                    {hat.effects.map((effect, ei) => (
                      <div
                        key={ei}
                        className="craft-block craft-placed"
                        data-drop-hat={hi}
                        data-drop-at={ei}
                        tabIndex={0}
                        role="button"
                        aria-label={t("{effect} under {hat}", { effect: effectText(effect), hat: t(HAT_LABELS[hat.hat]) })}
                        onPointerDown={(event) => beginDrag(event, { from: "canvas", hat: hi, effect: ei }, effectText(effect))}
                        onClick={() => clickGuard(() => setSelectedHat(hi))}
                        onKeyDown={(event) => {
                          if (event.key === "+" || event.key === "=") setRecipe((prev) => stepN(prev, hi, ei, 1));
                          else if (event.key === "-" || event.key === "_") setRecipe((prev) => stepN(prev, hi, ei, -1));
                          else if (event.key === "Delete" || event.key === "Backspace") setRecipe((prev) => removeEffect(prev, hi, ei));
                          else if (event.key === "ArrowUp") setRecipe((prev) => moveEffect(prev, { hat: hi, effect: ei }, { hat: hi, effect: ei - 1 }));
                          else if (event.key === "ArrowDown") setRecipe((prev) => moveEffect(prev, { hat: hi, effect: ei }, { hat: hi, effect: ei + 1 }));
                          else if (event.key === "Enter") setSelectedHat(hi);
                          else return;
                          event.preventDefault();
                        }}
                      >
                        <span>{effectText(effect)}</span>
                        {effect.n !== undefined && (
                          <span className="craft-stepper" role="group" aria-label={t("Number")}>
                            <button type="button" aria-label={t("Decrease number")} onClick={() => setRecipe((prev) => stepN(prev, hi, ei, -1))}>
                              −
                            </button>
                            <button type="button" aria-label={t("Increase number")} onClick={() => setRecipe((prev) => stepN(prev, hi, ei, 1))}>
                              +
                            </button>
                          </span>
                        )}
                        {effect.verb === "grantKeyword" && (
                          <select
                            aria-label={t("Granted keyword")}
                            value={effect.keyword ?? ""}
                            onChange={(event) =>
                              setRecipe((prev) =>
                                setEffectSlot(prev, hi, ei, {
                                  keyword:
                                    event.target.value === ""
                                      ? undefined
                                      : (event.target.value as Keyword["kind"]),
                                }),
                              )
                            }
                          >
                            <option value="">{t("Choose")}</option>
                            {grantable.map((kind) => (
                              <option key={kind} value={kind}>
                                {keywordName(kind)}
                              </option>
                            ))}
                          </select>
                        )}
                        {(effect.verb === "addRandom" || effect.verb === "discover") && (
                          <select
                            aria-label={t("Card type")}
                            value={effect.cardType ?? ""}
                            onChange={(event) =>
                              setRecipe((prev) =>
                                setEffectSlot(prev, hi, ei, {
                                  cardType:
                                    event.target.value === "" ? undefined : (event.target.value as CardType),
                                }),
                              )
                            }
                          >
                            <option value="">{t("Any")}</option>
                            {TYPES.map((type) => (
                              <option key={type} value={type}>
                                {typeName(type)}
                              </option>
                            ))}
                          </select>
                        )}
                        <button type="button" aria-label={t("Remove {effect}", { effect: effectText(effect) })} onClick={() => setRecipe((prev) => removeEffect(prev, hi, ei))}>
                          ×
                        </button>
                      </div>
                    ))}
                    <div className="craft-gap" data-drop-hat={hi} data-drop-at={hat.effects.length} aria-hidden="true" />
                  </section>
                ))}
              </div>
              <nav className="craft-palette" aria-label={t("Blocks")} data-drop-palette="true">
                <section aria-label={t("Type and stats")}>
                  <h3>{t("Type and stats")}</h3>
                  {frame === undefined && (
                    <div className="craft-row">
                      {TYPES.map((type) => (
                        <button
                          key={type}
                          type="button"
                          className="craft-block"
                          aria-pressed={recipe.type === type}
                          onClick={() => setRecipe((prev) => setType(prev, type))}
                        >
                          {typeName(type)}
                        </button>
                      ))}
                    </div>
                  )}
                  {recipe.type === "Unit" && (
                    <div className="craft-row">
                      <Stepper label={t("Attack")} value={recipe.attack} onStep={(delta) => setRecipe((prev) => stepStat(prev, "attack", delta))} />
                      <Stepper label={t("Health")} value={recipe.health} onStep={(delta) => setRecipe((prev) => stepStat(prev, "health", delta))} />
                    </div>
                  )}
                  {recipe.type === "Spell" && (
                    <div className="craft-row">
                      <Stepper
                        label={t("Echo")}
                        value={recipe.echo}
                        onStep={(delta) =>
                          setRecipe((prev) => ({ ...prev, echo: Math.min(CRAFT_MAX_N, Math.max(0, prev.echo + delta)) }))
                        }
                      />
                    </div>
                  )}
                  <div className="craft-row">
                    <label>
                      {t("Name")}{" "}
                      <select
                        data-testid="craft-adjective"
                        value={recipe.adjective}
                        onChange={(event) => setRecipe((prev) => ({ ...prev, adjective: event.target.value }))}
                      >
                        {CRAFT_ADJECTIVES.map((word) => (
                          <option key={word} value={word}>
                            {word}
                          </option>
                        ))}
                      </select>
                    </label>
                    <label>
                      <select
                        data-testid="craft-noun"
                        value={recipe.noun}
                        aria-label={t("Second name word")}
                        onChange={(event) => setRecipe((prev) => ({ ...prev, noun: event.target.value }))}
                      >
                        {CRAFT_NOUNS.map((word) => (
                          <option key={word} value={word}>
                            {word}
                          </option>
                        ))}
                      </select>
                    </label>
                  </div>
                </section>
                <section aria-label={t("Keywords")}>
                  <h3>{t("Keywords")}</h3>
                  {recipe.keywords.length > 0 && (
                    <div className="craft-row" aria-label={t("Chosen keywords")}>
                      {recipe.keywords.map((block) => (
                        <span key={block.kind} className="craft-chosen">
                          {block.kind === "Armor" ? t("Armor {n}", { n: formatNumber(block.n ?? 1) }) : keywordName(block.kind)}
                          {block.kind === "Armor" && (
                            <span className="craft-stepper" role="group" aria-label={t("Armor")}>
                              <button type="button" aria-label={t("Decrease {label}", { label: t("Armor") })} onClick={() => setRecipe((prev) => stepKeywordN(prev, "Armor", -1))}>
                                −
                              </button>
                              <button type="button" aria-label={t("Increase {label}", { label: t("Armor") })} onClick={() => setRecipe((prev) => stepKeywordN(prev, "Armor", 1))}>
                                +
                              </button>
                            </span>
                          )}
                        </span>
                      ))}
                    </div>
                  )}
                  <div className="craft-row">
                    {CRAFT_KEYWORD_PRICES.filter((row) => keywordKinds.includes(row.kind)).map((row) => {
                      // R883: a type that cannot take this keyword leaves its click inert. The button still
                      // starts the drag of a "Give a unit X" effect, which any type may hold, so it is
                      // `aria-disabled`, not `disabled`, which would swallow the pointerdown.
                      const takes = takesKeyword(recipe.type, row.kind);
                      return (
                        <button
                          key={row.kind}
                          type="button"
                          className="craft-block"
                          aria-pressed={recipe.keywords.some((block) => block.kind === row.kind)}
                          aria-disabled={!takes}
                          title={hint(
                            takes
                              ? keywordPriceText(row.kind)
                              : t("A {type} can't take {keyword}", { type: typeName(recipe.type), keyword: keywordName(row.kind) }),
                          )}
                          onClick={() =>
                            clickGuard(() => {
                              // A press on a greyed block says why under the row and changes nothing: the
                              // reason is in the hover title, which a finger never raises (Marketplace's line).
                              if (!takes) {
                                setRefusedKeyword(row.kind);
                                return;
                              }
                              setRefusedKeyword(null);
                              setRecipe((prev) => (takesKeyword(prev.type, row.kind) ? toggleKeyword(prev, row.kind) : prev));
                            })
                          }
                          onPointerDown={(event) => beginDrag(event, { from: "palette-effect", verb: "grantKeyword" }, t("Give a Unit {keyword}", { keyword: keywordName(row.kind) }))}
                        >
                          {keywordName(row.kind)}
                          {` · ${keywordPriceText(row.kind)}`}
                        </button>
                      );
                    })}
                  </div>
                  {refusedKeyword !== null && !takesKeyword(recipe.type, refusedKeyword) && (
                    // The palette is not drawn from scratch (R1182002), so this line needs no scratch guard.
                    <p className="craft-keyword-reason" data-testid={testid.craftKeywordReason} role="status">
                      {t("A {type} can't take {keyword}", { type: typeName(recipe.type), keyword: keywordName(refusedKeyword) })}
                    </p>
                  )}
                </section>
                {frame === undefined && (
                  <section aria-label={t("Hats")}>
                    <h3>{t("Hats")}</h3>
                    <div className="craft-row">
                      {CRAFT_HAT_PRICES.filter((row) => hatKinds.includes(row.hat) && takesHat(recipe.type, row.hat)).map((row) => (
                        <button
                          key={row.hat}
                          type="button"
                          className="craft-block"
                          title={hint(hatPriceText(row.hat))}
                          onPointerDown={(event) => beginDrag(event, { from: "palette-hat", hat: row.hat }, t(HAT_LABELS[row.hat]))}
                          onClick={() => clickGuard(() => setRecipe((prev) => addHat(prev, row.hat)))}
                        >
                          {t(HAT_LABELS[row.hat])}
                          {` · ${hatPriceText(row.hat)}`}
                        </button>
                      ))}
                    </div>
                  </section>
                )}
                <section aria-label={t("Effects")}>
                  <h3>{t("Effects")}</h3>
                  <div className="craft-row">
                    {CRAFT_VERB_PRICES.filter((row) => verbs.includes(row.verb)).map((row) => (
                      <button
                        key={row.verb}
                        type="button"
                        className="craft-block"
                        title={hint(verbPriceText(row.verb))}
                        onPointerDown={(event) => beginDrag(event, { from: "palette-effect", verb: row.verb }, t(VERB_LABELS[row.verb]))}
                        onClick={() =>
                          clickGuard(() =>
                            setRecipe((prev) => {
                              if (prev.hats[hatIndex] === undefined) return prev;
                              return addEffect(prev, hatIndex, row.verb);
                            }),
                          )
                        }
                      >
                        {t(VERB_LABELS[row.verb])}
                        {` · ${verbPriceText(row.verb)}`}
                      </button>
                    ))}
                  </div>
                </section>
              </nav>
            </>
          )}
        </div>
        <footer className="craft-foot">
          <button
            type="button"
            data-testid="prompt-submit"
            className="prompt-submit button-primary"
            aria-disabled={!craftable}
            onClick={send}
          >
            {t("Craft")}
          </button>
        </footer>
      </div>
      {drag?.moved === true && <div ref={ghostRef} className="craft-ghost" style={{ translate: `${drag.x}px ${drag.y}px` }}>{drag.label}</div>}
    </div>
  );
}

function Stepper(props: { label: string; value: number; onStep: (delta: number) => void }) {
  return (
    <span className="craft-stepper" role="group" aria-label={props.label}>
      <span aria-hidden="true">{props.label} {props.value}</span>
      <button type="button" aria-label={t("Decrease {label}", { label: props.label })} onClick={() => props.onStep(-1)}>
        −
      </button>
      <button type="button" aria-label={t("Increase {label}", { label: props.label })} onClick={() => props.onStep(1)}>
        +
      </button>
    </span>
  );
}
