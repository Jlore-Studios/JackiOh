// 45 — the economy loop: a new account starts, earns, spends and collects (#1310; SPEC §14, §14.12; R1310000, R1310003,
// R1310004). Every other spec may use every card and cosmetic whatever the ledger holds (§14.12); this one walks the
// fixture account `e2e-econ` through the loop (R1310004), each step asserted on what the server answers and what the
// page shows. A ladder win (R1302001) pays at least its constants, since a level the XP reaches may pay more.
// One test, after a reseed (R144) in `beforeEach`: each step spends what the one before it earned, so a retry walks the
// loop again from the start. The reseed also puts back `e2e-p1`, `e2e-p2`, `e2e-pending` and the good code; spec 10 and
// spec 44, which read them, reseed first too.
// Networked: it needs `E2E=1 cargo run --release -p jackioh-server` beside a development-mode client (`vite dev` or
// `build:e2e`, the only builds that read `FULL_ART_GATED_KEY`). Daily only, as every spec outside
// scripts/shard-specs.mjs's SMOKE.

import { newestShippedSet } from "../../../apps/web/src/wire/catalog.ts";
import { VERSION_FULL_ART_ID } from "../../../apps/web/src/cards/versions.ts";
import { COSMETIC_OFFERS } from "../../../apps/web/src/wire/generated/cosmeticOffers.ts";
import { COSMETICS } from "../../../apps/web/src/wire/generated/cosmetics.ts";
import {
  COSMETIC_TOKEN_CYCLE,
  GLOBAL_PACK_NAME,
  JLORE_LADDER_WIN,
  MATCHMAKER_SWEEP_INTERVAL_SECONDS,
  PACK_PRICE_JLORE,
  PACK_SLOTS,
  RATING_WINDOW_FULL_AFTER_SECONDS,
  SERIES_POLL_SECONDS,
  STARTER_CARDS,
  XP_WIN_BONUS,
} from "../../../apps/web/src/wire/serverConfig.ts";
import { landedOn, openQueuePanel } from "../../support/play.ts";
import { revealPoolCard } from "../../support/pool.ts";
import {
  E2E_RESEED_PATH,
  FULL_ART_GATED_KEY,
  accounts,
  apiUrl,
  bearerHeaders,
  constants,
  inviteCodes,
  routes,
  seedFor,
  server,
  timeouts,
  type E2EAccount,
} from "../../support/config.ts";
import {
  CARD_FACE,
  COLLECTION_JLORE,
  COLLECTION_LOCKED_CARDS,
  COLLECTION_PREVIEW,
  COLLECTION_SCREEN,
  DEV_PANEL,
  DEV_TOOLS,
  DEV_TOOLS_FILL_CARD_BAR,
  DEV_TOOLS_FILL_COSMETIC_BAR,
  DEV_TOOLS_GIVE_QUEST,
  DEV_TOOLS_STATUS_BARS,
  DEV_TOOLS_STATUS_QUESTS,
  LANDING_DEV,
  PACK_CLOSE,
  PACK_SCENE,
  PACK_SKIP_ALL,
  PACK_SLOTS as PACK_SLOTS_ID,
  PACKS_TRAY_ENTRY,
  PLAY_DECK_SELECT,
  PLAY_QUEUE,
  PLAY_STATUS,
  QUESTS_QUEST,
  SHOP_BOUGHT,
  SHOP_CONFIRM,
  SHOP_DETAIL,
  SHOP_KEEP_SHOPPING,
  SHOP_WALLET,
  TOKEN_HELD_CARD,
  collectionCardId,
  collectionTokenOfferConfirmId,
  collectionTokenOfferId,
  collectionTrackId,
  collectionTrackLevelId,
  collectionTrackXpId,
  deckRowId,
  filterOwnershipId,
  heroId,
  packSlotId,
  packSlotStampId,
  packsOpenId,
  packsStackId,
  shopBuyId,
  shopTileId,
  ts,
} from "../../support/testids.ts";

const MS_PER_SECOND = 1000;

/** Pairing waits out the rating window's widening to MAX_FAIR_GAP (R640001), a sweep, a poll and a render, as in spec 37. */
const PAIRING_TIMEOUT_MS =
  (RATING_WINDOW_FULL_AFTER_SECONDS + MATCHMAKER_SWEEP_INTERVAL_SECONDS + SERIES_POLL_SECONDS) *
    MS_PER_SECOND +
  timeouts.view;

/** The Node second-player client, as in specs 06 and 37. */
const SEAT_TWO = "seat-two";

const MATCH_PATH = /^\/match\/([^/]+)$/;

/** installLoadout's default deck index, the deck seat two queues. */
const FIXTURE_DECK = 0;

/** What the Dev tools' status line says once the server has answered a tool with 200 (DevTools.tsx). */
const DEV_TOOL_DONE = "Done.";

/** A slot's outcome for a new card (packs.ts `slotOutcome`). */
const NEW_CARD_WORDS = "New card";

/** R1310003, R2728000: what three cosmetic bar fills from the cycle's start pay, in order. */
const THREE_FILLS_PAY = ["rare", "epic", "legendary"] as const;

/** The cosmetic token tier a cosmetic token redemption names (`POST /api/tokens/redeem-cosmetic`'s `token`). */
const EPIC_TOKEN = "Epic";

/** R2728000: the token tier that reaches a Legendary chase, the Full art version among them (R2725000). */
const LEGENDARY_TOKEN = "Legendary";

const SEED = seedFor("45-economy-loop");

// HTTP contract, as far as this spec reads it

type MeBody = { profile: { id: string; status: string }; needsInviteCode: boolean; isDev?: boolean };

type RedeemBody = { status?: string; needsInviteCode?: boolean };

type CollectionBody = { catalogVersion: string; entries: { cardId: string; quantity: number }[] };

type WalletBody = { jlore: number };

type TrackBody = {
  setId: string;
  level: number;
  xp: number;
  levelXp: number | null;
  xpToNext: number | null;
  rewardsClaimed: number;
  unlocked: boolean;
};

type TracksBody = { tracks: TrackBody[] };

type CosmeticStep = "rare" | "epic" | "legendary" | "cosmeticPack";

type TokensBody = {
  nextStep: CosmeticStep;
  tokens: { card: number; cosmeticRare: number; cosmeticEpic: number; cosmeticLegendary: number; cosmeticPack: number };
};

type OwnedCosmeticsBody = { cards: { cardId: string; cosmeticId: string }[]; account: string[] };

type QuestsBody = { quests: { questId: string }[]; nextDueAt: number | null };

type BoughtBody = { pack: string; jlore: number; unopened: number };

type OpenedBody = {
  pack: string;
  slots: { rarity: string; cardId: string; grant: { kind: "card" | "cosmetic" | "bars" } }[];
  unopened: number;
};

type FullArt = Extract<(typeof COSMETICS)[number], { kind: "fullArt" }>;

/** What the loop carries from one step to the next. */
type Loop = {
  deckId: string;
  jlore: number;
  owned: Set<string>;
  opened: OpenedBody | null;
};

function econ(): E2EAccount {
  return accounts.econ();
}

function read<T extends object>(account: E2EAccount, path: string): Cypress.Chainable<T> {
  return cy
    .request<T>({ method: "GET", url: apiUrl(path), headers: bearerHeaders(account.token) })
    .then((response) => {
      expect(response.status, `GET ${path}`).to.eq(200);
    })
    .its("body");
}

function ownedIds(collection: CollectionBody): Set<string> {
  return new Set(collection.entries.filter((entry) => entry.quantity > 0).map((entry) => entry.cardId));
}

/** The newest shipped set's track, the one active from the start (§14.7). */
function newestTrack(body: TracksBody): TrackBody {
  const track = body.tracks.find((entry) => entry.setId === newestShippedSet());
  expect(track, `GET /api/tracks lists the newest set's (${newestShippedSet()}) track`).to.not.eq(undefined);
  return track as TrackBody;
}

/** A number as the page formats it (i18n.ts `formatNumber`, the browser's own locale in English). */
function shown(value: number): string {
  return new Intl.NumberFormat().format(value);
}

function heldOf(tokens: TokensBody, step: CosmeticStep): number {
  switch (step) {
    case "rare":
      return tokens.tokens.cosmeticRare;
    case "epic":
      return tokens.tokens.cosmeticEpic;
    case "legendary":
      return tokens.tokens.cosmeticLegendary;
    case "cosmeticPack":
      return tokens.tokens.cosmeticPack;
  }
}

/** Seat two concedes over its own socket (§2.5 stamps the socket's seat; `playerId` is only action-shape data). */
function seatTwoConcedes(): void {
  cy.wsPlayer({ action: "send", name: SEAT_TWO, body: { type: "concede", playerId: "p2" } });
}

/** R1310004: the full-art gate, asked for before the page's scripts run (fullArt.ts reads it at load). */
function gateFullArt(win: Cypress.AUTWindow): void {
  win.localStorage.setItem(FULL_ART_GATED_KEY, "1");
}

/**
 * R3156000: the front screen's Dev button opens the Dev tools in a dialog, shown because
 * `/api/auth/me` says `isDev` (R1300000) and the spec's window is a computer's.
 */
function openDevTools(): void {
  cy.visitAs(econ(), routes.landing());
  cy.get(ts(LANDING_DEV), { timeout: timeouts.view }).click();
  cy.get(ts(DEV_PANEL), { timeout: timeouts.view }).should("be.visible");
  cy.get(ts(DEV_TOOLS), { timeout: timeouts.view }).should("be.visible");
}

/** Presses a Dev tool and reads its section's answer line, `status` (R7327000). */
function pressDevTool(testid: string, alias: string, status: string): Cypress.Chainable<unknown> {
  cy.get(ts(testid)).should("not.be.disabled").click();
  return cy.wait(`@${alias}`).then((interception) => {
    expect(interception.response?.statusCode, `${testid}: the server's answer`).to.eq(200);
    cy.get(ts(status), { timeout: timeouts.view }).should("have.text", DEV_TOOL_DONE);
    // A callback that ran a command yields through a chain, never a bare value (Cypress refuses the mix).
    return cy.wrap(interception.response?.body as unknown, { log: false });
  });
}

/** The deck builder with the loop's deck open, its full-art ownership read (R1313000). */
function openDeckGated(deckId: string): void {
  cy.intercept("GET", "**/api/cosmetics").as("ownedCosmetics");
  cy.visitAs(econ(), routes.deckbuilder(), { onBeforeLoad: gateFullArt });
  // The read happens only while ownership decides (ownedFullArt.ts), so its answer is the gate at work.
  cy.wait("@ownedCosmetics").its("response.statusCode").should("eq", 200);
  cy.get(ts(deckRowId(deckId)), { timeout: timeouts.view }).click();
}

// The steps

/** 1. R1310000: a new account's start. */
function redeemTheGoodCode(loop: Loop): void {
  read<MeBody>(econ(), "/api/auth/me").then((me) => {
    expect(me.profile.status, "R144: the reseed leaves e2e-econ waiting at the invite gate").to.eq("pending");
    expect(me.needsInviteCode).to.eq(true);
    expect(me.isDev, "R1310004: the E2E server counts e2e-econ as a dev account").to.eq(true);
  });
  cy.request<RedeemBody>({
    method: "POST",
    url: apiUrl("/api/codes/redeem"),
    headers: bearerHeaders(econ().token),
    body: { code: inviteCodes.good() },
  }).then((response) => {
    expect(response.status, "§9.4: the good code activates the account").to.eq(200);
    expect(response.body.status).to.eq("active");
  });
  read<CollectionBody>(econ(), "/api/collection").then((collection) => {
    expect(
      collection.entries.map((entry) => entry.cardId).sort(),
      `R1310000: a new account owns the ${String(STARTER_CARDS.length)} starter cards and nothing else`,
    ).to.deep.eq([...STARTER_CARDS].sort());
    for (const entry of collection.entries) {
      expect(entry.quantity, `R1310000: one copy of ${entry.cardId}`).to.eq(constants.MAX_COPIES);
    }
    loop.owned = ownedIds(collection);
  });
  read<TracksBody>(econ(), "/api/tracks").then((body) => {
    const track = newestTrack(body);
    expect(track.unlocked, "§14.7: the newest set's track is active from the start").to.eq(true);
    expect(
      track.rewardsClaimed,
      "R1310000: the redemption paid the newest track through the level it starts at",
    ).to.eq(track.level);
  });
}

/** 2. §14.8: a ladder game won pays Jlore and XP, and `/collection` shows the track. */
function winALadderGame(loop: Loop): void {
  let jloreBefore = 0;
  let xpBefore = 0;
  let theirDeck = "";
  read<WalletBody>(econ(), "/api/wallet").then((wallet) => {
    jloreBefore = wallet.jlore;
  });
  read<TracksBody>(econ(), "/api/tracks").then((body) => {
    xpBefore = newestTrack(body).xp;
  });
  cy.saveDeck(econ(), { name: "Starter deck", cards: STARTER_CARDS.slice(0, constants.DECK_SIZE) }).then((id) => {
    loop.deckId = id;
  });
  cy.installLoadout(accounts.p2(), "19-modes-b").then((installed) => {
    theirDeck = installed.deckIds[FIXTURE_DECK];
  });

  cy.visitAs(econ(), routes.play());
  openQueuePanel("bo1");
  cy.then(() => {
    cy.get(ts(PLAY_DECK_SELECT), { timeout: timeouts.view }).select(loop.deckId);
    cy.get(ts(PLAY_DECK_SELECT)).should("have.value", loop.deckId);
  });
  // R253: the queue checks L5, so this is the starter cards being enough to play the ladder.
  cy.get(ts(PLAY_QUEUE), { timeout: timeouts.view }).should("not.be.disabled").click();
  cy.get(ts(PLAY_STATUS), { timeout: timeouts.view }).should("be.visible");
  cy.then(() => {
    cy.request({
      method: "POST",
      url: apiUrl("/api/queue"),
      headers: bearerHeaders(accounts.p2().token),
      body: { mode: "bo1", deckId: theirDeck, seed: SEED },
    }).should((response) => {
      expect(response.status, "R143: the queue takes an end-to-end seed").to.eq(200);
    });
    // R897000: seat two is a queued client, so it polls like one while the rating window widens.
    cy.stayQueued(accounts.p2(), SERIES_POLL_SECONDS * MS_PER_SECOND);
  });
  let matchId = "";
  landedOn(MATCH_PATH, PAIRING_TIMEOUT_MS).then((id) => {
    matchId = id;
  });
  cy.then(() => {
    cy.wsPlayer({ action: "connect", name: SEAT_TWO, url: server.ws(), token: accounts.p2().token, matchId });
  });
  cy.get(ts(heroId("you")), { timeout: timeouts.view }).should("be.visible");
  cy.then(() => {
    seatTwoConcedes();
  });
  cy.expectResult("Win");

  // The result's transaction pays (api/results.rs), so the next screen reads what it paid: the wallet and the tracks are
  // the Collection's Progress tab (R3734000).
  cy.visitAs(econ(), routes.collectionProgress());
  cy.get(ts(COLLECTION_SCREEN), { timeout: timeouts.view }).should("be.visible");
  cy.then(() => {
    read<WalletBody>(econ(), "/api/wallet").then((wallet) => {
      expect(
        wallet.jlore - jloreBefore,
        `§14.8, R1302001: a ladder win pays at least JLORE_LADDER_WIN (${String(JLORE_LADDER_WIN)})`,
      ).to.be.at.least(JLORE_LADDER_WIN);
      loop.jlore = wallet.jlore;
      cy.get(ts(COLLECTION_JLORE), { timeout: timeouts.view }).should("have.text", `${shown(wallet.jlore)} Jlore`);
    });
    read<TracksBody>(econ(), "/api/tracks").then((body) => {
      const track = newestTrack(body);
      expect(
        track.xp - xpBefore,
        `§14.8, R1302001: a ladder win gives at least XP_WIN_BONUS (${String(XP_WIN_BONUS)}) to the newest track`,
      ).to.be.at.least(XP_WIN_BONUS);
      expect(track.levelXp, "the track is short of its last level").to.not.eq(null);
      const span = track.levelXp ?? 0;
      const left = track.xpToNext ?? 0;
      cy.get(ts(collectionTrackLevelId(track.setId)), { timeout: timeouts.view }).should("contain.text", shown(track.level));
      cy.get(ts(collectionTrackId(track.setId))).find("progress").should("have.attr", "max", String(span)).and("have.attr", "value", String(span - left));
      cy.get(ts(collectionTrackXpId(track.setId))).should("contain.text", shown(left));
    });
  });
}

/** 3. §14.1, §14.3: the shop sells a global pack, and it opens. */
function buyAndOpenAGlobalPack(loop: Loop): void {
  cy.then(() => {
    expect(loop.jlore, `§14.3: what the account earned covers a pack (PACK_PRICE_JLORE ${String(PACK_PRICE_JLORE)})`).to.be.at.least(
      PACK_PRICE_JLORE,
    );
  });
  read<CollectionBody>(econ(), "/api/collection").then((collection) => {
    loop.owned = ownedIds(collection);
  });
  cy.intercept("POST", "**/api/packs/buy").as("buy");
  cy.intercept("POST", "**/api/packs/open").as("open");
  // #5818: the wallet line and the pack tiles are the Card Packs category's.
  cy.visitAs(econ(), routes.shopCategory("packs"));
  cy.then(() => {
    cy.get(ts(SHOP_WALLET), { timeout: timeouts.view }).should("have.text", `${String(loop.jlore)} Jlore`);
  });
  // #5819: the tile opens the pack's product detail, whose Buy asks first and whose Confirm
  // sends the one buy; the loop buys one pack, so the question names a count of one.
  cy.get(ts(shopTileId(GLOBAL_PACK_NAME))).should("be.visible").click();
  cy.get(ts(SHOP_DETAIL), { timeout: timeouts.view }).should("be.visible");
  cy.get(ts(shopBuyId(GLOBAL_PACK_NAME))).should("not.be.disabled").click();
  cy.get(ts(SHOP_CONFIRM), { timeout: timeouts.view }).should("be.visible").click();
  cy.get(ts(SHOP_BOUGHT), { timeout: timeouts.view }).should("be.visible");
  cy.wait("@buy").then((interception) => {
    expect(interception.request.body, "one buy of one pack").to.deep.eq({ pack: GLOBAL_PACK_NAME, count: 1 });
    expect(interception.response?.statusCode, "POST /api/packs/buy").to.eq(200);
    const bought = interception.response?.body as BoughtBody;
    expect(bought.pack).to.eq(GLOBAL_PACK_NAME);
    expect(bought.jlore, "§14.3: the pack costs PACK_PRICE_JLORE").to.eq(loop.jlore - PACK_PRICE_JLORE);
    loop.jlore = bought.jlore;
  });
  // The bought state overlays the screen: keep shopping to reach the opening.
  cy.get(ts(SHOP_KEEP_SHOPPING)).click();
  cy.get(ts(SHOP_DETAIL)).should("not.exist");
  cy.then(() => {
    read<WalletBody>(econ(), "/api/wallet").its("jlore").should("eq", loop.jlore);
  });

  cy.get(ts(PACKS_TRAY_ENTRY), { timeout: timeouts.view }).click();
  cy.get(ts(packsStackId(GLOBAL_PACK_NAME)), { timeout: timeouts.view }).click();
  cy.get(ts(packsOpenId(GLOBAL_PACK_NAME)), { timeout: timeouts.view }).click();
  cy.get(ts(PACK_SCENE), { timeout: timeouts.view }).should("be.visible");
  // Reveal all tears the sealed pack too: the one request is the opening.
  cy.get(ts(PACK_SKIP_ALL)).should("not.be.disabled").click();
  cy.wait("@open").then((interception) => {
    expect(interception.response?.statusCode, "POST /api/packs/open").to.eq(200);
    const opened = interception.response?.body as OpenedBody;
    expect(opened.pack).to.eq(GLOBAL_PACK_NAME);
    expect(opened.slots, "§14.3: a card pack holds PACK_SLOTS slots").to.have.length(PACK_SLOTS);
    loop.opened = opened;
  });
  cy.get(ts(PACK_SLOTS_ID), { timeout: timeouts.view }).should("be.visible");
}

/** 4. §14.3, R5571000: a new card's slot is stamped NEW, and the collection holds it. */
function collectTheNewCards(loop: Loop): void {
  cy.then(() => {
    const slots = loop.opened?.slots ?? [];
    const fresh = slots.flatMap((slot, index) => (slot.grant.kind === "card" ? [{ index, cardId: slot.cardId }] : []));
    expect(
      fresh.length,
      "§14.3, PACK_UNOWNED_WEIGHTS: a pack opened on the starter cards unlocks a new card",
    ).to.be.greaterThan(0);
    for (const { index, cardId } of fresh) {
      expect(loop.owned.has(cardId), `${cardId} was not owned before the pack`).to.eq(false);
      cy.get(ts(packSlotId(index))).should("have.attr", "data-grant", "card").and("have.attr", "data-revealed", "true");
      cy.get(ts(packSlotStampId(index))).should("have.attr", "aria-label", NEW_CARD_WORDS);
    }
    const expected = new Set([...loop.owned, ...fresh.map((slot) => slot.cardId)]);
    read<CollectionBody>(econ(), "/api/collection").then((collection) => {
      const owned = ownedIds(collection);
      expect([...owned].sort(), "§14.3: the collection grew by exactly the pack's new cards").to.deep.eq([...expected].sort());
      loop.owned = owned;
    });
  });
  cy.get(ts(PACK_CLOSE)).click();
  cy.get(ts(PACK_SCENE)).should("not.exist");
}

/** 5. R1310003, §14.5: a full card token bar pays a token, which unlocks the card picked. */
function redeemACardToken(loop: Loop): void {
  let held = 0;
  read<TokensBody>(econ(), "/api/tokens").then((tokens) => {
    held = tokens.tokens.card;
  });
  cy.intercept("POST", "**/api/dev/bar/card").as("fillCardBar");
  openDevTools();
  pressDevTool(DEV_TOOLS_FILL_CARD_BAR, "fillCardBar", DEV_TOOLS_STATUS_BARS);
  cy.then(() => {
    read<TokensBody>(econ(), "/api/tokens").then((tokens) => {
      expect(tokens.tokens.card, "R1310003: the full card token bar paid one card token").to.eq(held + 1);
      held = tokens.tokens.card;
    });
  });

  // The token panel is the Shop's Tokens category (R1580000, #5821) and reads its tokens when it mounts.
  cy.visitAs(econ(), routes.shopCategory("tokens"));
  cy.then(() => {
    cy.get(ts(TOKEN_HELD_CARD), { timeout: timeouts.view }).should("have.text", `Card tokens held: ${String(held)}`);
  });
  cy.intercept("POST", "**/api/tokens/redeem-card").as("redeemCard");
  let picked = "";
  // The Collection's grid holds the locked cards: its Missing view shows only them (R3734000).
  cy.visitAs(econ(), routes.collectionCards());
  cy.get(ts(filterOwnershipId("missing")), { timeout: timeouts.view }).click();
  cy.get(COLLECTION_LOCKED_CARDS, { timeout: timeouts.view })
    .first()
    .invoke("attr", "data-testid")
    .then((testid) => {
      picked = String(testid).slice(collectionCardId("").length);
      expect(loop.owned.has(picked), `§14.5: the grid locks ${picked}, a card not owned`).to.eq(false);
    });
  cy.then(() => {
    // The inspect key opens the locked card's preview, Unlock asks, and Confirm spends the token.
    cy.get(ts(collectionCardId(picked))).focus().trigger("keydown", { key: "i" });
    cy.get(ts(collectionTokenOfferId(picked))).click();
    cy.get(ts(collectionTokenOfferConfirmId(picked))).click();
  });
  cy.wait("@redeemCard").then((interception) => {
    expect(interception.response?.statusCode, "POST /api/tokens/redeem-card").to.eq(200);
    expect((interception.request.body as { cardId?: string }).cardId, "the Confirm sends its own card").to.eq(picked);
    expect((interception.response?.body as TokensBody).tokens.card, "§14.5: the redemption spent the token").to.eq(held - 1);
  });
  cy.then(() => {
    read<CollectionBody>(econ(), "/api/collection").then((collection) => {
      const owned = ownedIds(collection);
      expect(owned.has(picked), `§14.5: the card token unlocked ${picked}`).to.eq(true);
      expect(owned.size, "and nothing else").to.eq(loop.owned.size + 1);
      loop.owned = owned;
    });
    // The preview reads the unlocked card as owned. The grid's Missing view has dropped it: Escape closes the
    // preview, which covers the filters, and All brings the card's tile back.
    cy.get(ts(COLLECTION_PREVIEW)).should("have.attr", "data-owned", "true");
    cy.get("body").type("{esc}");
    cy.get(ts(COLLECTION_PREVIEW)).should("not.exist");
    cy.get(ts(filterOwnershipId("all"))).click();
    cy.get(ts(collectionCardId(picked))).should("have.attr", "data-owned", "true");
  });
}

/** 6. R1304000, §14.9: a quest given at once shows on `/collection`. */
function receiveAQuest(): void {
  read<QuestsBody>(econ(), "/api/quests").then((body) => {
    expect(body.quests, "R1304000: an account's first visits start the clock and bring no quest").to.deep.eq([]);
  });
  cy.intercept("POST", "**/api/dev/quests").as("giveQuest");
  openDevTools();
  let given = "";
  pressDevTool(DEV_TOOLS_GIVE_QUEST, "giveQuest", DEV_TOOLS_STATUS_QUESTS).then((body) => {
    given = (body as { quest: { questId: string } }).quest.questId;
  });
  cy.then(() => {
    read<QuestsBody>(econ(), "/api/quests").then((body) => {
      expect(body.quests.map((quest) => quest.questId), "§14.10: the dev tool gave the account that quest").to.deep.eq([given]);
    });
    cy.visitAs(econ(), routes.collectionProgress());
    cy.get(ts(QUESTS_QUEST), { timeout: timeouts.view }).should("have.length", [given].length).and("have.attr", "data-quest-id", given);
  });
}

/**
 * 7. R1313000, R2725000: a full art prints on its owner's own copy once owned and picked, and on no other. The 21 cards'
 * earlier full arts are retired (an Epic token buys none), and the Full art version is a Legendary chase a Legendary
 * token buys (R2728000), which a card wears by its own pick: with none, the setting still asks for the retired Epic.
 */
function earnAFullArt(loop: Loop): void {
  let earned = "";
  let other = "";
  let retired = "";
  read<OwnedCosmeticsBody>(econ(), "/api/cosmetics").then((owned) => {
    // Two of the 21 full-art cards (each keeps its retired still Epic) the account owns, offered the Full art version.
    const cards = COSMETICS.filter((cosmetic): cosmetic is FullArt => cosmetic.kind === "fullArt")
      .filter((cosmetic) => cosmetic.id.startsWith("full-art-") && cosmetic.rarity === "Epic")
      .filter(
        (cosmetic) =>
          loop.owned.has(cosmetic.card) &&
          COSMETIC_OFFERS[VERSION_FULL_ART_ID]?.includes(cosmetic.card) === true &&
          !owned.cards.some(
            (entry) => entry.cardId === cosmetic.card && (entry.cosmeticId === VERSION_FULL_ART_ID || entry.cosmeticId.startsWith("full-art-")),
          ),
      );
    [earned = "", other = ""] = cards.map((cosmetic) => cosmetic.card);
    retired = cards[0]?.id ?? "";
    expect(earned, "a full-art card to earn the Full art version on, owned by the account").to.not.eq("");
    expect(other, "and another, to compare").to.not.eq("");
  });

  // Gated, an owned card whose full art the account lacks prints its normal face.
  cy.then(() => {
    openDeckGated(loop.deckId);
    revealPoolCard(earned, { timeout: timeouts.view }).find(CARD_FACE).should("exist").and("not.have.attr", "data-full-art");
  });

  const paid: CosmeticStep[] = [];
  cy.intercept("POST", "**/api/dev/bar/cosmetic").as("fillCosmeticBar");
  openDevTools();
  for (const fill of THREE_FILLS_PAY) {
    read<TokensBody>(econ(), "/api/tokens").then((before) => {
      pressDevTool(DEV_TOOLS_FILL_COSMETIC_BAR, "fillCosmeticBar", DEV_TOOLS_STATUS_BARS);
      read<TokensBody>(econ(), "/api/tokens").then((after) => {
        expect(heldOf(after, before.nextStep), `the fill paid the cycle's next step, ${before.nextStep} (for the ${fill} fill)`).to.eq(
          heldOf(before, before.nextStep) + 1,
        );
        paid.push(before.nextStep);
      });
    });
  }
  cy.then(() => {
    expect(paid, "R1310003, R2728000: from the cycle's start, a Rare token, an Epic one, then a Legendary one").to.deep.eq([
      ...THREE_FILLS_PAY,
    ]);
    expect(COSMETIC_TOKEN_CYCLE.slice(0, THREE_FILLS_PAY.length), "COSMETIC_TOKEN_CYCLE starts as R2728000 says").to.deep.eq([
      ...THREE_FILLS_PAY,
    ]);
  });

  // R2725000: the retired still Epic is sold no more: 400, and the Epic token is kept.
  read<TokensBody>(econ(), "/api/tokens").then((before) => {
    cy.request<TokensBody>({
      method: "POST",
      url: apiUrl("/api/tokens/redeem-cosmetic"),
      headers: bearerHeaders(econ().token),
      body: { token: EPIC_TOKEN, cosmeticId: retired, cardId: earned },
      failOnStatusCode: false,
    }).then((response) => {
      expect(response.status, `R2725000: POST /api/tokens/redeem-cosmetic for the retired ${retired}`).to.eq(400);
    });
    read<TokensBody>(econ(), "/api/tokens").then((after) => {
      expect(after.tokens.cosmeticEpic, "and the Epic token is not spent").to.eq(before.tokens.cosmeticEpic);
    });
  });

  // R1305003, R2728000: the Legendary token buys the Full art version, for the one card it names.
  read<TokensBody>(econ(), "/api/tokens").then((before) => {
    cy.request<TokensBody>({
      method: "POST",
      url: apiUrl("/api/tokens/redeem-cosmetic"),
      headers: bearerHeaders(econ().token),
      body: { token: LEGENDARY_TOKEN, cosmeticId: VERSION_FULL_ART_ID, cardId: earned },
    }).then((response) => {
      expect(response.status, `POST /api/tokens/redeem-cosmetic for ${VERSION_FULL_ART_ID} on ${earned}`).to.eq(200);
      expect(response.body.tokens.cosmeticLegendary, "§14.5: it spent the Legendary token").to.eq(before.tokens.cosmeticLegendary - 1);
    });
  });
  read<OwnedCosmeticsBody>(econ(), "/api/cosmetics").then((owned) => {
    expect(owned.cards, "R2725000: the account owns the Full art version, on its card").to.deep.include({
      cardId: earned,
      cosmeticId: VERSION_FULL_ART_ID,
    });
  });

  // R1834001, R2725000: the card's own pick names it (the account holds it there), written to the account.
  cy.then(() => {
    cy.request({
      method: "PUT",
      url: apiUrl("/api/card-picks"),
      headers: bearerHeaders(econ().token),
      body: { cardId: earned, fullArt: VERSION_FULL_ART_ID },
    })
      .its("status")
      .should("eq", 200);
  });

  // The next load reads the ownership and the picks again: the owned, picked full art prints, the other still does not.
  cy.then(() => {
    cy.intercept("GET", "**/api/card-picks").as("cardPicks");
    openDeckGated(loop.deckId);
    cy.wait("@cardPicks").its("response.statusCode").should("eq", 200);
    revealPoolCard(earned, { timeout: timeouts.view }).find(CARD_FACE).should("have.attr", "data-full-art", "true");
    revealPoolCard(other).find(CARD_FACE).should("exist").and("not.have.attr", "data-full-art");
  });
}

describe("R1310000 R1310003 R3156000 the economy loop", () => {
  beforeEach(() => {
    expect(SEED, "BUILD M8: every spec sets a seed").to.be.a("string").and.not.eq("");
    // R144: every fixture as a boot leaves it, so e2e-econ is pending and the good code unspent.
    cy.request({ method: "POST", url: apiUrl(E2E_RESEED_PATH) }).its("status").should("eq", 200);
  });

  it("a new account starts with the starter cards, wins on the ladder, opens a pack, redeems its tokens, is given a quest and earns a full art", () => {
    const loop: Loop = { deckId: "", jlore: 0, owned: new Set(), opened: null };
    redeemTheGoodCode(loop);
    winALadderGame(loop);
    buyAndOpenAGlobalPack(loop);
    collectTheNewCards(loop);
    redeemACardToken(loop);
    receiveAQuest();
    earnAFullArt(loop);
  });
});
