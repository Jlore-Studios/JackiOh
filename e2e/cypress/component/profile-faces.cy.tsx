// The profile pictures and frames in a browser (#10039, R10039000, R10039001): each is a square of its own size
// with its frame round it, the picker fits a desktop and a phone, and `--expose shots=1` takes the sheet of every
// picture and frame at the smallest and the largest size they are drawn, and the screens that show them.

import { FACE_SIZE_PX, type FaceSize } from "../../../apps/web/src/profile/config.ts";
import { facePickerTestid } from "../../../apps/web/src/profile/FacePicker.tsx";
import { ProfileFace, faceTestid } from "../../../apps/web/src/profile/ProfileFace.tsx";
import { cosmeticName } from "../../../apps/web/src/cards/cosmeticNames.ts";
import { AccountCosmeticsOwned } from "../../../apps/web/src/cards/cosmetics.ts";
import AccountRoute, { accountTestid } from "../../../apps/web/src/routes/account.tsx";
import LeaderboardRoute, { leaderboardTestid } from "../../../apps/web/src/routes/leaderboard.tsx";
import { COSMETICS } from "../../../apps/web/src/wire/generated/cosmetics.ts";
import { viewports } from "../../support/config.ts";
import { evidenceShot } from "../../support/evidence.ts";
import { ts } from "../../support/testids.ts";

const PICTURES = COSMETICS.filter(({ kind }) => kind === "profilePicture");
const FRAMES = COSMETICS.filter(({ kind }) => kind === "profileFrame");
/** What an account that has opened some packs owns. */
const OWNED = new Set(["portrait-timmy", "picture-dice", "picture-black-hole", "picture-galaxy", "frame-ink", "frame-prism"]);
const SIZES: readonly FaceSize[] = ["list", "header"];
/** Subpixel rounding. */
const EDGE_SLACK_PX = 0.5;

const RANK = { tier: "normal", division: 3, pips: 1, pipsPerDivision: 3, floor: "rotten" } as const;
const own = (ladder: string) => ({
  season: "v0.10",
  ladder,
  profileId: "p1",
  username: "Max#3",
  rank: RANK,
  streak: 0,
  record: { games: 10, wins: 7, losses: 2, draws: 1 },
  badges: [],
});
const row = (at: number, face?: { picture: string; frame: string }) => ({
  profileId: `p-${String(at)}`,
  username: `Player#${String(at)}`,
  you: false,
  ...(face === undefined ? {} : { face }),
});
const BODIES: Record<string, unknown> = {
  "/api/profile": {
    id: "p1",
    email: "player1@example.com",
    status: "active",
    record: { wins: 7, losses: 2, draws: 1 },
    winRate: 0.7,
    createdAt: Date.UTC(2026, 9, 5),
    face: { picture: "picture-galaxy", frame: "frame-ink" },
  },
  "/api/ranked": own("constructed"),
  "/api/replays": { replays: [], nextBefore: null },
  "/api/daily/settings": { emailOn: true, hasEmail: true, vapidPublicKey: null, pushDevices: 0 },
  "/api/leaderboard": {
    season: "v0.10",
    ladder: "constructed",
    jlorious: PICTURES.slice(0, 8).map(({ id }, at) => ({ ...row(at, { picture: id, frame: FRAMES[at]?.id ?? "" }), position: at + 1 })),
    tiers: [{ tier: "mythic", count: 1, players: [{ ...row(90), division: 1, pips: 2 }] }],
    raisins: 3,
    you: RANK,
  },
};

function serveFixtures(): void {
  cy.window({ log: false }).then((win) => {
    const passThrough = win.fetch.bind(win);
    cy.stub(win, "fetch").callsFake((input: RequestInfo | URL, init?: RequestInit) => {
      const url = input instanceof win.Request ? input.url : String(input);
      const body = BODIES[new URL(url, win.location.href).pathname];
      if (body === undefined) return passThrough(input, init);
      return Promise.resolve(new win.Response(JSON.stringify(body), { status: 200, headers: { "content-type": "application/json" } }));
    });
  });
}

/** Every face on the page has its art. */
function expectDrawn(): void {
  cy.get(ts(faceTestid)).should(($faces) => {
    expect($faces.length, "faces on the page").to.be.greaterThan(0);
    const bare = [...$faces].filter((face) => face.querySelector(".face-art svg") === null);
    expect(bare.length, "faces with no art yet").to.eq(0);
  });
}

function Sheet() {
  const line = (title: string, entries: typeof PICTURES | typeof FRAMES, slot: "picture" | "frame") => (
    <>
      <h2 style={{ margin: "8px 0", font: "700 15px sans-serif" }}>{title}</h2>
      <div style={{ display: "grid", gridTemplateColumns: "repeat(6, 1fr)", gap: 8 }}>
        {entries.map((entry) => (
          <div key={entry.id} data-sheet={entry.id} style={{ display: "flex", gap: 8, alignItems: "center", font: "11px sans-serif" }}>
            {SIZES.map((size) => (
              <ProfileFace key={size} face={{ [slot]: entry.id }} size={size} />
            ))}
            <span>
              {cosmeticName(entry.id)}
              <br />
              {entry.rarity}
            </span>
          </div>
        ))}
      </div>
    </>
  );
  return (
    <div id="sheet" style={{ width: 1240, padding: 16, background: "#2a1a10", color: "#f3e6c8" }}>
      {line("Profile pictures, at 24 px and 72 px", PICTURES, "picture")}
      {line("Frames, at 24 px and 72 px", FRAMES, "frame")}
    </div>
  );
}

describe("R10039000 every profile picture and frame", () => {
  it("R10039000 each fills its square at the smallest and the largest size, its frame round its picture", () => {
    cy.viewport(1280, 900);
    cy.mount(<Sheet />);
    expectDrawn();
    cy.get("[data-sheet]").should("have.length", PICTURES.length + FRAMES.length);
    cy.get("[data-sheet]").then(($entries) => {
      for (const entry of $entries) {
        const faces = [...entry.querySelectorAll(ts(faceTestid))];
        for (const [at, face] of faces.entries()) {
          const size = SIZES[at];
          if (size === undefined) throw new Error("a face past the sizes drawn");
          const box = face.getBoundingClientRect();
          const picture = face.querySelector(".face-art__picture")?.getBoundingClientRect();
          const name = `${entry.dataset["sheet"] ?? ""} at ${size}`;
          expect([box.width, box.height], name).to.deep.eq([FACE_SIZE_PX[size], FACE_SIZE_PX[size]]);
          expect(picture?.left ?? 0, `${name}: the frame shows left of the picture`).to.be.greaterThan(box.left + EDGE_SLACK_PX);
          expect(picture?.right ?? 0, `${name}: and right of it`).to.be.lessThan(box.right - EDGE_SLACK_PX);
        }
      }
    });
    evidenceShot("profile-faces-sheet", { overwrite: true }, "#sheet");
  });
});

for (const size of Object.values(viewports)) {
  describe(`R10039001 the screens that show them, at ${size.label}`, () => {
    beforeEach(() => {
      cy.viewport(size.width, size.height);
      serveFixtures();
    });

    it(`R10039001 the account screen's picture opens the picker, which fits the window at ${size.label}`, () => {
      cy.mount(
        <AccountCosmeticsOwned owned={OWNED}>
          <AccountRoute token="token-1" />
        </AccountCosmeticsOwned>,
      );
      cy.get(ts(accountTestid.portrait)).find(ts(faceTestid)).should("have.attr", "data-picture", "picture-galaxy");
      expectDrawn();
      cy.get(ts(accountTestid.portrait)).should(($button) => {
        // The shell's own button padding squashed it once.
        const box = $button.find(ts(faceTestid))[0]?.getBoundingClientRect();
        expect([box?.width, box?.height], "the header's picture").to.deep.eq([FACE_SIZE_PX.header, FACE_SIZE_PX.header]);
      });
      evidenceShot(`profile-faces-account-${size.label}`, { overwrite: true, capture: "viewport" });
      cy.get(ts(accountTestid.portrait)).click();
      cy.get(ts(facePickerTestid.dialog)).should(($dialog) => {
        const box = $dialog[0]?.getBoundingClientRect();
        expect(box?.left ?? -1, "its left edge").to.be.at.least(0);
        expect(box?.right ?? size.width + 1, "its right edge").to.be.at.most(size.width);
        const wide = [...$dialog.find("li")].filter((item) => item.scrollWidth > item.clientWidth + 1);
        expect(wide.length, "items wider than their cell").to.eq(0);
      });
      expectDrawn();
      evidenceShot(`profile-faces-picker-${size.label}`, { overwrite: true, capture: "viewport" });
      cy.get(ts(facePickerTestid.how("picture", "Legendary"))).scrollIntoView();
      evidenceShot(`profile-faces-locked-${size.label}`, { overwrite: true, capture: "viewport" });
    });

    it(`R10039002 the leaderboard's rows keep their picture and name on one line at ${size.label}`, () => {
      cy.mount(<LeaderboardRoute token="token-1" />);
      cy.get(ts(leaderboardTestid.jlorious)).find(ts(faceTestid)).should("have.length", 8);
      expectDrawn();
      cy.get(".leaderboard-name").should(($names) => {
        for (const name of $names) {
          const [face, word] = [name.querySelector(ts(faceTestid)), name.querySelector(".username")].map((part) => part?.getBoundingClientRect());
          if (face === undefined || word === undefined) throw new Error("a row with no picture or no name");
          expect(word.left, "the name follows the picture").to.be.at.least(face.right);
          expect(Math.abs((word.top + word.bottom) / 2 - (face.top + face.bottom) / 2), "on its line").to.be.at.most(FACE_SIZE_PX.list / 4);
        }
      });
      evidenceShot(`profile-faces-leaderboard-${size.label}`, { overwrite: true, capture: "viewport" });
    });
  });
}
