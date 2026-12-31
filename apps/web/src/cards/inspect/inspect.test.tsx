// Inspecting a card (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md, B22–B26): hover opens a preview after HOVER_DELAY_MS. A
// touch held LONG_PRESS_MS is the hover (R2617000): the same preview while the finger is down, or with
// previews off a sheet. The I key opens the sheet. Overlays are portals, so they are queried through `screen`.

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { useState, type ReactElement, type ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi, type Mock } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { CardDef, Keyword, PlayerView, Tag, UnitView } from "@jackioh/shared";

import { BADGE_BUBBLE_TESTID } from "../../game/badgeBubble.tsx";
import { testid, type ClickTarget } from "../../game/contract.ts";
import { renderBoard } from "../../test/board.tsx";
import { fullBoardView } from "../../test/fixtures.ts";
import { must } from "../../test/stubServer.ts";
import { GLOSSARY, type GlossaryTermId } from "../../test/faceData.ts";
import { glossaryFor } from "../../test/faceWords.ts";
import { faceModel, type FaceModel } from "../model.ts";
import { resetLocaleForTests, setLocale, t } from "../../i18n/i18n.ts";
import { setMarkOf } from "../setMark.ts";
import { GLITCH_DEF_ID } from "../../wire/engineConfig.ts";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "../settings.ts";
import { CLICK_SUPPRESS_MS, HOVER_DELAY_MS, LONG_PRESS_MS, LONG_PRESS_SLOP_PX } from "./constants.ts";
import { closeInspect, isInspectKey, useInspectTrigger, type InspectOptions, type InspectSubject } from "./index.ts";
import { CardDetail, detailMetaLine } from "./CardDetail.tsx";
import {
  INSPECT_CLOSE,
  INSPECT_COMPLEXITY,
  INSPECT_DETAIL,
  INSPECT_FACE,
  INSPECT_FACE_BASE,
  INSPECT_FACE_DOWN,
  INSPECT_GLOSSARY,
  INSPECT_HOVER,
  INSPECT_LIST_HOVER,
  INSPECT_LOC,
  INSPECT_SCRIM,
  INSPECT_SHEET,
} from "./testids.ts";

// Harness

type PointerKind = "mouse" | "pen" | "touch";

const START_X = 100;
const START_Y = 100;

function pointerInit(pointerType: PointerKind | undefined, x: number = START_X, y: number = START_Y): PointerEventInit {
  const base: PointerEventInit = { clientX: x, clientY: y, pointerId: 1, isPrimary: true, button: 0 };
  return pointerType === undefined ? base : { ...base, pointerType };
}

function enter(element: Element, pointerType?: PointerKind): void {
  fireEvent.pointerEnter(element, pointerInit(pointerType));
}

function leave(element: Element, pointerType: PointerKind = "mouse"): void {
  fireEvent.pointerLeave(element, pointerInit(pointerType));
}

function press(element: Element, pointerType: PointerKind, x: number = START_X, y: number = START_Y): void {
  fireEvent.pointerDown(element, pointerInit(pointerType, x, y));
}

function move(element: Element, pointerType: PointerKind, x: number, y: number): void {
  fireEvent.pointerMove(element, pointerInit(pointerType, x, y));
}

function lift(element: Element, pointerType: PointerKind, x: number = START_X, y: number = START_Y): void {
  fireEvent.pointerUp(element, pointerInit(pointerType, x, y));
}

/** A `contextmenu` as Chrome sends it, a PointerEvent; false when `preventDefault` was called. */
function contextMenu(element: Element, pointerType: PointerKind): boolean {
  const win = document.defaultView;
  if (win === null) throw new Error("jsdom has a window");
  const event = new win.PointerEvent("contextmenu", {
    bubbles: true,
    cancelable: true,
    pointerType,
    button: 2,
    clientX: START_X,
    clientY: START_Y,
  });
  return fireEvent(element, event);
}

function advance(ms: number): void {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

function longPress(element: Element): void {
  press(element, "touch");
  advance(LONG_PRESS_MS);
  lift(element, "touch");
}

/** The I key on a trigger opens its sheet, as on the board's cards (keys.ts). */
function openSheetBy(element: Element): void {
  fireEvent.keyDown(element, { key: "i" });
}

function previewsOff(): void {
  act(() => {
    writeCardSettings({ hoverPreviews: false });
  });
}

function hover(element: Element): void {
  enter(element, "mouse");
  advance(HOVER_DELAY_MS);
}

function realClick(element: Element): void {
  fireEvent.pointerDown(element, pointerInit("mouse"));
  fireEvent.mouseDown(element);
  fireEvent.pointerUp(element, pointerInit("mouse"));
  fireEvent.mouseUp(element);
  fireEvent.click(element);
}

function defOf(id: string): CardDef {
  return must(CATALOG[id], `${id} in the catalog`);
}

function faceOf(id: string, radiant = false): FaceModel {
  return faceModel({ defId: id, def: defOf(id), radiant });
}

function subjectOf(key: string, id: string): InspectSubject {
  return { key, face: faceOf(id) };
}

function openOverlays(): string[] {
  return [INSPECT_HOVER, INSPECT_SHEET, INSPECT_DETAIL].flatMap((id) => screen.queryAllByTestId(id).map(() => id));
}

function faceIn(overlay: HTMLElement): HTMLElement {
  return must(overlay.querySelector<HTMLElement>(".cf"), "a CardFace inside the overlay");
}

function nameIn(overlay: HTMLElement): string {
  return must(faceIn(overlay).querySelector(".card-name"), "a .card-name in the overlay's face").textContent ?? "";
}

function glossaryTerms(root: HTMLElement): (string | null)[] {
  const list = within(root).getByTestId(INSPECT_GLOSSARY);
  return Array.from(list.querySelectorAll("li")).map((li) => li.getAttribute("data-glossary-term"));
}

type TriggerProps = {
  id: string;
  subject: InspectSubject | null;
  options?: InspectOptions;
  onClick?: () => void;
};

function Trigger({ id, subject, options, onClick }: TriggerProps): ReactElement {
  const inspect = useInspectTrigger(subject, options);
  return (
    <>
      <div
        data-testid={id}
        {...inspect.handlers}
        onClick={onClick}
        onKeyDown={(event) => {
          if (isInspectKey(event)) inspect.openSheet(event.currentTarget);
        }}
      >
        {subject === null ? "face-down" : subject.face.name}
      </div>
      {inspect.overlay}
      <output data-testid={`${id}-open`}>{inspect.open ?? "none"}</output>
    </>
  );
}

function Scene({ children }: { children: ReactNode }): ReactElement {
  return (
    <div data-testid="scroller">
      {children}
      <button type="button" data-testid="outside">
        outside
      </button>
      <ol data-testid="beside" />
    </div>
  );
}

const FENCED = ["click", "pointerdown", "pointerup", "mousedown", "keydown", "contextmenu", "dragstart", "dragover", "drop"] as const;
type Fenced = (typeof FENCED)[number];
type FenceSpies = Record<Fenced, Mock<() => void>>;

function fenceSpies(): FenceSpies {
  return {
    click: vi.fn<() => void>(),
    pointerdown: vi.fn<() => void>(),
    pointerup: vi.fn<() => void>(),
    mousedown: vi.fn<() => void>(),
    keydown: vi.fn<() => void>(),
    contextmenu: vi.fn<() => void>(),
    dragstart: vi.fn<() => void>(),
    dragover: vi.fn<() => void>(),
    drop: vi.fn<() => void>(),
  };
}

/** An ancestor with a handler for every event B25 lists: a portal's events bubble through the React tree to it. */
function Fence({ spies, children }: { spies: FenceSpies; children: ReactNode }): ReactElement {
  return (
    <div
      data-testid="fence"
      onClick={spies.click}
      onPointerDown={spies.pointerdown}
      onPointerUp={spies.pointerup}
      onMouseDown={spies.mousedown}
      onKeyDown={spies.keydown}
      onContextMenu={spies.contextmenu}
      onDragStart={spies.dragstart}
      onDragOver={spies.dragover}
      onDrop={spies.drop}
    >
      {children}
      <span data-testid="fence-control">control</span>
    </div>
  );
}

function clearSpies(spies: FenceSpies): void {
  for (const name of FENCED) spies[name].mockClear();
}

/** Every event B25 names, fired on one element inside an overlay. */
function fireEverything(target: Element): void {
  fireEvent.click(target);
  fireEvent.pointerDown(target, pointerInit("mouse"));
  fireEvent.pointerUp(target, pointerInit("mouse"));
  fireEvent.mouseDown(target);
  fireEvent.keyDown(target, { key: "Enter" });
  fireEvent.contextMenu(target);
  fireEvent.dragStart(target);
  fireEvent.dragOver(target);
  fireEvent.drop(target);
}

function expectFenceUntouched(spies: FenceSpies): void {
  for (const name of FENCED) {
    expect(spies[name], `${name} inside the overlay reached an ancestor handler`).not.toHaveBeenCalled();
  }
}

function yourUnit(view: PlayerView, index: number): UnitView {
  return must(view.you.units[index], `fullBoardView().you.units[${String(index)}]`);
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  // The inspect store is module-level: close whatever a test left open before the next one mounts.
  act(() => {
    closeInspect();
  });
  cleanup();
  vi.clearAllTimers();
  vi.useRealTimers();
  writeCardSettings(CARD_SETTINGS_DEFAULTS);
  vi.restoreAllMocks();
});

describe("hover preview (B22)", () => {
  it("B22 a mouse resting HOVER_DELAY_MS opens inspect-hover in document.body, and not a moment sooner", () => {
    const { container } = render(
      <Scene>
        <Trigger id="a" subject={subjectOf("b22-a", "core-043")} />
      </Scene>,
    );
    const trigger = screen.getByTestId("a");

    enter(trigger, "mouse");
    advance(HOVER_DELAY_MS - 1);
    expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();

    advance(1);
    const preview = screen.getByTestId(INSPECT_HOVER);
    expect(document.body.contains(preview)).toBe(true);
    expect(container.contains(preview), "a portal, not a child of the card").toBe(false);
    expect(preview).toHaveAttribute("aria-hidden", "true");
    expect(within(preview).getByTestId(INSPECT_FACE)).toBeInTheDocument();
    expect(nameIn(preview)).toBe(defOf("core-043").name);
    expect(screen.getByTestId("a-open")).toHaveTextContent("hover");
  });

  it("R693 lines of code is a hidden stat in matches: showLoc false shows no LocLine, the default shows it", () => {
    render(
      <Scene>
        <Trigger id="a" subject={subjectOf("loc-a", "core-043")} options={{ showLoc: false }} />
        <Trigger id="b" subject={subjectOf("loc-b", "core-043")} />
      </Scene>,
    );

    enter(screen.getByTestId("a"), "mouse");
    advance(HOVER_DELAY_MS);
    expect(screen.getByTestId(INSPECT_HOVER)).toBeInTheDocument();
    expect(screen.queryByTestId(INSPECT_LOC)).toBeNull();
    // R5558000: the level hides with the lines of code.
    expect(screen.queryByTestId(INSPECT_COMPLEXITY)).toBeNull();
    leave(screen.getByTestId("a"), "mouse");

    enter(screen.getByTestId("b"), "mouse");
    advance(HOVER_DELAY_MS);
    expect(screen.getByTestId(INSPECT_LOC)).toHaveTextContent(/lines of code/);
    // R5558000: the level shows beside the lines of code by default.
    expect(screen.getByTestId(INSPECT_COMPLEXITY).textContent).not.toBe("");
    expect(screen.getByTestId(INSPECT_COMPLEXITY)).toHaveAttribute("title", "From the card's current script");
  });

  it("R5558000 the hover preview prints a Simple card's and a Complicated card's level", () => {
    // core-019, not core-008: a vanilla card with no text, keywords or flavour in view renders no side
    // panel, so the hover preview shows no LocLine for it at all (the sheet and the detail still do).
    // Nor core-006: its only glossary line was Start of turn, which has none since R5722000.
    render(
      <Scene>
        <Trigger id="a" subject={subjectOf("lvl-a", "core-019")} />
        <Trigger id="b" subject={subjectOf("lvl-b", "meditative-053")} />
      </Scene>,
    );

    enter(screen.getByTestId("a"), "mouse");
    advance(HOVER_DELAY_MS);
    expect(screen.getByTestId(INSPECT_LOC)).toHaveTextContent(/lines of code/);
    const simple = screen.getByTestId(INSPECT_COMPLEXITY);
    expect(simple).toHaveTextContent("Simple");
    expect(simple).toHaveAttribute("title", "From the card's current script");
    leave(screen.getByTestId("a"), "mouse");

    enter(screen.getByTestId("b"), "mouse");
    advance(HOVER_DELAY_MS);
    const complicated = screen.getByTestId(INSPECT_COMPLEXITY);
    expect(complicated).toHaveTextContent("Complicated");
    expect(complicated).toHaveAttribute("title", "From the card's current script");
    leave(screen.getByTestId("b"), "mouse");
  });

  for (const row of [
    { kind: "pen" as PointerKind, name: "a pen rest" },
    { kind: undefined, name: "a pointerenter with no pointerType" },
  ]) {
    it(`B22 ${row.name} opens the preview too`, () => {
      render(<Trigger id="a" subject={subjectOf("b22-kind", "core-043")} />);
      enter(screen.getByTestId("a"), row.kind);
      advance(HOVER_DELAY_MS);
      expect(screen.getByTestId(INSPECT_HOVER)).toBeInTheDocument();
    });
  }

  it("#10376 a trigger with `clearOf` has its preview beside the panel it names, not over the panel's other cards", () => {
    const box = (left: number, width: number) => (): DOMRect => new DOMRect(left, 100, width, 40);
    const lefts = [undefined, ".panel"].map((clearOf) => {
      render(
        <div className="panel">
          <Trigger id="a" subject={subjectOf("clear", "core-043")} options={{ clearOf }} />
        </div>,
      );
      const trigger = screen.getByTestId("a");
      trigger.getBoundingClientRect = box(900, 50);
      (trigger.closest(".panel") as HTMLElement).getBoundingClientRect = box(700, 300);
      enter(trigger, "mouse");
      advance(HOVER_DELAY_MS);
      const { left } = screen.getByTestId(INSPECT_HOVER).style;
      cleanup();
      return Number.parseFloat(left);
    });
    expect(lefts[0]).toBeCloseTo((lefts[1] ?? 0) + 200, 2);
  });

  it("B22 leaving before HOVER_DELAY_MS opens nothing, then or later", () => {
    render(<Trigger id="a" subject={subjectOf("b22-early", "core-043")} />);
    const trigger = screen.getByTestId("a");
    enter(trigger, "mouse");
    advance(HOVER_DELAY_MS - 1);
    leave(trigger, "mouse");
    advance(HOVER_DELAY_MS * 2);
    expect(openOverlays()).toEqual([]);
    expect(screen.getByTestId("a-open")).toHaveTextContent("none");
  });

  it("B22 leaving after the preview opened closes it", () => {
    render(<Trigger id="a" subject={subjectOf("b22-late", "core-043")} />);
    const trigger = screen.getByTestId("a");
    hover(trigger);
    expect(screen.getByTestId(INSPECT_HOVER)).toBeInTheDocument();
    leave(trigger, "mouse");
    expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();
  });

  it("B22 a touch pointer never opens the preview", () => {
    render(<Trigger id="a" subject={subjectOf("b22-touch", "core-043")} />);
    enter(screen.getByTestId("a"), "touch");
    advance(HOVER_DELAY_MS * 3);
    expect(openOverlays()).toEqual([]);
  });

  it("B22 no pointer opens the preview while hoverPreviews is false", () => {
    act(() => {
      writeCardSettings({ hoverPreviews: false });
    });
    render(<Trigger id="a" subject={subjectOf("b22-off", "core-043")} />);
    const trigger = screen.getByTestId("a");
    for (const kind of ["mouse", "pen"] as const) {
      enter(trigger, kind);
      advance(HOVER_DELAY_MS * 2);
      expect(screen.queryByTestId(INSPECT_HOVER), `${kind} with hoverPreviews off`).toBeNull();
      leave(trigger, kind);
    }
  });

  it("B22 a null subject (a face-down card) opens neither a preview nor a sheet", () => {
    render(<Trigger id="a" subject={null} />);
    const trigger = screen.getByTestId("a");
    hover(trigger);
    leave(trigger);
    longPress(trigger);
    advance(LONG_PRESS_MS);
    expect(openOverlays()).toEqual([]);
    expect(screen.getByTestId("a-open")).toHaveTextContent("none");
  });

  it("B22 R370 resting on or long-pressing a face-down card opens no face: a hand back nothing, a backrow back only what the view says", () => {
    const view = fullBoardView();
    expect(view.you.backrow[2], "the fixture's third backrow slot is face-down").toEqual({ faceDown: true });
    renderBoard(view);
    const zone = screen.getByTestId(testid.zone("you", "backrow", 3));
    const back = must(zone.querySelector(".card-back"), "a card back in the face-down zone");
    const opponentBack = must(screen.getByTestId("hand-opponent").querySelector(".card-back"), "a back in the opponent's hand");

    hover(opponentBack);
    leave(opponentBack);
    longPress(opponentBack);
    advance(LONG_PRESS_MS);
    expect(openOverlays()).toEqual([]);
    expect(screen.queryByTestId(INSPECT_FACE_DOWN)).toBeNull();

    // R370: the backrow back's overlay is the face-down one, which draws no face and names no card.
    hover(back);
    const preview = screen.getByTestId(INSPECT_FACE_DOWN);
    expect(preview.querySelector(".cf")).toBeNull();
    expect(preview.textContent).toContain("Face-down Trap");
    leave(back);
    expect(openOverlays()).toEqual([]);
  });

  it("B22 hovering a board unit shows its CardFace with live cost and stats, and its glossary", () => {
    const view = fullBoardView();
    const unit = yourUnit(view, 0);
    const def = defOf(unit.defId);
    // The fixture's premise, so a catalog edit fails here and not as a mystery below.
    expect(typeof def.cost === "number" && def.cost < unit.cost, "live cost above the printed one").toBe(true);
    expect((def.base.attack ?? 0) < unit.attack, "live attack above the printed one").toBe(true);
    expect(unit.health < unit.maxHealth, "the unit is damaged").toBe(true);
    expect(def.base.text.startsWith("Cry:"), "the base text opens with Cry:").toBe(true);
    expect(unit.keywords.map((k) => k.kind)).toEqual(["Taunt"]);

    renderBoard(view);
    hover(screen.getByTestId(testid.card(unit.instanceId)));

    const preview = screen.getByTestId(INSPECT_HOVER);
    const face = faceIn(within(preview).getByTestId(INSPECT_FACE));
    expect(face.querySelector(".card-name")).toHaveTextContent(def.name);
    expect(face.querySelector(".cost-gem")).toHaveAttribute("data-cost", String(unit.cost));
    expect(face.querySelector(".cost-gem")).toHaveAttribute("data-tone", "up");
    expect(face.querySelector(".cf-atk")).toHaveAttribute("data-face-attack", String(unit.attack));
    expect(face.querySelector(".cf-atk")).toHaveAttribute("data-tone", "buffed");
    expect(face.querySelector(".cf-hp")).toHaveAttribute("data-face-health", String(unit.health));
    expect(face.querySelector(".cf-hp")).toHaveAttribute("data-tone", "damaged");
    // Gary the Gambler: its text names Cry alone since #4783 took its Divine Shield or Rush coin off.
    expect(glossaryTerms(preview)).toEqual(["Cry", "Taunt"]);
  });

  it("B22 hovering a hand card shows the cost it has now, not the printed one", () => {
    const view = fullBoardView();
    const hand = Array.isArray(view.you.hand) ? view.you.hand : [];
    const card = must(hand[0], "fullBoardView().you.hand[0]");
    const def = defOf(card.defId);
    expect(typeof def.cost === "number" && def.cost > card.cost, "the fixture's hand card is discounted").toBe(true);

    renderBoard(view);
    hover(screen.getByTestId(testid.handCard(card.instanceId)));

    const face = faceIn(within(screen.getByTestId(INSPECT_HOVER)).getByTestId(INSPECT_FACE));
    expect(face.querySelector(".card-name")).toHaveTextContent(def.name);
    expect(face.querySelector(".cost-gem")).toHaveAttribute("data-cost", String(card.cost));
    expect(face.querySelector(".cost-gem")).toHaveAttribute("data-tone", "down");
  });
});

// B23: what closes the preview, and one overlay at a time
describe("closing the preview, and one overlay at a time (B23)", () => {
  function openPreview(key: string): HTMLElement {
    render(
      <Scene>
        <Trigger id="a" subject={subjectOf(key, "core-043")} />
      </Scene>,
    );
    const trigger = screen.getByTestId("a");
    hover(trigger);
    expect(screen.getByTestId(INSPECT_HOVER)).toBeInTheDocument();
    return trigger;
  }

  it("B23 a pointerdown on the trigger closes the preview", () => {
    const trigger = openPreview("b23-down");
    press(trigger, "mouse");
    expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();
  });

  it("B23 a pointerdown before the delay cancels the pending preview", () => {
    render(<Trigger id="a" subject={subjectOf("b23-cancel", "core-043")} />);
    const trigger = screen.getByTestId("a");
    enter(trigger, "mouse");
    advance(HOVER_DELAY_MS - 1);
    press(trigger, "mouse");
    advance(HOVER_DELAY_MS * 2);
    expect(openOverlays()).toEqual([]);
  });

  for (const row of [
    {
      name: "Escape",
      key: "b23-escape",
      close: () => fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" }),
    },
    { name: "a window blur", key: "b23-blur", close: () => fireEvent.blur(window) },
    { name: "R5815000 a window resize", key: "r5815000-resize", close: () => fireEvent(window, new Event("resize")) },
    {
      name: "R5815000 an orientationchange",
      key: "r5815000-orientation",
      close: () => fireEvent(window, new Event("orientationchange")),
    },
    {
      name: "a scroll of a box that holds the card",
      key: "b23-scroll",
      // `scroll` does not bubble: only a capturing listener sees one fired on an inner region.
      close: () => fireEvent.scroll(screen.getByTestId("scroller")),
    },
  ]) {
    it(`B23 ${row.name} closes the preview`, () => {
      openPreview(row.key);
      row.close();
      expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();
    });
  }

  it("R5815000 a scroll of a box beside the card (the log keeping its newest line in view) leaves the preview open", () => {
    openPreview("r5815000-beside");
    fireEvent.scroll(screen.getByTestId("beside"));
    expect(screen.getByTestId(INSPECT_HOVER)).toBeInTheDocument();
    fireEvent.scroll(document);
    expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();
  });

  it("R5815000 hovering again after a resize closed the preview opens it again", () => {
    const trigger = openPreview("r5815000-reopen");
    fireEvent(window, new Event("resize"));
    expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();
    leave(trigger, "mouse");
    hover(trigger);
    expect(screen.getByTestId(INSPECT_HOVER)).toBeInTheDocument();
  });

  it("B23 the page turning hidden closes the preview", () => {
    openPreview("b23-hidden");
    Object.defineProperty(document, "visibilityState", { configurable: true, get: () => "hidden" });
    Object.defineProperty(document, "hidden", { configurable: true, get: () => true });
    try {
      fireEvent(document, new Event("visibilitychange"));
      expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();
    } finally {
      Reflect.deleteProperty(document, "visibilityState");
      Reflect.deleteProperty(document, "hidden");
    }
  });

  it("B23 hovering a second card replaces the first preview: one inspect-hover, the second card's", () => {
    render(
      <Scene>
        <Trigger id="a" subject={subjectOf("b23-first", "core-043")} />
        <Trigger id="b" subject={subjectOf("b23-second", "core-002")} />
      </Scene>,
    );
    hover(screen.getByTestId("a"));
    expect(nameIn(screen.getByTestId(INSPECT_HOVER))).toBe(defOf("core-043").name);

    // No pointerleave on the first: the store, not the leave, has to keep it to one.
    hover(screen.getByTestId("b"));
    expect(openOverlays()).toEqual([INSPECT_HOVER]);
    expect(nameIn(screen.getByTestId(INSPECT_HOVER))).toBe(defOf("core-002").name);
  });

  it("B23 a sheet opening closes an open preview", () => {
    render(
      <Scene>
        <Trigger id="a" subject={subjectOf("b23-hover-a", "core-043")} />
        <Trigger id="b" subject={subjectOf("b23-sheet-b", "core-002")} />
      </Scene>,
    );
    hover(screen.getByTestId("a"));
    openSheetBy(screen.getByTestId("b"));
    expect(openOverlays()).toEqual([INSPECT_SHEET]);
    expect(screen.getByTestId(INSPECT_SHEET)).toHaveAttribute("aria-label", defOf("core-002").name);
  });

  it("B23 opening CardDetail closes an open sheet", () => {
    const subject = subjectOf("b23-sheet", "core-043");
    const { rerender } = render(
      <Scene>
        <Trigger id="a" subject={subject} />
      </Scene>,
    );
    openSheetBy(screen.getByTestId("a"));
    expect(openOverlays()).toEqual([INSPECT_SHEET]);

    rerender(
      <Scene>
        <Trigger id="a" subject={subject} />
        <CardDetail def={defOf("core-002")} onClose={() => undefined} />
      </Scene>,
    );
    expect(openOverlays()).toEqual([INSPECT_DETAIL]);
  });

  it("B23 opening CardDetail closes an open preview", () => {
    const subject = subjectOf("b23-hover", "core-043");
    const { rerender } = render(
      <Scene>
        <Trigger id="a" subject={subject} />
      </Scene>,
    );
    hover(screen.getByTestId("a"));
    rerender(
      <Scene>
        <Trigger id="a" subject={subject} />
        <CardDetail def={defOf("core-002")} onClose={() => undefined} />
      </Scene>,
    );
    expect(openOverlays()).toEqual([INSPECT_DETAIL]);
  });

  it("B23 a sheet on a second card replaces the first card's sheet: one inspect-sheet, the second card's", () => {
    render(
      <Scene>
        <Trigger id="a" subject={subjectOf("b23-sheet-first", "core-043")} />
        <Trigger id="b" subject={subjectOf("b23-sheet-second", "core-002")} />
      </Scene>,
    );
    openSheetBy(screen.getByTestId("a"));
    expect(screen.getByTestId(INSPECT_SHEET)).toHaveAttribute("aria-label", defOf("core-043").name);

    openSheetBy(screen.getByTestId("b"));
    expect(openOverlays()).toEqual([INSPECT_SHEET]);
    expect(screen.getByTestId(INSPECT_SHEET)).toHaveAttribute("aria-label", defOf("core-002").name);
    expect(screen.getByTestId("a-open")).toHaveTextContent("none");
    expect(screen.getByTestId("b-open")).toHaveTextContent("sheet");
  });

  function DetailHost({ id, onClose }: { id: string; onClose: () => void }): ReactElement | null {
    const [open, setOpen] = useState(true);
    if (!open) return null;
    return (
      <CardDetail
        def={defOf(id)}
        onClose={() => {
          onClose();
          setOpen(false);
        }}
      />
    );
  }

  it("B23 a hover preview opening closes an open CardDetail", () => {
    const onClose = vi.fn<() => void>();
    render(
      <Scene>
        <Trigger id="a" subject={subjectOf("b23-detail-then-hover", "core-043")} />
        <DetailHost id="core-002" onClose={onClose} />
      </Scene>,
    );
    expect(openOverlays()).toEqual([INSPECT_DETAIL]);

    hover(screen.getByTestId("a"));
    expect(onClose).toHaveBeenCalled();
    expect(openOverlays()).toEqual([INSPECT_HOVER]);
    expect(nameIn(screen.getByTestId(INSPECT_HOVER))).toBe(defOf("core-043").name);
  });

  it("B23 a sheet opening closes an open CardDetail", () => {
    const onClose = vi.fn<() => void>();
    render(
      <Scene>
        <Trigger id="a" subject={subjectOf("b23-detail-then-sheet", "core-043")} />
        <DetailHost id="core-002" onClose={onClose} />
      </Scene>,
    );
    expect(openOverlays()).toEqual([INSPECT_DETAIL]);

    openSheetBy(screen.getByTestId("a"));
    expect(onClose).toHaveBeenCalled();
    expect(openOverlays()).toEqual([INSPECT_SHEET]);
    expect(screen.getByTestId(INSPECT_SHEET)).toHaveAttribute("aria-label", defOf("core-043").name);
  });

  it("B23 closeInspect(key) closes only that card's overlay, and closeInspect() closes any", () => {
    render(
      <Scene>
        <Trigger id="a" subject={subjectOf("b23-key-a", "core-043")} />
      </Scene>,
    );
    hover(screen.getByTestId("a"));

    act(() => {
      closeInspect("b23-some-other-card");
    });
    expect(screen.getByTestId(INSPECT_HOVER), "another key leaves it open").toBeInTheDocument();

    act(() => {
      closeInspect("b23-key-a");
    });
    expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();

    leave(screen.getByTestId("a"));
    hover(screen.getByTestId("a"));
    expect(screen.getByTestId(INSPECT_HOVER)).toBeInTheDocument();
    act(() => {
      closeInspect();
    });
    expect(openOverlays()).toEqual([]);
  });
});

// B24: long-press
describe("long-press (B24)", () => {
  it("B24 R2617000 with hover previews off, a touch held LONG_PRESS_MS opens inspect-sheet as a modal dialog named for the card, focused on inspect-close", () => {
    previewsOff();
    const { container } = render(
      <Scene>
        <Trigger id="a" subject={subjectOf("b24-open", "core-043")} />
      </Scene>,
    );
    const trigger = screen.getByTestId("a");
    press(trigger, "touch");
    advance(LONG_PRESS_MS - 1);
    expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();

    advance(1);
    const sheet = screen.getByTestId(INSPECT_SHEET);
    expect(container.contains(sheet), "a portal into document.body").toBe(false);
    expect(document.body.contains(sheet)).toBe(true);
    expect(sheet).toHaveAttribute("role", "dialog");
    expect(sheet).toHaveAttribute("aria-modal", "true");
    expect(sheet).toHaveAttribute("aria-label", defOf("core-043").name);
    expect(screen.getByTestId(INSPECT_CLOSE)).toHaveFocus();
    expect(nameIn(sheet)).toBe(defOf("core-043").name);
    expect(screen.getByTestId("a-open")).toHaveTextContent("sheet");
  });

  it("B24 with onLongPress the long-press calls it once instead of opening the sheet", () => {
    const onLongPress = vi.fn<() => void>();
    render(<Trigger id="a" subject={subjectOf("b24-callback", "core-043")} options={{ onLongPress }} />);
    longPress(screen.getByTestId("a"));
    expect(onLongPress).toHaveBeenCalledTimes(1);
    expect(openOverlays()).toEqual([]);
  });

  it("B24 R3893000 with touchSheet true a touch hold opens the inspect sheet directly even with hoverPreviews on", () => {
    render(
      <Scene>
        <Trigger id="a" subject={subjectOf("b24-touch-sheet", "core-043")} options={{ touchSheet: true }} />
      </Scene>,
    );
    const trigger = screen.getByTestId("a");
    press(trigger, "touch");
    advance(LONG_PRESS_MS);
    const sheet = screen.getByTestId(INSPECT_SHEET);
    expect(document.body.contains(sheet)).toBe(true);
    expect(sheet).toHaveAttribute("role", "dialog");
    expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();
  });

  it("B24 R3893000 with touchSheet true a mouse click-and-hold calls onLongPress instead of opening the sheet", () => {
    const onLongPress = vi.fn();
    render(
      <Trigger
        id="a"
        subject={subjectOf("b24-mouse-hold", "core-043")}
        options={{ touchSheet: true, holdAnyPointer: true, onLongPress }}
      />,
    );
    const trigger = screen.getByTestId("a");
    press(trigger, "mouse");
    advance(LONG_PRESS_MS);
    expect(onLongPress).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();
  });

  it("B24 a touch that moves more than LONG_PRESS_SLOP_PX cancels the long-press", () => {
    render(<Trigger id="a" subject={subjectOf("b24-slop-over", "core-043")} />);
    const trigger = screen.getByTestId("a");
    press(trigger, "touch");
    move(trigger, "touch", START_X, START_Y + LONG_PRESS_SLOP_PX + 1);
    advance(LONG_PRESS_MS * 2);
    expect(openOverlays()).toEqual([]);
  });

  it("B24 moving out past the slop and back again does not revive the long-press", () => {
    render(<Trigger id="a" subject={subjectOf("b24-slop-back", "core-043")} />);
    const trigger = screen.getByTestId("a");
    press(trigger, "touch");
    move(trigger, "touch", START_X + LONG_PRESS_SLOP_PX + 5, START_Y);
    move(trigger, "touch", START_X, START_Y);
    advance(LONG_PRESS_MS * 2);
    expect(openOverlays()).toEqual([]);
  });

  it("B24 a move of exactly LONG_PRESS_SLOP_PX does not cancel it", () => {
    render(<Trigger id="a" subject={subjectOf("b24-slop-edge", "core-043")} />);
    const trigger = screen.getByTestId("a");
    press(trigger, "touch");
    move(trigger, "touch", START_X + LONG_PRESS_SLOP_PX, START_Y);
    advance(LONG_PRESS_MS);
    expect(openOverlays()).toEqual([INSPECT_HOVER]);
  });

  it("B24 lifting before LONG_PRESS_MS cancels the long-press, and the tap's click still goes through", () => {
    const onClick = vi.fn<() => void>();
    render(<Trigger id="a" subject={subjectOf("b24-tap", "core-043")} onClick={onClick} />);
    const trigger = screen.getByTestId("a");
    press(trigger, "touch");
    advance(LONG_PRESS_MS - 1);
    lift(trigger, "touch");
    advance(LONG_PRESS_MS * 2);
    expect(openOverlays()).toEqual([]);
    fireEvent.click(trigger);
    expect(onClick).toHaveBeenCalledTimes(1);
  });

  it("B24 a pointercancel cancels the long-press", () => {
    render(<Trigger id="a" subject={subjectOf("b24-cancel", "core-043")} />);
    const trigger = screen.getByTestId("a");
    press(trigger, "touch");
    fireEvent.pointerCancel(trigger, pointerInit("touch"));
    advance(LONG_PRESS_MS * 2);
    expect(openOverlays()).toEqual([]);
  });

  it("B24 a mouse or pen press held LONG_PRESS_MS opens no sheet", () => {
    const onLongPress = vi.fn<() => void>();
    render(<Trigger id="a" subject={subjectOf("b24-mouse", "core-043")} options={{ onLongPress }} />);
    const trigger = screen.getByTestId("a");
    for (const kind of ["mouse", "pen"] as const) {
      press(trigger, kind);
      advance(LONG_PRESS_MS * 2);
      lift(trigger, kind);
    }
    expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();
    expect(onLongPress).not.toHaveBeenCalled();
  });

  it("B24 R2617000 the click after a hold on a legal board card on your own turn is swallowed, so the Board's onClick is not called", () => {
    const view = fullBoardView();
    expect(view.active, "the fixture is the viewer's turn").toBe(view.viewer);
    const unit = yourUnit(view, 0);
    const id = testid.card(unit.instanceId);
    const onClick = vi.fn<(target: ClickTarget) => void>();
    renderBoard(view, { highlight: { legal: new Set([id]), selected: new Set() }, onClick });

    const card = screen.getByTestId(id);
    press(card, "touch");
    advance(LONG_PRESS_MS);
    expect(openOverlays()).toEqual([INSPECT_HOVER]);
    lift(card, "touch");
    fireEvent.click(card);
    expect(onClick).not.toHaveBeenCalled();
  });

  it("B24 a board card clicked with no long-press still reaches the Board's onClick", () => {
    const view = fullBoardView();
    const unit = yourUnit(view, 0);
    const id = testid.card(unit.instanceId);
    const onClick = vi.fn<(target: ClickTarget) => void>();
    renderBoard(view, { highlight: { legal: new Set([id]), selected: new Set() }, onClick });

    realClick(screen.getByTestId(id));
    expect(onClick).toHaveBeenCalledTimes(1);
    expect(onClick).toHaveBeenCalledWith({ on: "unit", instanceId: unit.instanceId, side: "you", lane: 1 });
  });

  it("B24 the suppressor swallows the next click only", () => {
    const onClick = vi.fn<() => void>();
    render(<Trigger id="a" subject={subjectOf("b24-once", "core-043")} options={{ onLongPress: () => undefined }} onClick={onClick} />);
    const trigger = screen.getByTestId("a");
    longPress(trigger);
    fireEvent.click(trigger);
    expect(onClick, "the click the long-press ended in").not.toHaveBeenCalled();
    fireEvent.click(trigger);
    expect(onClick, "the one after it").toHaveBeenCalledTimes(1);
  });

  for (const row of [
    { name: "after CLICK_SUPPRESS_MS", key: "b24-expire", touch: false },
    { name: "on the next pointerdown", key: "b24-rearm", touch: true },
  ]) {
    it(`B24 the suppressor disarms ${row.name}`, () => {
      const onClick = vi.fn<() => void>();
      render(<Trigger id="a" subject={subjectOf(row.key, "core-043")} options={{ onLongPress: () => undefined }} onClick={onClick} />);
      const trigger = screen.getByTestId("a");
      longPress(trigger);
      if (row.touch) {
        press(trigger, "touch");
        lift(trigger, "touch");
      } else {
        advance(CLICK_SUPPRESS_MS);
      }
      fireEvent.click(trigger);
      expect(onClick).toHaveBeenCalledTimes(1);
    });
  }

  it("B24 contextmenu is prevented while a touch press is pending and after it has fired", () => {
    render(<Trigger id="a" subject={subjectOf("b24-menu", "core-043")} options={{ onLongPress: () => undefined }} />);
    const trigger = screen.getByTestId("a");
    press(trigger, "touch");
    expect(contextMenu(trigger, "touch"), "pending").toBe(false);
    advance(LONG_PRESS_MS);
    expect(contextMenu(trigger, "touch"), "fired").toBe(false);
    lift(trigger, "touch");
  });

  it("B24 a mouse right-click on a trigger without onContextMenu is left alone and opens nothing", () => {
    render(<Trigger id="a" subject={subjectOf("b24-right", "core-043")} />);
    expect(contextMenu(screen.getByTestId("a"), "mouse"), "the native menu is not prevented").toBe(true);
    advance(LONG_PRESS_MS * 2);
    expect(openOverlays()).toEqual([]);
  });

  it("B38 (hook) a mouse right-click with onContextMenu calls it and prevents the native menu", () => {
    const onContextMenu = vi.fn<() => void>();
    render(<Trigger id="a" subject={subjectOf("b24-right-db", "core-043")} options={{ onContextMenu }} />);
    expect(contextMenu(screen.getByTestId("a"), "mouse")).toBe(false);
    expect(onContextMenu).toHaveBeenCalledTimes(1);
  });
});

// #7349: every hover-only word on a card face opens on touch
describe("#7349 the sheet spells the face's own hover-only words", () => {
  it("#7349 a long press spells a crowded tag row's full words in the sheet", () => {
    previewsOff();
    // Profe Yates' four tags, as R5375000's CardFace test builds them.
    const tags: Tag[] = ["Human", "Felinor", "Catalyst", "Acclaimed"];
    const face = faceModel({ defId: "core-002", def: { ...defOf("core-002"), tags }, radiant: false });
    // The premise the sheet proves: the face prints each tag short, the whole word in the hover title only.
    expect(face.tagChips.map((chip) => chip.full)).toEqual(tags);
    expect(face.tagChips.every((chip) => chip.text !== chip.full)).toBe(true);
    render(
      <Scene>
        <Trigger id="a" subject={{ key: "7349-tags", face }} />
      </Scene>,
    );
    longPress(screen.getByTestId("a"));
    const sheet = screen.getByTestId(INSPECT_SHEET);
    expect(sheet).toHaveAttribute("aria-label", face.name);
    const row = must(sheet.querySelector('[data-state="tags"]'), "a tags line in the sheet");
    for (const word of tags) {
      expect(row.textContent).toContain(word);
    }
  });

  it("#7349 a long press spells the set's name in the sheet, and no tags line for one whole tag", () => {
    previewsOff();
    // core-002 prints one whole tag, so its face holds no tag tooltip.
    const face = faceOf("core-002");
    expect(face.tagChips.every((chip) => chip.text === chip.full)).toBe(true);
    const set = must(face.set, "core-002 has a set");
    render(
      <Scene>
        <Trigger id="a" subject={{ key: "7349-set", face }} />
      </Scene>,
    );
    longPress(screen.getByTestId("a"));
    const sheet = screen.getByTestId(INSPECT_SHEET);
    const label = setMarkOf(set).label;
    expect(must(sheet.querySelector('[data-state="set"]'), "a set line in the sheet").textContent).toContain(label);
    expect(sheet.querySelector('[data-state="tags"]'), "one whole tag prints no tags line").toBeNull();
  });

  it("#7432 tapping the sheet complexity rating reads its caveat", () => {
    previewsOff();
    render(
      <Scene>
        <Trigger id="a" subject={subjectOf("7432-sheet", "meditative-053")} />
      </Scene>,
    );
    longPress(screen.getByTestId("a"));
    const sheet = screen.getByTestId(INSPECT_SHEET);
    const rating = within(sheet).getByTestId(INSPECT_COMPLEXITY);
    expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();
    fireEvent.click(rating);
    expect(screen.getByTestId(BADGE_BUBBLE_TESTID)).toHaveTextContent("From the card's current script");
    expect(rating).toHaveAttribute("title", "From the card's current script");
    expect(screen.getByTestId(INSPECT_SHEET), "reading the caveat leaves the sheet open").toBeInTheDocument();
  });

  /** The sheet a long press opens for `face`, previews off. */
  function sheetFor(face: FaceModel, key: string): HTMLElement {
    previewsOff();
    render(
      <Scene>
        <Trigger id="a" subject={{ key, face }} />
      </Scene>,
    );
    longPress(screen.getByTestId("a"));
    return screen.getByTestId(INSPECT_SHEET);
  }

  it("#7415 the sheet's set line holds the set name the collection's detail line prints", () => {
    const def = defOf("core-002");
    const set = t(must(def.set, "core-002 has a set"));
    const sheet = sheetFor(faceOf("core-002"), "7415-base");
    const line = must(sheet.querySelector('[data-state="set"]'), "a set line in the sheet");
    expect(line.textContent).toContain(set);
    expect(detailMetaLine(def)).toContain(set);
  });

  it("#7415 the Radiant face's sheet prints the card's set too", () => {
    const def = defOf("core-002");
    const set = t(must(def.set, "core-002 has a set"));
    const sheet = sheetFor(faceOf("core-002", true), "7415-radiant");
    const line = must(sheet.querySelector('[data-state="set"]'), "a set line in the Radiant sheet");
    expect(line.textContent).toContain(set);
    expect(line).toHaveAttribute("data-set", def.set ?? "");
  });

  it("#7415 a Glitch card's sheet and a set-less face print no set line", () => {
    const glitch = faceModel({ defId: GLITCH_DEF_ID, def: { ...defOf("core-002"), id: GLITCH_DEF_ID }, radiant: false });
    expect(sheetFor(glitch, "7415-glitch").querySelector('[data-state="set"]')).toBeNull();
    cleanup();
    act(() => {
      closeInspect();
    });
    const setless = faceModel({ defId: "core-002", def: defOf("core-002"), radiant: false });
    expect(setless.set).not.toBeNull();
    expect(sheetFor({ ...setless, set: null }, "7415-setless").querySelector('[data-state="set"]')).toBeNull();
  });

  it("#7415 the set line follows the reader's language", async () => {
    const def = defOf("core-002");
    expect(def.set).toBe("Core");
    const sheet = sheetFor(faceOf("core-002"), "7415-lang");
    const line = must(sheet.querySelector('[data-state="set"]'), "a set line in the sheet");
    expect(line.textContent).toContain("Core");
    vi.useRealTimers();
    await act(async () => {
      await setLocale("zh-CN");
    });
    expect(line.textContent).toContain("核心");
    expect(line.textContent).not.toContain("Core");
    resetLocaleForTests();
  });
});

// R2617000: a touch hold is the hover, the preview open while the finger is down, on either turn

describe("a touch hold is the hover (R2617000)", () => {
  it("R2617000 a held touch opens the preview, not the sheet, and lifting closes it", () => {
    render(
      <Scene>
        <Trigger id="a" subject={subjectOf("hold-open", "core-043")} />
      </Scene>,
    );
    const trigger = screen.getByTestId("a");
    press(trigger, "touch");
    advance(LONG_PRESS_MS - 1);
    expect(openOverlays()).toEqual([]);
    advance(1);
    expect(openOverlays()).toEqual([INSPECT_HOVER]);
    expect(nameIn(screen.getByTestId(INSPECT_HOVER))).toBe(defOf("core-043").name);
    expect(screen.getByTestId("a-open")).toHaveTextContent("hover");
    lift(trigger, "touch");
    expect(openOverlays()).toEqual([]);
    expect(screen.getByTestId("a-open")).toHaveTextContent("none");
  });

  it("R2617000 a pointercancel closes the preview a hold opened", () => {
    render(<Trigger id="a" subject={subjectOf("hold-cancel", "core-043")} />);
    const trigger = screen.getByTestId("a");
    press(trigger, "touch");
    advance(LONG_PRESS_MS);
    expect(screen.getByTestId(INSPECT_HOVER)).toBeInTheDocument();
    fireEvent.pointerCancel(trigger, pointerInit("touch"));
    expect(openOverlays()).toEqual([]);
  });

  it("R2617000 a move past LONG_PRESS_SLOP_PX closes the preview a hold opened", () => {
    render(<Trigger id="a" subject={subjectOf("hold-drift", "core-043")} />);
    const trigger = screen.getByTestId("a");
    press(trigger, "touch");
    advance(LONG_PRESS_MS);
    expect(screen.getByTestId(INSPECT_HOVER)).toBeInTheDocument();
    move(trigger, "touch", START_X + LONG_PRESS_SLOP_PX, START_Y);
    expect(screen.getByTestId(INSPECT_HOVER), "still inside the slop").toBeInTheDocument();
    move(trigger, "touch", START_X + LONG_PRESS_SLOP_PX + 1, START_Y);
    expect(openOverlays()).toEqual([]);
  });

  it("R2617000 the click after a hold is swallowed, and the next one goes through", () => {
    const onClick = vi.fn<() => void>();
    render(<Trigger id="a" subject={subjectOf("hold-click", "core-043")} onClick={onClick} />);
    const trigger = screen.getByTestId("a");
    press(trigger, "touch");
    advance(LONG_PRESS_MS);
    lift(trigger, "touch");
    fireEvent.click(trigger);
    expect(onClick, "the click the hold ended in").not.toHaveBeenCalled();
    fireEvent.click(trigger);
    expect(onClick, "the one after it").toHaveBeenCalledTimes(1);
  });

  it("R2617000 with hover previews off a hold opens the sheet, which stays open on the lift, and swallows the lift's click", () => {
    previewsOff();
    const onClick = vi.fn<() => void>();
    render(<Trigger id="a" subject={subjectOf("hold-off", "core-043")} onClick={onClick} />);
    const trigger = screen.getByTestId("a");
    press(trigger, "touch");
    advance(LONG_PRESS_MS);
    expect(openOverlays()).toEqual([INSPECT_SHEET]);
    lift(trigger, "touch");
    fireEvent.click(trigger);
    expect(onClick).not.toHaveBeenCalled();
    expect(openOverlays()).toEqual([INSPECT_SHEET]);
  });

  it("R2617000 onLongPress still wins over the hold's preview, and lifting opens and closes nothing", () => {
    const onLongPress = vi.fn<() => void>();
    render(<Trigger id="a" subject={subjectOf("hold-callback", "core-043")} options={{ onLongPress }} />);
    const trigger = screen.getByTestId("a");
    press(trigger, "touch");
    advance(LONG_PRESS_MS);
    expect(onLongPress).toHaveBeenCalledTimes(1);
    expect(openOverlays()).toEqual([]);
    lift(trigger, "touch");
    expect(openOverlays()).toEqual([]);
  });

  for (const turn of ["your", "the opponent's"] as const) {
    const active = turn === "your" ? "p1" : "p2";

    it(`R2617000 on ${turn} turn a hold on a hand card or a unit shows its preview while the finger is down`, () => {
      const view = fullBoardView({ active });
      const card = must(Array.isArray(view.you.hand) ? view.you.hand[0] : null, "a hand card");
      renderBoard(view);
      for (const el of [screen.getByTestId(testid.handCard(card.instanceId)), screen.getByTestId(testid.card(yourUnit(view, 0).instanceId))]) {
        press(el, "touch");
        advance(LONG_PRESS_MS);
        expect(openOverlays()).toEqual([INSPECT_HOVER]);
        lift(el, "touch");
        expect(openOverlays()).toEqual([]);
      }
    });

    it(`R2617000 R370 on ${turn} turn a hold on a face-down backrow card shows its back's preview`, () => {
      renderBoard(fullBoardView({ active }));
      const zone = screen.getByTestId(testid.zone("you", "backrow", 3));
      const back = must(zone.querySelector(".card-back"), "a card back in the face-down zone");
      press(back, "touch");
      advance(LONG_PRESS_MS);
      const preview = screen.getByTestId(INSPECT_FACE_DOWN);
      expect(preview.textContent).toContain("Face-down Trap");
      expect(preview.closest('[role="dialog"]'), "a preview, not the modal sheet").toBeNull();
      lift(back, "touch");
      expect(screen.queryByTestId(INSPECT_FACE_DOWN)).toBeNull();
    });

    it(`R2617000 on ${turn} turn a hold on a browsable pile shows its list preview`, () => {
      renderBoard(fullBoardView({ active }));
      const pile = screen.getByTestId(testid.graveyard("you"));
      press(pile, "touch");
      advance(LONG_PRESS_MS);
      expect(screen.getByTestId(INSPECT_LIST_HOVER)).toBeInTheDocument();
      lift(pile, "touch");
      expect(screen.queryByTestId(INSPECT_LIST_HOVER)).toBeNull();
    });
  }
});

describe("closing the sheet and the detail (B25)", () => {
  function openSheet(key: string): HTMLElement {
    render(
      <Scene>
        <Trigger id="a" subject={subjectOf(key, "core-043")} />
      </Scene>,
    );
    const outside = screen.getByTestId("outside");
    outside.focus();
    expect(outside).toHaveFocus();
    openSheetBy(screen.getByTestId("a"));
    expect(screen.getByTestId(INSPECT_SHEET)).toBeInTheDocument();
    return outside;
  }

  for (const row of [
    {
      name: "inspect-close",
      key: "b25-close",
      close: () => realClick(screen.getByTestId(INSPECT_CLOSE)),
    },
    {
      name: "inspect-scrim",
      key: "b25-scrim",
      close: () => realClick(screen.getByTestId(INSPECT_SCRIM)),
    },
    {
      name: "Escape",
      key: "b25-escape",
      close: () => fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" }),
    },
  ]) {
    it(`B25 ${row.name} closes the sheet and gives focus back`, () => {
      const outside = openSheet(row.key);
      row.close();
      expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();
      expect(outside).toHaveFocus();
    });
  }

  for (const path of ["inspect-close", "inspect-scrim", "Escape"] as const) {
    it(`B25 CardDetail asks to close on ${path}`, () => {
      const onClose = vi.fn<() => void>();
      render(<CardDetail def={defOf("core-043")} onClose={onClose} />);
      expect(screen.getByTestId(INSPECT_DETAIL)).toBeInTheDocument();
      if (path === "inspect-close") realClick(screen.getByTestId(INSPECT_CLOSE));
      if (path === "inspect-scrim") realClick(screen.getByTestId(INSPECT_SCRIM));
      if (path === "Escape") fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" });
      // The caller owns the open state, so the detail stays mounted: it only has to ask to close.
      expect(onClose).toHaveBeenCalled();
    });
  }

  it("B25 closing CardDetail gives focus back to the element that had it", () => {
    function DetailHost(): ReactElement {
      const [open, setOpen] = useState(false);
      return (
        <>
          <button type="button" data-testid="opener" onClick={() => setOpen(true)}>
            open
          </button>
          {open && <CardDetail def={defOf("core-043")} onClose={() => setOpen(false)} />}
        </>
      );
    }
    render(<DetailHost />);
    const opener = screen.getByTestId("opener");
    opener.focus();
    fireEvent.click(opener);
    expect(screen.getByTestId(INSPECT_DETAIL)).toBeInTheDocument();

    realClick(screen.getByTestId(INSPECT_CLOSE));
    expect(screen.queryByTestId(INSPECT_DETAIL)).toBeNull();
    expect(opener).toHaveFocus();
  });
});

describe("Tab stays inside a modal overlay (B25)", () => {
  function tabFrom(element: Element, shift = false): boolean {
    // fireEvent returns false when a handler called preventDefault.
    return fireEvent.keyDown(element, { key: "Tab", shiftKey: shift });
  }

  it("B25 Tab from Close, the last control of the detail, goes to its first control, never to the page behind", () => {
    render(
      <>
        <button type="button" data-testid="behind">
          behind
        </button>
        <CardDetail
          def={defOf("core-043")}
          onClose={() => undefined}
          actions={
            <button type="button" data-testid="detail-action">
              Add
            </button>
          }
        />
      </>,
    );
    const close = screen.getByTestId(INSPECT_CLOSE);
    const action = screen.getByTestId("detail-action");
    // R2098000: the base face's Cry term is the detail's first control, before History (R388) and the caller's actions.
    const first = must(screen.getByTestId(INSPECT_FACE_BASE).querySelector<HTMLElement>('.cf-term[data-term="Cry"]'), "the base face's Cry");
    expect(close).toHaveFocus();

    expect(tabFrom(close)).toBe(false);
    expect(first).toHaveFocus();
    expect(screen.getByTestId(INSPECT_DETAIL).contains(document.activeElement)).toBe(true);

    expect(tabFrom(first, true)).toBe(false);
    expect(close).toHaveFocus();

    // A Tab between two controls inside is left to the browser.
    close.blur();
    action.focus();
    expect(tabFrom(action)).toBe(true);
  });

  it("B25 focus that has escaped the dialog is pulled back in by the next Tab", () => {
    render(
      <>
        <button type="button" data-testid="behind">
          behind
        </button>
        <CardDetail def={defOf("core-043")} onClose={() => undefined} />
      </>,
    );
    const behind = screen.getByTestId("behind");
    behind.focus();
    expect(tabFrom(behind)).toBe(false);
    expect(screen.getByTestId(INSPECT_DETAIL).contains(document.activeElement)).toBe(true);
  });

  it("B25 the sheet traps Tab too: Close is its only control, so Tab keeps it", () => {
    // R2098000: a term would be a control here; Mr. Vanilla prints none, so Close is the only one.
    render(
      <Scene>
        <Trigger id="a" subject={subjectOf("b25-trap-sheet", "core-008")} />
      </Scene>,
    );
    openSheetBy(screen.getByTestId("a"));
    const close = screen.getByTestId(INSPECT_CLOSE);
    expect(close).toHaveFocus();
    expect(tabFrom(close)).toBe(false);
    expect(close).toHaveFocus();
    expect(tabFrom(close, true)).toBe(false);
    expect(close).toHaveFocus();
  });
});

describe("events inside an overlay stay inside it (B25)", () => {
  it("B25 the fence itself catches an event that nothing stops (the control)", () => {
    const spies = fenceSpies();
    render(
      <Fence spies={spies}>
        <Trigger id="a" subject={subjectOf("b25-control", "core-043")} />
      </Fence>,
    );
    fireEvent.click(screen.getByTestId("fence-control"));
    expect(spies.click).toHaveBeenCalledTimes(1);
  });

  for (const container of ["hover preview", "sheet", "CardDetail"] as const) {
    it(`B25 no event inside the ${container} reaches an ancestor's handler`, () => {
      const spies = fenceSpies();
      if (container === "CardDetail") {
        render(
          <Fence spies={spies}>
            <CardDetail def={defOf("core-043")} onClose={() => undefined} />
          </Fence>,
        );
      } else {
        render(
          <Fence spies={spies}>
            <Trigger id="a" subject={subjectOf(container === "hover preview" ? "b25-hover" : "b25-sheet", "core-043")} />
          </Fence>,
        );
      }
      if (container === "hover preview") hover(screen.getByTestId("a"));
      if (container === "sheet") openSheetBy(screen.getByTestId("a"));
      const overlay = screen.getByTestId(
        container === "hover preview" ? INSPECT_HOVER : container === "sheet" ? INSPECT_SHEET : INSPECT_DETAIL,
      );
      clearSpies(spies);
      fireEverything(faceIn(overlay));
      if (container !== "hover preview") {
        fireEvent.keyDown(screen.getByTestId(INSPECT_CLOSE), { key: "Enter" });
        realClick(screen.getByTestId(INSPECT_CLOSE));
      }
      if (container === "CardDetail") realClick(screen.getByTestId(INSPECT_SCRIM));
      expectFenceUntouched(spies);
    });
  }

  it("B25 clicks and keys inside a board card's sheet never reach the Board's onClick", () => {
    const view = fullBoardView();
    const unit = yourUnit(view, 0);
    const cardId = testid.card(unit.instanceId);
    // The zone is legal too, so anything that bubbled out of the portal into `Zone` would report.
    const zoneId = testid.zone("you", "units", 1);
    const onClick = vi.fn<(target: ClickTarget) => void>();
    renderBoard(view, { highlight: { legal: new Set([cardId, zoneId]), selected: new Set() }, onClick });

    openSheetBy(screen.getByTestId(cardId));
    const sheet = screen.getByTestId(INSPECT_SHEET);
    realClick(faceIn(sheet));
    fireEvent.keyDown(faceIn(sheet), { key: "Enter" });
    fireEvent.keyDown(screen.getByTestId(INSPECT_CLOSE), { key: " " });
    realClick(screen.getByTestId(INSPECT_CLOSE));
    expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();
    expect(onClick).not.toHaveBeenCalled();

    // The control: once the suppressor has run out, the same card reports a click as before.
    advance(CLICK_SUPPRESS_MS);
    fireEvent.click(screen.getByTestId(cardId));
    expect(onClick).toHaveBeenCalled();
  });
});

describe("the glossary (B26)", () => {
  /** A face of a definition made for this test: the text and the keywords it names, one face for both. */
  function probe(id: string, name: string, text: string, keywords: Keyword[], radiant: boolean): FaceModel {
    const base = defOf("core-001");
    const def: CardDef = { ...base, id, name, base: { ...base.base, text, keywords }, radiant: { ...base.radiant, text, keywords } };
    return faceModel({ defId: id, def, radiant });
  }

  const ORDERED_FACE: FaceModel = probe(
    "glossary-order-probe",
    "Glossary Order Probe",
    "Death: deal 2. Cry: draw 1. Lifesteal. Cry: again",
    [{ kind: "Taunt" }, { kind: "Lifesteal" }, { kind: "Rush" }],
    true,
  );
  // R4747000: the probe's keywords arrive as Taunt, Lifesteal, Rush; the face sorts them, so the
  // keywords the text did not list follow in the fixed line order (Rush before Taunt).
  const ORDER: GlossaryTermId[] = ["Death", "Cry", "Lifesteal", "Rush", "Taunt"];

  const BARE_FACE: FaceModel = probe("glossary-empty-probe", "Glossary Empty Probe", "", [], false);

  it("B26 lists the text's terms in order, then keywords not yet listed, each with its label and rule", () => {
    expect(glossaryFor(ORDERED_FACE).map((entry) => entry.id), "glossaryFor agrees with the order B26 states").toEqual(ORDER);

    render(<Trigger id="a" subject={{ key: "b26-order", face: ORDERED_FACE }} />);
    hover(screen.getByTestId("a"));
    const preview = screen.getByTestId(INSPECT_HOVER);
    expect(glossaryTerms(preview)).toEqual(ORDER);

    const items = Array.from(within(preview).getByTestId(INSPECT_GLOSSARY).querySelectorAll("li"));
    for (const [i, id] of ORDER.entries()) {
      const item = must(items[i], `glossary item ${String(i)}`);
      expect(item.querySelector("strong"), `${id}'s label`).toHaveTextContent(GLOSSARY[id].label);
      expect(item, `${id}'s rule`).toHaveTextContent(GLOSSARY[id].rule);
    }
  });

  it("B26 the sheet carries the same glossary, in the same order", () => {
    render(<Trigger id="a" subject={{ key: "b26-sheet", face: ORDERED_FACE }} />);
    openSheetBy(screen.getByTestId("a"));
    expect(glossaryTerms(screen.getByTestId(INSPECT_SHEET))).toEqual(ORDER);
  });

  it("B26 a real card's glossary is glossaryFor its face", () => {
    const face = faceOf("core-003", true);
    const expected = glossaryFor(face).map((entry) => entry.id);
    expect(expected.length, "core-003's radiant face names several terms").toBeGreaterThan(1);

    render(<Trigger id="a" subject={{ key: "b26-real", face }} />);
    hover(screen.getByTestId("a"));
    expect(glossaryTerms(screen.getByTestId(INSPECT_HOVER))).toEqual(expected);
  });

  it("B26 a base face's glossary leaves out a keyword only the radiant face has", () => {
    const def = defOf("core-011");
    expect(def.radiant.keywords.map((k) => k.kind)).toContain("Charge");
    render(<Trigger id="a" subject={{ key: "b26-base", face: faceOf("core-011") }} />);
    hover(screen.getByTestId("a"));
    const terms = glossaryTerms(screen.getByTestId(INSPECT_HOVER));
    expect(terms).toEqual(["Rush", "First Strike"]);
    expect(terms).not.toContain("Charge");
  });

  // SPEC §8: a radiant cell that lists keywords without "Plus" is the radiant form's complete list,
  // so a keyword only the base form has is neither printed on the radiant face nor explained by it.
  it("B26 a radiant face's glossary follows what it prints, never a base keyword its cell replaced (core-056, core-025)", () => {
    const jilliax = glossaryFor(faceOf("core-056", true)).map((entry) => entry.id);
    expect(jilliax).toEqual(["Rush", "Taunt", "Lifesteal", "Divine Shield", "Reborn", "Embiggened", "Equip"]);
    expect(jilliax).not.toContain("Charge");
    expect(jilliax).not.toContain("Indestructible");
    expect(glossaryFor(faceOf("core-025", true)).map((entry) => entry.id)).toEqual(["Armor", "Reborn"]);

    render(<Trigger id="a" subject={{ key: "b26-radiant", face: faceOf("core-056", true) }} />);
    hover(screen.getByTestId("a"));
    expect(glossaryTerms(screen.getByTestId(INSPECT_HOVER))).toEqual(jilliax);
  });

  it("B26 a keyword the text already names is listed once", () => {
    const def = defOf("core-003");
    // R4747000: the keyword line prints Can't attack and Can't Defend first.
    expect(def.base.text).toBe("Can't attack, Can't Defend, Taunt, Divine Shield, Reborn");
    render(<Trigger id="a" subject={{ key: "b26-once", face: faceOf("core-003") }} />);
    hover(screen.getByTestId("a"));
    // R5722000: Can't attack and Can't Defend print bold and have no line.
    expect(glossaryTerms(screen.getByTestId(INSPECT_HOVER))).toEqual(["Taunt", "Divine Shield", "Reborn"]);
  });

  it("R5722000 B26 the glossary panel leaves out a term that prints bold with no tooltip", () => {
    const face = probe(
      "glossary-notip-probe",
      "Glossary No-tip Probe",
      "Steal an enemy Unit. Start of turn: Buff this. Taunt.",
      [{ kind: "Taunt" }, { kind: "Can't Defend" }],
      false,
    );
    expect(glossaryFor(face).map((entry) => entry.id)).toEqual(["Taunt"]);

    render(<Trigger id="a" subject={{ key: "r5722000-hover", face }} />);
    hover(screen.getByTestId("a"));
    const preview = screen.getByTestId(INSPECT_HOVER);
    expect(glossaryTerms(preview)).toEqual(["Taunt"]);
    expect(preview.querySelector('.cf-term[data-term="Steal"]')).not.toBeNull();
    act(() => {
      closeInspect();
    });
    cleanup();

    render(<Trigger id="a" subject={{ key: "r5722000-sheet", face }} />);
    openSheetBy(screen.getByTestId("a"));
    expect(glossaryTerms(screen.getByTestId(INSPECT_SHEET))).toEqual(["Taunt"]);
  });

  it("B26 a face with no terms and no keywords renders no inspect-glossary at all", () => {
    expect(glossaryFor(BARE_FACE)).toEqual([]);
    render(<Trigger id="a" subject={{ key: "b26-empty", face: BARE_FACE }} />);
    hover(screen.getByTestId("a"));
    expect(screen.getByTestId(INSPECT_HOVER)).toBeInTheDocument();
    expect(screen.queryByTestId(INSPECT_GLOSSARY)).toBeNull();
  });
});
