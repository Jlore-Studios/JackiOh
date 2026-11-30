// #5001 PROOF ONLY, reverted before merge: spec 36 with englishProblems rejecting every line that names Rampaging Rhino
// (meditative-002). Expected: game 1 fails on both attempts naming it, and the last test lists it among the cards no game
// played.
import "./36-meditative-play-through.cy.ts";

(globalThis as { plant5001?: string }).plant5001 = "Rampaging Rhino";
