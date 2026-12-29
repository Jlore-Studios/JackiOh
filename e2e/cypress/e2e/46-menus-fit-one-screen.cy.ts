// 46: every menu fits one screen (#1581, R1581000), at the first, third, fifth and seventh of `MENU_SIZES`, and a phone on its side.
// 46-menus-fit-one-screen-1.cy.ts plays the rest: one file held every size until a slow runner took it past its stall
// limit (#10196). The tests are support/menusFit.ts's. Daily only (#4092): it is not in SMOKE in
// scripts/shard-specs.mjs. Networked: needs `E2E=1 cargo run --release -p jackioh-server`.

import { menusFitOneScreen } from "../../support/menusFit.ts";

menusFitOneScreen(0);
