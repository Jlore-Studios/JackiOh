// The GitHub releases (github.ts): one per shipped version, read as the Patch notes page reads it, a
// pre-release while only staging has it, each tagged at the commit that brought it to main; none for a
// micro a patch rolls up or the next daily patch will (R3944002).

import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { snapshotReader } from "./deltas.ts";
import { GITHUB_RELEASE_BODY_LIMIT } from "./constants.ts";
import {
  DAILY_PATCHES,
  DAILY_SNAPSHOTS,
  DM1,
  DM2,
  DM3,
  DP,
  FIXTURE_PATCHES,
  FIXTURE_SNAPSHOTS,
  M1,
  M2,
  TIERED_PATCHES,
  TIERED_SNAPSHOTS,
  V1,
  V2,
  V3,
} from "./fixtures.ts";
import { githubReleases, markdownText, type GithubRelease, type GithubReleases, type ShippedRecord } from "./github.ts";
import { releaseArtPath } from "./releaseArt.ts";
import { tiers, type Release } from "./releases.ts";
import type { Patch, TechnicalEntry } from "./source.ts";

const SITES = { production: "https://prod.example", staging: "https://staging.example", patchNotes: "/patch-notes" };
// #3601: the script's run over the whole history, in a process of its own, and what it may print.
const SCRIPT_MS = 120_000;
const SCRIPT_OUTPUT_BYTES = 256 * 1024 * 1024;
const SHIPPED: readonly ShippedRecord[] = [
  { version: V1, commit: "c1" },
  { version: V2, commit: "c2" },
  { version: V3, commit: "c3" },
  { version: M1, commit: "cm1" },
  { version: M2, commit: "cm2" },
];
const TECHNICAL: readonly TechnicalEntry[] = [
  { version: V3, commit: "t1", pr: 1, title: "faster menus", kind: "app", player: "Menus open **faster**." },
  { version: V3, commit: "t2", pr: 2, title: "a refactor", kind: "internal", player: "Nothing a player sees." },
];

function fixtureReleases(options: { live?: readonly string[]; patches?: readonly Patch[]; releases?: readonly Release[]; limit?: number } = {}) {
  return githubReleases({
    patches: options.patches ?? FIXTURE_PATCHES,
    shipped: SHIPPED,
    technical: TECHNICAL,
    snapshot: (version) => FIXTURE_SNAPSHOTS[version] ?? null,
    live: new Set(options.live ?? [V1, V2, V3]),
    sites: SITES,
    ...(options.releases === undefined ? {} : { releases: options.releases }),
    ...(options.limit === undefined ? {} : { limit: options.limit }),
  });
}

/** R3012001: the tiered history (major V1, patch V2, micros M1 and M2, patch V3), V3 only on staging unless `live` says otherwise. */
function tieredReleases(live: readonly string[] = [V1, V2, M1, M2]) {
  return githubReleases({
    patches: TIERED_PATCHES,
    shipped: SHIPPED,
    technical: TECHNICAL,
    snapshot: (version) => TIERED_SNAPSHOTS[version] ?? null,
    live: new Set(live),
    sites: SITES,
  });
}

function release(releases: readonly GithubRelease[], tag: string): GithubRelease {
  const found = releases.find((candidate) => candidate.tag === tag);
  if (found === undefined) throw new Error(`no release ${tag}`);
  return found;
}

describe("GitHub releases", () => {
  it("are one per shipped version in patches.json's order, each tagged at the commit shipped.json records", () => {
    const { releases } = fixtureReleases();
    expect(releases.map(({ tag, target }) => [tag, target])).toEqual([
      [V1, "c1"],
      [V2, "c2"],
      [V3, "c3"],
    ]);
    // A patch with no player note is named by its record's title, as the page names it.
    expect(releases.map((entry) => entry.name)).toEqual([`${V1} — First cards`, `${V2} — The knight grows`, `${V3} — Two fixture sets`]);
  });

  it("make a version only staging has a pre-release, and mark the newest one production has Latest", () => {
    const { latest, releases } = fixtureReleases({ live: [V1, V2] });
    expect(latest).toBe(V2);
    expect(releases.map((entry) => entry.prerelease)).toEqual([false, false, true]);
    const staged = release(releases, V3).body;
    expect(staged).toContain("> [!NOTE]");
    expect(staged).toContain("[staging.example](https://staging.example)");
    expect(staged).toContain("Patch notes on [staging.example](https://staging.example/patch-notes)");
    expect(release(releases, V2).body).not.toContain("[!NOTE]");
    expect(release(releases, V2).body).toContain("Patch notes on [prod.example](https://prod.example/patch-notes)");
    expect(fixtureReleases({ live: [] }).latest).toBeNull();
  });

  it("read a patch's note under the page's headings in its order, then its technical lines players read", () => {
    const body = release(fixtureReleases().releases, V3).body;
    const at = (text: string): number => body.indexOf(text);
    expect(body.startsWith("<!-- Written by .github/workflows/releases.yml")).toBe(true);
    expect(body).toContain("**2026-03-04** · Earlier patches · Micro patch");
    expect(at("### ✨ New")).toBeGreaterThan(0);
    expect(at("### ⚖️ Balance")).toBeGreaterThan(at("### ✨ New"));
    expect(at("### 🩹 Fixes")).toBeGreaterThan(at("### ⚖️ Balance"));
    expect(at("### ⚙️ Technical changes")).toBeGreaterThan(at("### 🩹 Fixes"));
    expect(body).toContain("- Test Bolt costs (2), up from (1).");
    // A line a person wrote keeps its emphasis; an Internal entry is the record's alone.
    expect(body).toContain("- Menus open **faster**.");
    expect(body).not.toContain("Nothing a player sees.");
    expect(body).not.toContain("### 🔄 Changes");
    expect(release(fixtureReleases().releases, V2).body).not.toContain("### ✨ New");
  });

  it("list a patch's cards as the page does: what changed on each, the details it doesn't print, the added by set and the removed", () => {
    const { releases } = fixtureReleases();
    const third = release(releases, V3).body;
    expect(third).toContain("**3 cards added · 2 cards changed**");
    expect(third).toContain("<summary>Show the 5 cards</summary>");
    expect(third).toContain("#### Changed (1)\n\n- **Test Bolt**\n  - Cost:");
    expect(third).toContain("  - Text: Deal <ins>4</ins> damage. <ins>Your</ins> Spells cost (1) less.<br>_Was:_ Deal <del>3</del> damage. Spells cost (1) less <del>this turn</del>.");
    expect(third).toContain("#### Changed only in details the card doesn't print (1)\n\n- **Quiet Golem**: Lines of code:");
    expect(third).toContain("#### Added (3)\n\n**Classic** (1): Fresh Face\n\n**Classic+** (1): Pancake Pal\n\n**Classic+ tokens** (1): Syrup Token");
    const second = release(releases, V2).body;
    expect(second).toContain("#### Removed (1)\n\nOld Relic");
  });

  it("open a release line's major with the line's summary and technical changes, which no other patch repeats", () => {
    const line: Release = { id: "fixture", name: "Fixture line", summary: "Four test cards, then more.", technical: ["A test screen."] };
    // R3944002: V2 and V3 are patches, so neither waits for a daily patch, which would give it no release.
    const patches = FIXTURE_PATCHES.map((patch, at) => ({ ...patch, tier: at === 0 ? ("major" as const) : ("patch" as const) }));
    const { releases } = fixtureReleases({ patches, releases: [line] });
    const major = release(releases, V1).body;
    expect(major).toContain("**2026-01-02** · Fixture line · Major version");
    expect(major).toContain("## Fixture line\n\n_Four test cards, then more._\n\n**Technical changes**\n\n- A test screen.\n\n---");
    expect(release(releases, V3).body).toContain("· Fixture line ·");
    expect(release(releases, V3).body).not.toContain("## Fixture line");
  });

  it("R1369000 R3944001 open a major's line when the major rolls up micros shipped before it", () => {
    // v0.8.0 rolled up v0.7.5b to e: its line holds those micros, older than the major that opens it.
    const lines: Release[] = [
      { id: "first", name: "First line", summary: "The first set.", technical: [] },
      { id: "second", name: "Second line", summary: "The second set.", technical: [] },
    ];
    const patches = TIERED_PATCHES.map((patch) => (patch.version === V3 ? { ...patch, tier: "major" as const, includes: [M1, M2] } : patch));
    const { releases } = githubReleases({
      patches,
      shipped: SHIPPED,
      technical: TECHNICAL,
      snapshot: (version) => TIERED_SNAPSHOTS[version] ?? null,
      live: new Set([V1, V2, M1, M2, V3]),
      sites: SITES,
      releases: lines,
    });
    expect(releases.map((entry) => entry.tag)).toEqual([V1, V2, V3]);
    expect(release(releases, V1).body).toContain("## First line");
    const major = release(releases, V3).body;
    expect(major).toContain("· Second line · Major version");
    expect(major).toContain("## Second line\n\n_The second set._\n\n---");
    expect(major).toContain("### 📸 Snapshots (2)");
    expect(releases.filter((entry) => entry.body.includes("\n## ")).map((entry) => entry.tag)).toEqual([V1, V3]);
  });

  it("list the cards more briefly while a body is over the limit, down to its counts", () => {
    const full = release(fixtureReleases().releases, V3).body;
    const summary = release(fixtureReleases({ limit: full.length - 1 }).releases, V3).body;
    expect(summary).toContain("- **Test Bolt**: Cost:");
    expect(summary).not.toContain("<ins>");
    const counts = release(fixtureReleases({ limit: 1 }).releases, V3).body;
    expect(counts).toContain("**3 cards added · 2 cards changed**");
    expect(counts).not.toContain("<details>");
  });

  it("#2681 embeds each release's artwork from staging or production as appropriate", () => {
    // V3 is only on staging: its image is the staging host's; V1 and V2, on production, have production's.
    const { releases } = tieredReleases();
    const image = (tag: string, site: string): string => `(${site}${releaseArtPath(tag)})`;
    expect(release(releases, V3).body).toContain(image(V3, "https://staging.example"));
    expect(release(releases, V3).body).not.toContain("https://prod.example/release-art/");
    for (const tag of [V1, V2]) {
      expect(release(releases, tag).body).toContain(image(tag, "https://prod.example"));
      expect(release(releases, tag).body).not.toContain("https://staging.example/release-art/");
    }
    // One image per release, in the Markdown a release reads: its alt names the patch, and it comes straight after the date line.
    const body = release(releases, V3).body;
    expect(body.match(/!\[/gu)).toHaveLength(1);
    expect(body).toContain(`**2026-03-04** · Core · Patch\n\n![${V3}: Two fixture sets, release artwork]${image(V3, "https://staging.example")}\n\n`);
    // Every level of card detail keeps it.
    for (const limit of [GITHUB_RELEASE_BODY_LIMIT, release(tieredReleases().releases, V3).body.length - 1, 1]) {
      const cut = githubReleases({
        patches: TIERED_PATCHES,
        shipped: SHIPPED,
        technical: TECHNICAL,
        snapshot: (version) => TIERED_SNAPSHOTS[version] ?? null,
        live: new Set([V1, V2, M1, M2]),
        sites: SITES,
        limit,
      });
      expect(release(cut.releases, V3).body, String(limit)).toContain(releaseArtPath(V3));
    }
    // A title with Markdown in it cannot break the image out of its brackets.
    const odd: Patch[] = TIERED_PATCHES.map((patch) => (patch.version === V2 ? { ...patch, title: "A [b](x) *title*" } : patch));
    const written = release(
      githubReleases({ patches: odd, shipped: SHIPPED, technical: TECHNICAL, snapshot: (version) => TIERED_SNAPSHOTS[version] ?? null, live: new Set([V1, V2, M1, M2]), sites: SITES }).releases,
      V2,
    ).body;
    expect(written).toContain(`![${V2}: A \\[b\\](x) \\*title\\*, release artwork]${image(V2, "https://prod.example")}`);
  });

  it("R3012001 a major's release links its still poster, and a micro patch's release carries no image", () => {
    const { releases } = tieredReleases();
    // A major's image is its `.svg`, which is the still poster (the `-still` file holds the same bytes).
    const major = release(releases, V1).body;
    expect(major).toContain(`(${SITES.production}/release-art/${V1}.svg)`);
    expect(major).not.toContain("-still.svg");
    expect(major).toContain("· Major version");
    // A micro's release carries notes and no artwork at all, whichever host holds it.
    for (const tag of [M1, M2]) {
      const body = release(releases, tag).body;
      expect(body, tag).not.toContain("![");
      expect(body, tag).not.toContain("release-art");
      expect(body, tag).toContain("Micro patch");
    }
    expect(release(tieredReleases([]).releases, M1).body).not.toContain("release-art");
    // V2 follows V1 and carries its own image, as a patch does.
    expect(release(releases, V2).body).toContain(`(${SITES.production}/release-art/${V2}.svg)`);
  });

  it("escape what Markdown would read in a card's words, and keep its line breaks", () => {
    expect(markdownText("*Star* <b>_x_</b> [1]\nDraw ~2~ | `go`")).toBe("\\*Star\\* \\<b\\>\\_x\\_\\</b\\> \\[1\\]<br>Draw \\~2\\~ \\| \\`go\\`");
  });
});

describe("R3944002 GitHub releases of a daily history", () => {
  const shipped: readonly ShippedRecord[] = [V1, DM1, DM2, DP, DM3].map((version) => ({ version, commit: `c-${version}` }));
  const daily = (live: readonly string[]) =>
    githubReleases({
      patches: DAILY_PATCHES,
      shipped,
      technical: [],
      snapshot: (version) => DAILY_SNAPSHOTS[version] ?? null,
      live: new Set(live),
      sites: SITES,
    });

  it("R3944002 give no micro a release of its own: a daily patch's lists them as its snapshots, and its cards are theirs", () => {
    const { latest, releases } = daily([V1, DM1, DM2, DP, DM3]);
    // DM1 and DM2 are DP's, and DM3 waits for the next daily patch.
    expect(releases.map((entry) => entry.tag)).toEqual([V1, DP]);
    expect(latest).toBe(DP);
    const body = release(releases, DP).body;
    expect(body).toContain("### 📸 Snapshots (2)");
    expect(body).toContain(`- **${markdownText(DM1)}** · 2026-04-01 · Knight grows\n- **${markdownText(DM2)}** · 2026-04-01 · Bolt rework`);
    expect(body.indexOf("Snapshots")).toBeLessThan(body.indexOf("### 🃏 Cards"));
    // Its note is its own, merged from theirs; its cards are what the day did, against V1.
    expect(body).toContain("- Test Knight costs (3), up from (2).");
    expect(body).toContain("- Test Bolt deals more damage.");
    expect(body).toContain("**2 cards changed · 1 card removed**");
    expect(body).toContain("**Test Knight**");
    expect(body).toContain("**Test Bolt**");
    expect(body).toMatch(/#### Removed \(1\)\n\nOld Relic/u);
    expect(body).toContain(`(${SITES.production}/release-art/${DP}.svg)`);
    expect(release(releases, V1).body).not.toContain("Snapshots");
  });

  it("R3944002 a daily patch only staging has is a pre-release, and Latest stays the newest production holds", () => {
    const { latest, releases } = daily([V1, DM1]);
    expect(releases.map((entry) => [entry.tag, entry.prerelease])).toEqual([
      [V1, false],
      [DP, true],
    ]);
    expect(latest).toBe(V1);
    expect(release(releases, DP).body).toContain("**On staging.**");
  });
});

describe("GitHub releases of the real history", () => {
  const dir = join(dirname(fileURLToPath(import.meta.url)), "../../../../crates/cards/patches");
  const read = <T>(file: string): T => JSON.parse(readFileSync(join(dir, file), "utf8")) as T;
  const patches = read<Patch[]>("patches.json");
  const shipped = read<ShippedRecord[]>("shipped.json");
  const { latest, releases } = githubReleases({
    patches,
    shipped,
    technical: read<TechnicalEntry[]>("technical.json"),
    snapshot: snapshotReader((stem) => read<unknown>(`${stem}.json`)),
    live: new Set(patches.map((patch) => patch.version)),
    sites: SITES,
  });

  it("R3944002 give every shipped version one release within GitHub's limit, but a micro a patch rolls up or the next daily patch will, the newest Latest", () => {
    const tierList = tiers(patches);
    const newestHost = tierList.findLastIndex((tier) => tier !== "micro");
    const included = new Set(patches.flatMap((patch) => patch.includes ?? []));
    const own = patches.filter((patch, at) => tierList[at] !== "micro" || (!included.has(patch.version) && at <= newestHost));
    expect(releases.map((entry) => entry.tag)).toEqual(own.map((patch) => patch.version));
    expect(latest).toBe(own.at(-1)?.version);
    for (const entry of releases) {
      expect(entry.body.length, entry.tag).toBeLessThanOrEqual(GITHUB_RELEASE_BODY_LIMIT);
      expect(entry.target, entry.tag).toMatch(/^[0-9a-f]{40}$/u);
      // #2681, R3012001: a major or a patch names its own tag's artwork, the encoded version in its path; a micro patch has none.
      const art = `](${SITES.production}/release-art/${encodeURIComponent(entry.tag)}.svg)`;
      if (patches.find((patch) => patch.version === entry.tag)?.tier === "micro") expect(entry.body, entry.tag).not.toContain("release-art");
      else expect(entry.body, entry.tag).toContain(art);
    }
  });

  it("tag the patches rebuilt from git history at their own commits, and every other at shipped.json's", () => {
    const commit = new Map(shipped.map((record) => [record.version, record.commit]));
    const rebuilt = releases.filter((entry) => entry.target !== commit.get(entry.tag));
    expect(rebuilt.map(({ tag, target }) => [tag, target.slice(0, 7)])).toEqual([
      ["v0.1.0", "4626690"],
      ["v0.1.0b", "cd780db"],
      ["v0.1.0c", "a17a9e8"],
      ["v0.1.0d", "c219bb4"],
      ["v0.1.1", "1005c50"],
    ]);
  });

  it("open each release line at its major, Core's at the first", () => {
    const opened = releases.filter((entry) => entry.body.includes("\n## ")).map((entry) => entry.tag);
    expect(opened[0]).toBe("v0.1.0");
    expect(opened).toEqual(patches.filter((patch) => patch.tier === "major").map((patch) => patch.version));
  });

  // #3601: releases.yml runs the script in a process of its own, which must load the WebAssembly module
  // itself (#3161's face model diffs a card's words); every case above shares the one test/setup.ts
  // loaded, so none saw the script fail on every run for four days. The hosts are the script's own, so
  // the bodies differ from these and are only held to be there.
  it(
    "are what scripts/github-releases.ts prints when run as releases.yml runs it (#3601)",
    () => {
      const web = join(dirname(fileURLToPath(import.meta.url)), "../..");
      const run = spawnSync(process.execPath, ["--import", "tsx", "scripts/github-releases.ts"], {
        cwd: web,
        encoding: "utf8",
        maxBuffer: SCRIPT_OUTPUT_BYTES,
      });
      expect(run.status, run.stderr).toBe(0);
      const printed = JSON.parse(run.stdout) as GithubReleases;
      const heads = (list: readonly GithubRelease[]) => list.map(({ tag, target, name, prerelease }) => ({ tag, target, name, prerelease }));
      expect(printed.latest).toBe(latest);
      expect(heads(printed.releases)).toEqual(heads(releases));
      for (const entry of printed.releases) expect(entry.body, entry.tag).not.toBe("");
    },
    SCRIPT_MS,
  );
});

// The workflow runs only on main, production and by hand, so a pull request holds its text here.
describe("the workflow that publishes them (.github/workflows/releases.yml)", () => {
  const workflow = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "../../../../.github/workflows/releases.yml"), "utf8");

  it("builds the WebAssembly module before the script loads it (#3601)", () => {
    const build = workflow.indexOf("run: sh scripts/build-wasm.sh");
    expect(build).toBeGreaterThan(-1);
    expect(build).toBeLessThan(workflow.indexOf("exec tsx scripts/github-releases.ts"));
    expect(workflow).not.toContain('rust: "false"');
  });

  it("hands a failed run to the night bot, never Squishy, and closes it when a run publishes (#3632, #3676)", () => {
    expect(workflow).toContain('TITLE: "CI: GitHub releases failed"');
    expect(workflow).toContain("BOT_LOGIN: jgoetzmann-bot");
    expect(workflow).toContain('--add-assignee "$BOT_LOGIN" --add-label "$BOT_QUEUE"');
    expect(workflow).not.toMatch(/squishy-squooby|squishy:build/u);
    expect(workflow).toContain("needs.publish.result == 'failure' || needs.publish.result == 'success'");
  });
});
