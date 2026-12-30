# The board's moments beside Hearthstone's

Issue #10186, ruled in R10186000. Attacks (#10182), playing a Unit (#10183), casting a Spell (#10184) and drawing
(#10185) have rulings of their own. Hearthstone's column is what the issue saw in the installed game on 2026-12-29.

## The table

| Moment | Hearthstone | Verdict |
|---|---|---|
| Opponent's play | The card glows as it leaves the hand, then a large copy stays about 2 s while the board resolves | **Changed**: ours stays 1.8 s where it does not cover the board, and only the first second holds the AI. A phone keeps 1 s |
| Several copies summoned | The first lands, then all the copies resolve together | **Changed**: the same, for three copies or more |
| Winning | The board blurs and turns gray, then a framed portrait with laurels arrives | **Changed**: a gray board (blurred above phone size) and your portrait in a laurel |
| Position switch | None | **Changed**, in the same style: it lifts, turns past its rest and settles |
| Death | The Unit breaks up under its damage number, then the board closes the gap | Kept: our crack, burn, embers and smoke are richer, and lanes are fixed, so there is no gap to close |
| Buff | The number turns green and an aura stays | Kept: the number turns green and the art keeps a glow |
| Targeted on-play effect | An arrow, a caption, and a charge of about 1 s | Kept: the Unit already charges, its shot flies to the target and the opponent's aim shows; a second wind-up would slow every Cry |
| Hero power | The coin turns, charges and fires a bolt | Kept: the card game has no hero power, and Activate and Heroic pop-ups have beats of their own |
| Your turn | A banner with a sunburst, and End Turn turns over | Kept: ours has all three |
| Lane slide, swap, backrow set | None | Kept: a set already has a motion of its own |
| Healing, Frozen, a Discover, a Trap or Secret, a Legendary's entrance, losing, a hero destroyed | **Not seen**: no footage could be reached | Left alone; nothing here is written from memory |

## Before and after

Measured in headless Chrome at effects speed 1, from the new view to the last frame that held the mark, so each is
within a frame or two of its constant.

| Moment | Size | Before | After | Recording (before on the left) |
|---|---|---|---|---|
| Opponent's play, close-up | 1280×720 | 981 ms | 1779 ms (961 ms holding the AI) | [opponent-desktop.mp4](opponent-desktop.mp4) |
| | 390×844 | 980 ms | 979 ms | [opponent-phone.mp4](opponent-phone.mp4) |
| Five copies summoned | 1280×720 | 1219 ms | 499 ms | [copies-desktop.mp4](copies-desktop.mp4) |
| | 390×844 | 1256 ms | 506 ms | [copies-phone.mp4](copies-phone.mp4) |
| Winning, until the panel | 1280×720 | 3881 ms | 3883 ms | [win-desktop.mp4](win-desktop.mp4) |
| | 390×844 | 3879 ms | 3889 ms | [win-phone.mp4](win-phone.mp4) |
| Position switch | 1280×720 | 237 ms | 237 ms | [switch-desktop.mp4](switch-desktop.mp4) |
| | 390×844 | 236 ms | 231 ms | [switch-phone.mp4](switch-phone.mp4) |

Each recording plays both boards at the size named, scaled down to sit side by side.
