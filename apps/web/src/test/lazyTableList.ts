// #9033: the tables the client loads after its first screen, one entry each. `lazyTablePlugin.ts` installs an
// entry when a unit test file imports its reader; `lazyTables.ts` installs them all for the component specs
// (#5437). `lazyTables.test.ts` fails when an entry is in one and not the other. Data only, with no imports:
// the plugin reads it in Node, where the readers cannot load.

export type LazyTable = {
  /** The module that holds the table, from `src/`. */
  readonly reader: string;
  /** The reader's own function that fills it. */
  readonly install: string;
  /** The module under `src/test/tables/` whose `install` calls that function with the table. */
  readonly installer: string;
};

export const LAZY_TABLES: readonly LazyTable[] = [
  { reader: "cards/art/scene.ts", install: "installSceneData", installer: "scene.ts" },
  { reader: "cards/versions.ts", install: "installCosmeticOffers", installer: "offers.ts" },
  { reader: "audio/sfxLoader.ts", install: "setSfxForTests", installer: "sfx.ts" },
  { reader: "cards/chinese.ts", install: "loadCardTables", installer: "chinese.ts" },
];
