import BattlegroundsScreen from "../../../apps/web/src/battlegrounds/BattlegroundsScreen.tsx";
import { BattlegroundsContext } from "../../../apps/web/src/battlegrounds/store.ts";
import { card, shopView, testStore } from "../../../apps/web/src/battlegrounds/test/fixtures.ts";
import { bgContent } from "../../../apps/web/src/battlegrounds/content.ts";
import { bgFace } from "../../../apps/web/src/battlegrounds/face.ts";
import { keywordChips } from "../../../apps/web/src/cards/MinionFace.tsx";
import { PHONE_PORTRAIT_QUERY } from "../../../apps/web/src/game/config.ts";
import { loadCardTables } from "../../../apps/web/src/cards/chinese.ts";
import { __resetSettingsForTests, writeSettings } from "../../../apps/web/src/settings/index.ts";
import { loadWasm } from "../../../apps/web/src/wasm/index.ts";
const U = "bg-personal-trainer";
describe("rv", () => {
  before(() => { cy.wrap(Promise.all([loadWasm(), loadCardTables()]), { log: false, timeout: 60000 }); });
  beforeEach(() => { __resetSettingsForTests(); writeSettings({ reduceMotion: true }); });
  it("chips on non units", () => {
    const c = bgContent() as any; const out: string[] = [];
    for (const [g, m] of Object.entries(c)) if (m && typeof m === "object") for (const id of Object.keys(m as object)) {
      try { for (const radiant of [false, true]) { const f = bgFace({ ...card(id), radiant } as any); if (f && f.type !== "Unit") { const k = keywordChips(f.keywords, 0); if (k.shown.length || f.keywords.some((x: any) => x.kind === "Durability")) out.push(`${g} ${id} ${radiant} ${f.keywords.map((x) => x.kind)}`); } } } catch { /* */ }
    }
    cy.task("log", "NONUNIT " + Object.keys(c) + "\n" + out.join("\n"));
  });
  for (const [w, h] of [[320, 568], [390, 844], [430, 932]]) for (const old of [false, true]) it(`kept ${w} ${old}`, () => {
    cy.viewport(w, h);
    cy.window().then((win) => { const w0 = win as any; w0.__mm ??= win.matchMedia.bind(win); const mm = w0.__mm; if (!old) { w0.matchMedia = mm; return; } (win as any).matchMedia = (q: string) => (q === PHONE_PORTRAIT_QUERY ? mm("(max-width: 1px)") : mm(q)); });
    const v = shopView();
    const mk = (k: any[], x = {}) => ({ ...card(U, { attack: 12, health: 12, keywords: k }), kept: true, ...x });
    const own = { ...v.own, shop: { ...v.own.shop, units: [mk([{ kind: "Rush" }]), mk([{ kind: "Rush" }, { kind: "Windfury" }]), mk([{ kind: "Rush" }, { kind: "Windfury" }, { kind: "Frenzy" }]), mk([])] } } as any;
    cy.mount(<BattlegroundsContext.Provider value={testStore({ ...v, own })}><BattlegroundsScreen /></BattlegroundsContext.Provider>);
    cy.get(".bg-kept").should("have.length", 4); cy.get(".table-badges").should(old ? "not.exist" : "exist");
    cy.document().then((d) => {
      const r = [...d.querySelectorAll(".bg-tavern .bg-card")].map((c) => { const f = (e: Element | null) => { if (!e) return "-"; const b = e.getBoundingClientRect(); return [b.left, b.top, b.right, b.bottom].map((n) => n.toFixed(0)).join(","); };
        return `card ${f(c)} kept ${f(c.querySelector(".bg-kept"))} chips ${[...c.querySelectorAll(".keyword:not([data-chip=hidden]), .cf-kw-more")].map((e) => e.textContent + ":" + f(e)).join(" ")}`; });
      cy.task("log", `KEPT ${w} old=${old}\n` + r.join("\n"));
    });
    cy.get(".bg-tavern").screenshot(`rv-${w}-${old}`, { overwrite: true });
  });
});
