// #9418: a `.json5` table imports as its parsed data (`../json5-tables.ts`), checked by the module that reads it.
declare module "*.json5" {
  const data: unknown;
  export default data;
}
