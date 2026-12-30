// R10195000: puts painted card art in the site's R2 bucket and lists it in src/cards/art/files.json (ART.md).
//
//   pnpm exec tsx apps/web/scripts/art-upload.ts <file.webp>...           # from the repository's root
//   pnpm exec tsx apps/web/scripts/art-upload.ts --local <file.webp>...   # only to look at, uploading nothing
//
// A file is named for its card (`core-002.webp`, `core-002-far.webp`). One that breaks the convention refuses the whole
// delivery before anything is uploaded, so a card's flat picture and its layers go in one call. The list is written once
// every file is up. Uploading signs in as wrangler does: `wrangler login`, or CLOUDFLARE_API_TOKEN.
//
// `--local` puts the files in apps/web/public/art/, which git ignores, under the names the site serves, so the dev server
// shows them. The list it writes names files the bucket lacks: commit it only after the same call without `--local`.

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

import { ART_HASH_CHARS, withDelivery } from "../src/cards/art/convention.ts";
import { ART_FILES, artObjectKey } from "../src/cards/art/manifest.ts";

/** The one bucket both sites read (docs/deploy-cloudflare.md, The card art bucket). */
const BUCKET = "jackioh-art";

const WEB = join(dirname(fileURLToPath(import.meta.url)), "..");
const ROOT = join(WEB, "../..");
const LIST = join(WEB, "src/cards/art/files.json");
const LOCAL = join(WEB, "public/art");

function json(path: string): Record<string, unknown> {
  return JSON.parse(readFileSync(join(ROOT, path), "utf8")) as Record<string, unknown>;
}

const { values, positionals } = parseArgs({ allowPositionals: true, options: { local: { type: "boolean", default: false } } });
if (positionals.length === 0) {
  console.error("name the painted files: see the head of apps/web/scripts/art-upload.ts");
  process.exit(1);
}

const delivered = new Map(
  positionals.map((path) => {
    const bytes = new Uint8Array(readFileSync(path));
    const hash = createHash("sha256").update(bytes).digest("hex").slice(0, ART_HASH_CHARS);
    return [basename(path), { path: resolve(path), bytes, hash }] as const;
  }),
);
if (delivered.size !== positionals.length) {
  console.error("refused, nothing uploaded: two of the files have one name");
  process.exit(1);
}
const { files, problems } = withDelivery(ART_FILES, delivered, new Set(Object.keys(json("crates/cards/catalog.json"))));
if (problems.length > 0) {
  console.error(`refused, nothing uploaded:\n${problems.join("\n")}`);
  process.exit(1);
}

for (const [name, { path, hash }] of delivered) {
  const key = artObjectKey(name, hash);
  if (values.local) {
    mkdirSync(LOCAL, { recursive: true });
    copyFileSync(path, join(LOCAL, key));
    continue;
  }
  execFileSync(
    "pnpm",
    ["--dir", join(ROOT, "apps/edge"), "exec", "wrangler", "r2", "object", "put", `${BUCKET}/${key}`, "--file", path, "--content-type", "image/webp", "--remote"],
    { stdio: "inherit", env: { ...process.env, CLOUDFLARE_ACCOUNT_ID: String(json("infra/cloudflare.json")["account_id"]) } },
  );
}

// One line a file, so two groups painted at once merge.
const lines = Object.entries(files).map(([name, file]) => `  ${JSON.stringify(name)}: ${JSON.stringify(file)}`);
writeFileSync(LIST, lines.length === 0 ? "{}\n" : `{\n${lines.join(",\n")}\n}\n`);
console.log(`${String(delivered.size)} listed in files.json${values.local ? ", none uploaded: do not commit the list yet" : " and uploaded"}`);
