// The Activate control on the board (R384, its presentation R510), Heroic Power through the same
// build, the play's new payments in the inline pickers (B5 E5, E11, E19) and "Play" in the
// graveyard pile (B5 E11), rendered from fixture views and driven through `<Game/>` as a player
// drives it. Every action expected is a body the fixture's `legal` array lists (CLAUDE.md rule 7).

import { CATALOG } from "@jackioh/cards";
import type { ActionBody, ActivationSource, ActivationView, CardView, HeroPowerView, PlayerView, Selection } from "@jackioh/shared";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { closeInspect } from "../cards/index.ts";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { __resetSettingsForTests } from "../settings/index.ts";
import { renderBoard } from "../test/board.tsx";
import { baseView, card, emptySide, faceUpBackrow, heroPower, unit } from "../test/fixtures.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { readSheet } from "../test/setup.ts";
import { abilityLabel, cooldownWords, usesText, usesWords } from "./ActivateControl.tsx";
import Game from "./Game.tsx";
import { IDLE, highlightFor } from "./actions.ts";
import { CatalogContext, lookupFromDefs } from "./catalog.ts";
import { testid, type BoardProps } from "./contract.ts";
import { DRAG_THRESHOLD_PX } from "./drag/model.ts";

const lookup = lookupFromDefs(CATALOG);

// Fixtures

const PING: ActivationView = { ability: "ping", label: "Deal {damage} damage.", usesLeft: 1, usable: true };
const PING_TWICE: ActivationView = { ability: "ping", label: "Deal {damage} damage.", usesLeft: 2, usable: true };
const TURTLE: ActivationView = {
  ability: "turtle",
  label: "Tribute a Unit. Deal damage equal to its Attack to any target.",
  usesLeft: null,
  usable: true,
};
const USED: ActivationView = {
  ability: "punish",
  label: "Choose one",
  usesLeft: 0,
  usable: false,
  reason: "that ability has already been used this turn",
};
const PUNISH: ActivationView = { ...USED, usesLeft: 1, usable: true, reason: undefined } as ActivationView;

const SECOND_POWER: HeroPowerView = { instanceId: "power-2", defId: "core-098", name: "draw", title: "Life Tap", x: 1, usedThisTurn: false };

/**
 * `act1` Brother Ping (one ability, its damage moved to 3), `act2` a Turtinator listing two
 * abilities, `fs1` a Field Spell whose ability is spent (greyed), `fs2` one with modes.
 */
function activateView(over: { act1?: ActivationView[]; fs1?: ActivationView[] } = {}): PlayerView {
  return baseView({
    you: emptySide("p1", {
      hero: { health: 30, armor: 0, powers: [heroPower, SECOND_POWER], power: heroPower },
      hand: [
        card({ instanceId: "h1", defId: "core-002" }),
        card({ instanceId: "h2", defId: "core-019" }),
        card({ instanceId: "h3", defId: "core-005" }),
        card({ instanceId: "h4", defId: "core-008" }),
      ],
      units: [
        unit("p1", { instanceId: "act1", defId: "classicplus-076-1", params: { damage: 3 }, activations: over.act1 ?? [PING] }),
        unit("p1", { instanceId: "act2", defId: "classic-021", activations: [PING_TWICE, TURTLE] }),
        unit("p1", { instanceId: "u1" }),
        unit("p1", { instanceId: "u2" }),
        null,
      ],
      backrow: [
        faceUpBackrow("p1", { instanceId: "fs1", defId: "classic-020", activations: over.fs1 ?? [USED] }),
        faceUpBackrow("p1", { instanceId: "fs2", defId: "classic-020", activations: [PUNISH] }),
        null,
        null,
        null,
      ],
      graveyard: [card({ instanceId: "gy1", defId: "core-004" }), card({ instanceId: "gy2", defId: "core-008" })],
    }),
    opponent: emptySide("p2", {
      hand: { count: 3 },
      units: [unit("p2", { instanceId: "e1" }), unit("p2", { instanceId: "e2" }), null, null, null],
    }),
  });
}

const at = (instanceId: string): Selection => ({ pick: "instance", instanceId });
const PING_E1: ActionBody = { type: "activate", instanceId: "act1", ability: "ping", targets: [at("e1")] };
const PING_E2: ActionBody = { type: "activate", instanceId: "act1", ability: "ping", targets: [at("e2")] };
const DAMAGE: ActionBody = { type: "activate", instanceId: "fs2", ability: "punish", modes: ["damage"], targets: [at("e1")] };
const DISCARD: ActionBody = { type: "activate", instanceId: "fs2", ability: "punish", modes: ["discard"] };
const DOOM_E1: ActionBody = { type: "activate", instanceId: "fs2", ability: "punish", modes: ["doom"], targets: [at("e1")] };
const TURTLE_U1: ActionBody = { type: "activate", instanceId: "act2", ability: "turtle", tributes: ["u1"], targets: [at("e1")] };
const TURTLE_U2: ActionBody = { type: "activate", instanceId: "act2", ability: "turtle", tributes: ["u2"], targets: [at("e1")] };

const el = (id: string): HTMLElement => screen.getByTestId(id);

function renderGame(legal: readonly ActionBody[], view: PlayerView = activateView()) {
  const onAction = vi.fn();
  const utils = render(
    <CatalogContext.Provider value={lookup}>
      <Game view={view} legal={legal} onAction={onAction} />
    </CatalogContext.Provider>,
  );
  return { ...utils, onAction };
}

function renderActivate(legal: readonly ActionBody[], over: Partial<BoardProps> = {}) {
  const { view = activateView(), ...props } = over;
  const onClick = vi.fn();
  renderBoard(view, { highlight: highlightFor(view, legal, IDLE), onClick, ...props });
  return { onClick };
}

beforeEach(() => {
  __resetSettingsForTests();
});

afterEach(() => {
  cleanup();
  closeInspect();
  document.documentElement.removeAttribute("data-dragging");
  __resetSettingsForTests();
  try {
    window.localStorage.clear();
  } catch {
    // Storage is optional.
  }
});

// The control

describe("R510 the Activate control on the card", () => {
  it("R510 a card listing one ability wears one control: the glyph, its uses left, its words filled in, live and glowing", () => {
    renderActivate([PING_E1, PING_E2]);

    const control = el(testid.activate("act1"));
    expect(control.tagName).toBe("BUTTON");
    expect(control).toHaveAttribute("type", "button");
    expect(control).toHaveAttribute("data-legal", "true");
    expect(control).toHaveAttribute("data-glow", "ready");
    expect(control).not.toHaveAttribute("aria-disabled");
    // B3.4: the label's {damage} is the view's number, never a raw placeholder.
    expect(control.getAttribute("title")).toBe("Activate: Deal 3 damage. (1 use left this turn)");
    expect(control.getAttribute("aria-label")).toBe("Activate Brother Ping: Deal 3 damage. 1 use left this turn.");
    expect(control.getAttribute("title")).not.toMatch(/[{}]/);
    expect(el(testid.activateUses("act1"))).toHaveTextContent("1");
    expect(el(testid.activateUses("act1"))).toHaveAttribute("data-uses", "1");
    // #8998: only a cooling badge draws the hourglass.
    expect(el(testid.activateUses("act1")).querySelector(".icon")).toBeNull();
    expect(el(testid.card("act1")).contains(control)).toBe(true);
  });

  it("R5865208 an Alt-Attack wears the same control, counting 1 the turn its Unit is played, and is named once", () => {
    const label = "Alt-Attack: Stack a Unit under this";
    const wearing = (over: Partial<ActivationView>): HTMLElement => {
      cleanup();
      renderActivate([], { view: activateView({ act1: [{ ability: "stack", label, usesLeft: 1, usable: true, ...over }] }) });
      return el(testid.activate("act1"));
    };
    const played = wearing({ usable: false, reason: "that Unit is summoning sick" });
    expect(el(testid.activateUses("act1"))).toHaveTextContent("1");
    expect(played).toHaveAttribute("data-usable", "false");
    expect(played.getAttribute("title")).toBe(`${label} — That Unit is summoning sick`);
    expect(wearing({ reason: undefined }).getAttribute("title")).not.toContain("Activate");
    expect(wearing({ usesLeft: 0, usable: false }).querySelector(".activate-uses")).toHaveTextContent("0");
  });

  it.each([
    ["zh-CN", "替代攻击：将一个单位堆叠在此牌之下"],
    ["es", "Ataque alternativo: Apila una Unidad debajo de esta carta"],
    ["id", "Serangan Alternatif: Tumpuk satu Unit di bawah kartu ini"],
  ] as const)("R5865208 an Alt-Attack is named once in the reader's language too: %s", async (locale, label) => {
    try {
      await act(async () => {
        await setLocale(locale);
      });
      for (const reason of [undefined, "that unit is summoning sick"]) {
        cleanup();
        const stack = { ability: "stack", label: "Alt-Attack: Stack a Unit under this", usesLeft: 1, usable: reason === undefined };
        renderActivate([], { view: activateView({ act1: [reason === undefined ? stack : { ...stack, reason }] }) });
        const title = el(testid.activate("act1")).getAttribute("title") ?? "";
        expect(title.startsWith(label), title).toBe(true);
      }
    } finally {
      resetLocaleForTests();
    }
  });

  it("R1751000 a card listing several abilities wears one control; ♾️ counts as ∞", () => {
    renderActivate([TURTLE_U1]);

    expect(screen.getByTestId(testid.activate("act2"))).toBeInTheDocument();
    expect(el(testid.activateUses("act2"))).toHaveTextContent("∞");
    expect(el(testid.activateUses("act2"))).toHaveAttribute("data-uses", "unlimited");
    expect(el(testid.activate("act2"))).toHaveAttribute("data-legal", "true");
    expect(usesText(null)).toBe("∞");
  });

  it("R3768000 a control legal does not list is greyed, says the engine's reason, and a press reports it but sends nothing", () => {
    const { onClick } = renderActivate([PING_E1]);

    const spent = el(testid.activate("fs1"));
    expect(spent).toHaveAttribute("data-legal", "false");
    expect(spent).toHaveAttribute("aria-disabled", "true");
    expect(spent).toHaveAttribute("data-usable", "false");
    expect(spent.getAttribute("title")).toContain("That ability has already been used this turn");
    expect(spent.getAttribute("aria-label")).toContain("That ability has already been used this turn.");
    expect(el(testid.activateUses("fs1"))).toHaveTextContent("0");

    fireEvent.click(spent);
    expect(onClick).toHaveBeenCalledWith({ on: "activate", instanceId: "fs1" });
  });

  it("R3768000 a click on a greyed Activate control shows its reason in the board's reason line and sends nothing", () => {
    const { onAction } = renderGame([{ type: "endTurn" }]);
    expect(screen.queryByTestId("attack-reason")).toBeNull();

    fireEvent.click(el(testid.activate("fs1")));
    expect(el("attack-reason")).toHaveTextContent("that ability has already been used this turn");
    expect(el(testid.activate("fs1"))).toHaveAttribute("data-legal", "false");
    expect(onAction).not.toHaveBeenCalled();
  });

  it("R3768000 a greyed Activate control the view gives no reason for says it can't be activated right now", () => {
    const { onAction } = renderGame([{ type: "endTurn" }], activateView({ fs1: [{ ...USED, reason: undefined }] }));

    fireEvent.click(el(testid.activate("fs1")));
    expect(el("attack-reason")).toHaveTextContent("can't be activated right now");
    expect(onAction).not.toHaveBeenCalled();
  });

  it("R3768000 a press on a live Activate control shows no reason and sends nothing yet", () => {
    const { onAction } = renderGame([PING_E1, PING_E2]);

    fireEvent.click(el(testid.activate("act1")));
    expect(screen.queryByTestId("attack-reason")).toBeNull();
    expect(onAction).not.toHaveBeenCalled();
  });

  it("R3768000 while an attack is picked every Activate control is greyed: its press shows a reason and sends no activation", () => {
    const { onAction } = renderGame([{ type: "attack", attackerId: "u1", targetId: "e1" }, { type: "attack", attackerId: "u1", targetId: "e2" }, DISCARD]);

    fireEvent.click(el(testid.card("u1")));
    expect(el(testid.activate("fs2"))).toHaveAttribute("data-legal", "false");
    fireEvent.click(el(testid.activate("fs2")));
    expect(screen.getByTestId("attack-reason")).toBeInTheDocument();
    expect(onAction).not.toHaveBeenCalled();
  });

  it("R510 cards that list no ability wear no control, and a press on a live one reports the activation, not the card", () => {
    const { onClick } = renderActivate([PING_E1, { type: "attack", attackerId: "act1", targetId: "e1" }]);

    expect(within(el(testid.card("u1"))).queryByRole("button", { name: /Activate/ })).toBeNull();
    expect(within(el(testid.card("e1"))).queryByRole("button", { name: /Activate/ })).toBeNull();

    fireEvent.click(el(testid.activate("act1")));
    expect(onClick).toHaveBeenCalledTimes(1);
    expect(onClick).toHaveBeenCalledWith({ on: "activate", instanceId: "act1" });
  });

  it("R510 the keyboard presses it with Enter and Space, and the card under it does not take the key", async () => {
    const user = userEvent.setup();
    const { onClick } = renderActivate([PING_E1, { type: "attack", attackerId: "act1", targetId: "e1" }]);

    el(testid.activate("act1")).focus();
    await user.keyboard("{Enter}");
    await user.keyboard(" ");

    expect(onClick.mock.calls.map((call) => call[0])).toEqual([
      { on: "activate", instanceId: "act1" },
      { on: "activate", instanceId: "act1" },
    ]);
  });

  it("R510 the control flashes while the `activated` row plays on its card, and so does a Heroic Power's button", () => {
    renderActivate([], {
      animating: new Map([
        [testid.card("act1"), "activated"],
        [testid.card("power-1"), "activated"],
      ]),
    });

    expect(el(testid.activate("act1"))).toHaveAttribute("data-flash", "activated");
    expect(el(testid.activate("fs2"))).not.toHaveAttribute("data-flash");
    expect(el(testid.power)).toHaveAttribute("data-flash", "activated");
    expect(el(testid.powerOf("power-2"))).not.toHaveAttribute("data-flash");
  });

  it("R510 an ability's words read the card's declared numbers on the face it has", () => {
    const def = CATALOG["classic-021"];
    const info = { name: "Turtinator", type: "Unit" as const, text: "", tags: [], ...(def === undefined ? {} : { def }) };
    const radiant = card({ defId: "classic-021", radiant: true });
    expect(abilityLabel(info, radiant, "Deal {multiplier}× its Attack.")).toBe("Deal 2× its Attack.");
    expect(abilityLabel(info, { ...radiant, params: { multiplier: 5 } }, "Deal {multiplier}× its Attack.")).toBe("Deal 5× its Attack.");
    expect(abilityLabel(info, radiant, "No numbers.")).toBe("No numbers.");
  });

  it("R510 the Maestro's words read the price and exile count it will use, printed or tuned, on either face", () => {
    const def = CATALOG["meditative-069"];
    const info = { name: "The Maestro", type: "Unit" as const, text: "", tags: [], ...(def === undefined ? {} : { def }) };
    const label = "Spend ({price}) Plague Counters: exile {exiles} from each enemy zone";
    const reads = (price: number, exiles: number): string =>
      `Spend (${String(price)}) Plague Counters: exile ${String(exiles)} from each enemy zone`;
    const base = card({ defId: "meditative-069" });
    const radiant = card({ defId: "meditative-069", radiant: true });
    expect(abilityLabel(info, base, label)).toBe(reads(4, 1));
    expect(abilityLabel(info, radiant, label)).toBe(reads(4, 2));
    expect(abilityLabel(info, { ...base, params: { price: 3, exiles: 2 } }, label)).toBe(reads(3, 2));
    expect(abilityLabel(info, { ...radiant, params: { price: 3, exiles: 3 } }, label)).toBe(reads(3, 3));
  });

  it("R5049000 a fused card's ability reads the numbers of the ingredient that prints it", () => {
    // A fused definition declares no numbers (R77), and the view keeps the first ingredient's per key (R4334000).
    const vanilla = CATALOG["core-008"];
    if (vanilla === undefined) throw new Error("the catalog has no core-008");
    const reads = (label: string, printedOn: ActivationSource, over: Partial<CardView>): string => {
      const ability: ActivationView = { ability: "a", label, usesLeft: 1, usable: true, printedOn };
      const view = baseView({
        you: emptySide("p1", {
          backrow: [faceUpBackrow("p1", { instanceId: "f1", defId: "t-1", activations: [ability], ...over }), null, null, null, null],
        }),
        opponent: emptySide("p2", { hand: { count: 3 } }),
        defs: { "t-1": { ...vanilla, id: "t-1" } },
      });
      renderActivate([], { view });
      const words = el(testid.activate("f1")).getAttribute("title") ?? "";
      expect(el(testid.activate("f1")).getAttribute("aria-label")).not.toMatch(/[{}]/);
      cleanup();
      return words;
    };

    const miner = "Alt-Attack: Add {resources|random Resource|random Resources} to your hand";
    expect(reads(miner, { defId: "vainglorious-172" }, { params: { resources: 3 } })).toContain("Add 3 random Resources to your hand");

    // A Radiant ingredient in a base card reads its Radiant number, whatever an earlier ingredient declared.
    const tornado = "It attacks {attacks|time|times}, at random enemy Units";
    expect(reads(tornado, { defId: "vainglorious-025", radiant: true }, { params: { attacks: 2 } })).toContain("It attacks 3 times,");

    // An untuned key an earlier ingredient also declares: the ingredient's own printed number.
    const aftershock = "Deal {damage} damage to a random enemy";
    expect(reads(aftershock, { defId: "vainglorious-117" }, { params: { damage: 5 } })).toContain("Deal 2 damage");

    // A tuned key: the view's number, whether the tuning set it or stepped it.
    expect(reads(aftershock, { defId: "vainglorious-117" }, { params: { damage: 7 }, tuning: { set: { damage: 7 } } })).toContain(
      "Deal 7 damage",
    );
    expect(reads(miner, { defId: "vainglorious-172" }, { params: { resources: 1 }, tuning: { numbers: { resources: -2 } } })).toContain(
      "Add 1 random Resource to your hand",
    );
  });
});

// Building an activation through the board

describe("#8367 the middle of a card is the card's own click", () => {
  it("#8367 the control stops short of the card's middle, and digits past its edge take no press", () => {
    const sheet = readSheet("src/game/activate.css");
    const rule = (selector: string): string => sheet.split(`\n${selector} {`)[1]?.split("}")[0] ?? "";
    const controls = rule(".board .activate-controls");
    const left = Number(/\n {2}left: (\d+)px;/.exec(controls)?.[1]);
    const short = Number(/max-width: calc\(50% - (\d+)px\);/.exec(controls)?.[1]);
    expect(short, "its right edge, `left` in, is short of the middle").toBeGreaterThan(left);
    expect(rule(".board .activate-uses")).toContain("pointer-events: none;");
  });
});

describe("R3550003 a cooling-down ability shows its turns left", () => {
  it("#6894 uses and cooldown words read in the reader's digits while data stays machine-raw", () => {
    const restore = writeArabicDigits();
    try {
      expect(usesWords(2)).toBe(`${arabicDigits(2)} uses left this turn`);
      expect(usesText(2)).toBe(arabicDigits(2));
      expect(usesText(null)).toBe("∞");
      expect(cooldownWords(3)).toBe(`cooling down: ${arabicDigits(3)} more turns`);
      const cooling: ActivationView = {
        ability: "zap",
        label: "Zap",
        usesLeft: 1,
        usable: false,
        reason: "that ability is cooling down this turn",
        cooldownTurnsLeft: 3,
      };
      renderActivate([], { view: activateView({ fs1: [cooling] }) });
      const control = el(testid.activate("fs1"));
      expect(control).toHaveAttribute("data-cooldown", "3");
      expect(el(testid.activateUses("fs1")).textContent).toBe(arabicDigits(3));
      expect(el(testid.activateUses("fs1")).querySelector(".icon--hourglass")).not.toBeNull();
      expect(control.getAttribute("title")).toContain(`cooling down: ${arabicDigits(3)} more turns`);
      expect(control.getAttribute("aria-label")).toContain(`cooling down: ${arabicDigits(3)} more turns`);
    } finally {
      restore();
    }
  });

  it("#7002 the singular uses and cooldown lines read in the reader's digits, the aria label too", () => {
    const restore = writeArabicDigits();
    try {
      expect(usesWords(1)).toBe(`${arabicDigits(1)} use left this turn`);
      expect(cooldownWords(1)).toBe(`cooling down: ${arabicDigits(1)} more turn`);
      renderActivate([PING_E1, PING_E2]);
      const control = el(testid.activate("act1"));
      expect(control.getAttribute("title")).toBe(`Activate: Deal 3 damage. (${arabicDigits(1)} use left this turn)`);
      expect(control.getAttribute("aria-label")).toBe(`Activate Brother Ping: Deal 3 damage. ${arabicDigits(1)} use left this turn.`);
    } finally {
      restore();
    }
  });

  it("R3550003 a cooling-down ability shows its turns left", () => {
    expect(cooldownWords(1)).toBe("cooling down: 1 more turn");
    expect(cooldownWords(3)).toBe("cooling down: 3 more turns");
    const cooling: ActivationView = {
      ability: "zap",
      label: "Zap",
      usesLeft: 1,
      usable: false,
      reason: "that ability is cooling down this turn",
      cooldownTurnsLeft: 2,
    };
    renderActivate([], { view: activateView({ fs1: [cooling] }) });
    const control = el(testid.activate("fs1"));
    expect(control).toHaveAttribute("data-cooldown", "2");
    expect(el(testid.activateUses("fs1")).textContent).toBe("2");
    expect(el(testid.activateUses("fs1")).querySelector(".icon--hourglass")).not.toBeNull();
    expect(control.getAttribute("title")).toContain("cooling down: 2 more turns");
    expect(control.getAttribute("aria-label")).toContain("cooling down: 2 more turns");
  });
});

describe("R384 an activation is built through the board as a play is", () => {
  it("R384 one listed activation: a press sends exactly that body", () => {
    const { onAction } = renderGame([DISCARD]);

    fireEvent.click(el(testid.activate("fs2")));

    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(DISCARD);
  });

  it("R384 several targets: the press selects the control and lights the targets, and a click on one sends its body", () => {
    const { onAction } = renderGame([PING_E1, PING_E2]);

    fireEvent.click(el(testid.activate("act1")));
    expect(onAction).not.toHaveBeenCalled();
    expect(el(testid.activate("act1"))).toHaveAttribute("data-selected", "true");
    expect(el(testid.card("e2"))).toHaveAttribute("data-glow", "ready");
    expect(el(testid.card("u1"))).not.toHaveAttribute("data-glow");

    fireEvent.click(el(testid.card("e2")));
    expect(onAction).toHaveBeenCalledWith(PING_E2);
  });

  it("R384 modes: the inline mode picker opens, headed by the card in its dialog's name, and the pick sends the listed body", () => {
    const { onAction } = renderGame([DAMAGE, DISCARD]);

    fireEvent.click(el(testid.activate("fs2")));
    const modal = el("prompt-modal");
    // Two options is a Discover pop-up, not the plain mode list.
    expect(modal).toHaveAttribute("data-prompt-kind", "discover");
    expect(modal).toHaveAttribute("data-prompt-source", "play");
    // #2738: a Discover is its cards alone, with no title; the card's name heads the dialog's name.
    expect(modal).toHaveAttribute("data-bare", "true");
    expect(modal.querySelector(".prompt-title")).toBeNull();
    expect(modal.getAttribute("aria-label")).toMatch(/^The Power to Punish: /);

    fireEvent.click(el("prompt-option-discard"));
    expect(onAction).toHaveBeenCalledWith(DISCARD);
  });

  it("Classic #20 the targetless Discard mode is asked before any target, so it stays selectable", () => {
    const { onAction } = renderGame([DAMAGE, DISCARD, DOOM_E1]);

    fireEvent.click(el(testid.activate("fs2")));
    const modal = el("prompt-modal");
    // The modes decide which targets even exist, so they come first; Discard wants no target.
    expect(modal).toHaveAttribute("data-prompt-kind", "discover");
    expect(modal).toHaveTextContent(/discard/i);

    fireEvent.click(el("prompt-option-discard"));
    expect(onAction).toHaveBeenCalledWith(DISCARD);
  });

  it("R384 a Tribute cost: the picker lists the units the sets name, and a click on a unit on the board pays it", () => {
    const { onAction } = renderGame([TURTLE_U1, TURTLE_U2]);

    fireEvent.click(el(testid.activate("act2")));
    // R1751000: Even when only one ability is legal on a multi-ability card, clicking Activate opens the ability modal first.
    expect(el("prompt-modal")).toHaveAttribute("data-prompt-kind", "discover");
    expect(screen.getByTestId("prompt-option-turtle")).toBeInTheDocument();

    fireEvent.click(el("prompt-option-turtle"));
    expect(el("prompt-modal")).toHaveAttribute("data-prompt-kind", "tribute");
    expect(el(testid.card("u2"))).toHaveAttribute("data-glow", "ready");

    fireEvent.click(el(testid.card("u2")));
    expect(onAction).toHaveBeenCalledWith(TURTLE_U2);
  });

  it("R1751000 a card with several abilities wears one Activate button that opens the discover panel to choose an ability", () => {
    const PING_ACT2: ActionBody = { type: "activate", instanceId: "act2", ability: "ping", targets: [at("e1")] };
    const { onAction } = renderGame([PING_ACT2, TURTLE_U1]);

    fireEvent.click(el(testid.activate("act2")));
    const modal = el("prompt-modal");
    expect(modal).toHaveAttribute("data-prompt-kind", "discover");
    expect(modal).toHaveTextContent("Deal {damage} damage.");
    expect(modal).toHaveTextContent(/Tribute a Unit/);

    fireEvent.click(el("prompt-option-ping"));
    expect(onAction).toHaveBeenCalledWith(PING_ACT2);
  });

  it("R1751000 clicking Activate on a card with several abilities opens the discover modal even when only one ability is legal and has no targets", () => {
    const DRAW_ACT2: ActionBody = { type: "activate", instanceId: "act2", ability: "ping" };
    const { onAction } = renderGame([DRAW_ACT2]);

    fireEvent.click(el(testid.activate("act2")));
    expect(onAction).not.toHaveBeenCalled();
    const modal = el("prompt-modal");
    expect(modal).toHaveAttribute("data-prompt-kind", "discover");
    expect(screen.getByTestId("prompt-option-ping")).toBeInTheDocument();

    fireEvent.click(el("prompt-option-ping"));
    expect(onAction).toHaveBeenCalledWith(DRAW_ACT2);
  });

  it("R384 Cancel puts the activation down and sends nothing", () => {
    const { onAction } = renderGame([DAMAGE, DISCARD]);

    fireEvent.click(el(testid.activate("fs2")));
    fireEvent.click(el("prompt-cancel"));

    expect(screen.queryByTestId("prompt-modal")).toBeNull();
    expect(el(testid.activate("fs2"))).not.toHaveAttribute("data-selected");
    expect(onAction).not.toHaveBeenCalled();
  });
});

describe("R384 Heroic Power works through the same build", () => {
  it("R510 `power` sends its listed activatePower, and a further power is its own live control", () => {
    const first: ActionBody = { type: "activatePower", instanceId: "power-1" };
    const second: ActionBody = { type: "activatePower", instanceId: "power-2" };
    const { onAction } = renderGame([first, second]);

    expect(el(testid.power)).toHaveAttribute("data-glow", "ready");
    fireEvent.click(el(testid.power));
    expect(onAction).toHaveBeenLastCalledWith(first);

    fireEvent.click(el(testid.powerOf("power-2")));
    expect(onAction).toHaveBeenLastCalledWith(second);
  });

  it("R384 a power listed with targets waits for its target on the board", () => {
    const legal: ActionBody[] = [
      { type: "activatePower", instanceId: "power-1", targets: [at("e1")] },
      { type: "activatePower", instanceId: "power-1", targets: [{ pick: "hero", player: "p2" }] },
    ];
    const { onAction } = renderGame(legal);

    fireEvent.click(el(testid.power));
    expect(onAction).not.toHaveBeenCalled();
    expect(el(testid.power)).toHaveAttribute("data-selected", "true");

    fireEvent.click(el(testid.hero("opponent")));
    expect(onAction).toHaveBeenCalledWith(legal[1]);
  });

  it("R384 a power legal does not list is disabled and sends nothing", () => {
    const { onAction } = renderGame([{ type: "endTurn" }]);
    expect(el(testid.power)).toBeDisabled();
    expect(el(testid.powerOf("power-2"))).toHaveAttribute("data-legal", "false");
    fireEvent.click(el(testid.powerOf("power-2")));
    expect(onAction).not.toHaveBeenCalled();
  });
});

// Drag to target

describe("R510 an activation is dragged from its control onto its target", () => {
  let under: Element[] = [];
  const START = { x: 200, y: 400 };

  beforeEach(() => {
    under = [];
    document.elementsFromPoint = (() => under) as Document["elementsFromPoint"];
  });

  afterEach(() => {
    delete (document as Partial<Document>).elementsFromPoint;
  });

  function drag(source: Element, onto: Element): void {
    under = [source];
    fireEvent.pointerDown(source, { pointerId: 1, button: 0, clientX: START.x, clientY: START.y });
    fireEvent.pointerMove(window, { pointerId: 1, clientX: START.x, clientY: START.y - DRAG_THRESHOLD_PX - 4 });
    under = [onto];
    fireEvent.pointerMove(window, { pointerId: 1, clientX: 420, clientY: 180 });
  }

  it("R510 the arrow runs from the control, the reticle frames the target, and the release sends its body", () => {
    const { onAction } = renderGame([PING_E1, PING_E2]);

    drag(el(testid.activate("act1")), el(testid.card("e2")));
    expect(el("drag-layer")).toHaveAttribute("data-kind", "activate");
    expect(el("drag-arrow")).toHaveAttribute("data-from", testid.activate("act1"));
    expect(el("drag-reticle")).toHaveAttribute("data-target", testid.card("e2"));
    expect(document.documentElement).toHaveAttribute("data-dragging", "activate");
    expect(onAction).not.toHaveBeenCalled();

    act(() => {
      fireEvent.pointerUp(window, { pointerId: 1, button: 0, clientX: 420, clientY: 180 });
    });
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(PING_E2);
    expect(screen.queryByTestId("drag-layer")).toBeNull();
  });

  it("R510 Healing Flask's control dragged onto a friendly unit sends its pour with that target", () => {
    const pour: ActivationView = { ability: "pour", label: "Cast Book of Heal", usesLeft: 1, usable: true };
    const view = baseView({
      you: emptySide("p1", {
        units: [unit("p1", { instanceId: "u1" }), unit("p1", { instanceId: "u2" }), null, null, null],
        backrow: [faceUpBackrow("p1", { instanceId: "flask", defId: "vainglorious-056", activations: [pour] }), null, null, null, null],
      }),
      opponent: emptySide("p2", { units: [unit("p2", { instanceId: "e1" }), null, null, null, null] }),
    });
    const targets: Selection[] = [at("u1"), at("u2"), { pick: "hero", player: "p1" }, at("e1"), { pick: "hero", player: "p2" }];
    const legal = targets.map((target): ActionBody => ({ type: "activate", instanceId: "flask", ability: "pour", targets: [target] }));
    const { onAction } = renderGame(legal, view);

    drag(el(testid.activate("flask")), el(testid.card("u2")));
    expect(el("drag-arrow")).toHaveAttribute("data-from", testid.activate("flask"));
    expect(el("drag-reticle")).toHaveAttribute("data-target", testid.card("u2"));
    expect(onAction).not.toHaveBeenCalled();
    fireEvent.pointerUp(window, { pointerId: 1, button: 0, clientX: 420, clientY: 180 });

    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith({ type: "activate", instanceId: "flask", ability: "pour", targets: [at("u2")] });
  });

  it("R510 a Heroic Power is dragged from its button to its target", () => {
    const legal: ActionBody[] = [
      { type: "activatePower", instanceId: "power-1", targets: [at("e1")] },
      { type: "activatePower", instanceId: "power-1", targets: [at("e2")] },
    ];
    const { onAction } = renderGame(legal);

    drag(el(testid.power), el(testid.card("e1")));
    expect(el("drag-arrow")).toHaveAttribute("data-from", testid.power);
    fireEvent.pointerUp(window, { pointerId: 1, button: 0, clientX: 420, clientY: 180 });

    expect(onAction).toHaveBeenCalledWith(legal[0]);
  });

  it("R510 a release on something that is not a target sends nothing and puts the activation down", () => {
    const { onAction } = renderGame([PING_E1, PING_E2]);

    drag(el(testid.activate("act1")), el(testid.card("u1")));
    fireEvent.pointerUp(window, { pointerId: 1, button: 0, clientX: 420, clientY: 180 });

    expect(onAction).not.toHaveBeenCalled();
    expect(el(testid.activate("act1"))).not.toHaveAttribute("data-selected");
  });
});

// The play's payments in the pickers

describe("B5 E5 R682 a target that costs discards (Classic #89): no picker — the cost is random at pay time", () => {
  const legal: ActionBody[] = [
    { type: "play", instanceId: "h1", targets: [at("e1")] },
    { type: "play", instanceId: "h1", targets: [at("e2")] },
  ];

  it("after the target, the listed body sends at once with no discards carried", () => {
    const { onAction } = renderGame(legal);

    fireEvent.click(el(testid.handCard("h1")));
    fireEvent.click(el(testid.card("e2")));

    expect(screen.queryByTestId("prompt-modal")).toBeNull();
    expect(onAction).toHaveBeenCalledWith(legal[1]);
  });
});

describe("B5 E11 a card in your graveyard that legal lists is played from the pile", () => {
  const mana: ActionBody = { type: "play", instanceId: "gy1", zone: { row: "units", lane: 5 } };
  const tokens: ActionBody = { type: "play", instanceId: "gy1", zone: { row: "units", lane: 5 }, plague: { from: "fs2", tokens: 2 } };

  it("the pile glows, and its sheet offers Play on the listed card only", () => {
    renderGame([mana]);

    const pile = el(testid.graveyard("you"));
    expect(pile).toHaveAttribute("data-glow", "ready");
    fireEvent.click(pile);

    const sheet = el("inspect-list-sheet");
    expect(within(sheet).getByTestId(testid.pilePlay("gy1"))).toHaveTextContent("Play");
    expect(within(sheet).queryByTestId(testid.pilePlay("gy2"))).toBeNull();
    // The opponent's graveyard never offers it.
    expect(el(testid.graveyard("opponent"))).not.toHaveAttribute("data-glow");
  });

  it("Play sends a one-candidate play at once and closes the sheet", () => {
    const { onAction } = renderGame([mana]);

    fireEvent.click(el(testid.graveyard("you")));
    fireEvent.click(el(testid.pilePlay("gy1")));

    expect(onAction).toHaveBeenCalledWith(mana);
    expect(screen.queryByTestId("inspect-list-sheet")).toBeNull();
  });

  it("Play offers the face opened large too", () => {
    const { onAction } = renderGame([mana]);

    fireEvent.click(el(testid.graveyard("you")));
    const sheet = el("inspect-list-sheet");
    const gy1 = within(sheet)
      .getAllByTestId("inspect-list-card")
      .find((element) => element.getAttribute("data-entry-key") === "gy1");
    if (gy1 === undefined) throw new Error("gy1 is not in the sheet");
    fireEvent.click(gy1);
    expect(el("inspect-list-detail")).toBeInTheDocument();

    fireEvent.click(el(testid.pilePlay("gy1")));
    expect(onAction).toHaveBeenCalledWith(mana);
  });

  it("B5 E19 a play that Plague Counters may pay asks how many in a number picker, and sends the listed body", () => {
    const { onAction } = renderGame([mana, tokens]);

    fireEvent.click(el(testid.graveyard("you")));
    fireEvent.click(el(testid.pilePlay("gy1")));
    expect(onAction).not.toHaveBeenCalled();

    const modal = el("prompt-modal");
    expect(modal).toHaveAttribute("data-prompt-kind", "number");
    // #2646: each way to pay is a choice card, named by its label.
    const options = within(modal)
      .getAllByRole("button", { pressed: false })
      .map((button) => button.querySelector(".choice-card-name")?.textContent ?? button.textContent);
    expect(options).toContain("Pay in mana only");
    expect(options).toContain("Spend 2 Plague Counters");

    fireEvent.click(within(modal).getByText("Spend 2 Plague Counters"));
    expect(onAction).toHaveBeenCalledWith(tokens);
  });
});
