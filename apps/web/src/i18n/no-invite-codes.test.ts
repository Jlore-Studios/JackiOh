// R10423000: a new account needs no code, so nothing the site ships still speaks of one, in any language. Lobby and
// friend invites are a different thing and keep their words.

import { readFileSync, readdirSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

const WEB = join(dirname(fileURLToPath(import.meta.url)), "../..");

/** "Invite code" in every form the source and the pages wrote it, a code's own constants included. */
const ENGLISH = /invit(?:e|ation)[\s_-]*codes?|invit(?:e|ation)[\s-]*only/iu;

/** Each language's own words for it, as its dictionary had them. */
const TRANSLATED: Readonly<Record<string, RegExp>> = {
  es: /códigos? de invitación/iu,
  fr: /codes? d.invitation/iu,
  id: /kode undangan/iu,
  de: /Einladungs-?codes?/iu,
  it: /codic[ei] d[i']invito/iu,
  ja: /招待コード/u,
  ko: /초대 ?코드/u,
  "pt-BR": /códigos? de convite/iu,
  ru: /код\p{L}* приглашени|пригласительн\p{L}* код/iu,
  th: /โค้ดเชิญ/u,
  tr: /davet kod/iu,
  vi: /mã mời/iu,
  "zh-CN": /邀请码/u,
  "zh-TW": /邀請碼/u,
};

function filesUnder(folder: string, wanted: RegExp): string[] {
  return readdirSync(join(WEB, folder), { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && wanted.test(entry.name))
    .map((entry) => join(entry.parentPath, entry.name));
}

/** `file:line` of every line `pattern` finds. */
function mentions(files: readonly string[], pattern: RegExp): string[] {
  return files.flatMap((file) =>
    readFileSync(file, "utf8")
      .split("\n")
      .flatMap((line, index) => (pattern.test(line) ? [`${relative(WEB, file)}:${String(index + 1)}`] : [])),
  );
}

describe("R10423004 no invite code is left", () => {
  it("R10423004 in the client's source", () => {
    const sources = filesUnder("src", /\.(?:tsx?|css)$/u).filter((file) => !/\.test\.tsx?$/u.test(file));
    expect(sources.length).toBeGreaterThan(0);
    expect(mentions(sources, ENGLISH)).toEqual([]);
  });

  it("R10423004 in the pages a crawler reads", () => {
    const pages = [
      join(WEB, "index.html"),
      join(WEB, "static-pages.ts"),
      ...filesUnder("public", /^_(?:headers|redirects)$|\.(?:js|txt|webmanifest)$/u),
    ];
    expect(mentions(pages, ENGLISH)).toEqual([]);
  });

  it("R10423004 in any dictionary, in English or in its own words", () => {
    const dictionaries = filesUnder("src/i18n", /\.json$/u);
    const languages = dictionaries.map((file) => relative(join(WEB, "src/i18n"), file).replace(".json", "")).sort();
    expect(languages).toEqual(Object.keys(TRANSLATED).sort());
    for (const [language, words] of Object.entries(TRANSLATED)) {
      const file = join(WEB, "src/i18n", `${language}.json`);
      expect(mentions([file], ENGLISH)).toEqual([]);
      expect(mentions([file], words)).toEqual([]);
    }
  });

  it("finds one where it is written, and lets a lobby's invites pass", () => {
    for (const text of ["Invite code", "invite-only", "needsInviteCode", "INVITE_CODE_LENGTH", "an invitation code"]) {
      expect(text).toMatch(ENGLISH);
    }
    for (const text of ["Invite to lobby", "dropInvite(invite.code)", "invites a friend", "/invite /signed-in/ 200"]) {
      expect(text).not.toMatch(ENGLISH);
    }
  });
});
