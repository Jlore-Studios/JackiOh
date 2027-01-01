// The 16-character code the shared case table (`crates/engine/tests/fixtures/code-input-cases.json`, R191) is written
// for: letters and digits in four groups, which no screen asks for, so its format is the tests' own.

import type { CodeFormat } from "@jackioh/shared";

import { CODE_ALPHABET } from "@jackioh/server-config";

export const LETTERED_CODE_FORMAT: CodeFormat = {
  alphabet: CODE_ALPHABET,
  length: 16,
  groupSize: 4,
  separator: "-",
  maxInputLength: 64,
};
