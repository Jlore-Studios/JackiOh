# `@jackioh/web`

The JackiOh client: React 19 + Vite. It renders a `PlayerView` and nothing else. The engine, the AI
and the deck validator it runs locally are the Rust crates compiled to WebAssembly (`crates/wasm`,
[The engine as WebAssembly](#the-engine-as-webassembly) below).

`game/Game.tsx` is the one board; each of its layers has one owning module: animations (`game/animations.ts`),
effects (`fx/`), audio (`audio/`), cards (`cards/`), drag (`game/drag/`) and settings (`settings/`).
A Unit summoned and sent to attack in the same batch (issue #8515) is drawn from its `summoned` event
through its attack, then its death when it dies there.

## Supported browsers

Chrome and Edge 111, Firefox 114, Safari and iOS 16.4, and newer: Vite's default build target, since
`vite.config.ts` sets no `build.target`. Older browsers may run the client but are not supported.

A browser too old to run it is told so (R9591000). `public/old-browser.js`, a plain ES5 script of the
site's own (the CSP refuses inline ones) that every page runs before the entry script, shows one line,
in the reader's language when the game has it switched on and in English otherwise, when something has
failed in a way an old browser causes and the client still has
not started a few seconds later. A slow connection, a failed download or an error of ours in a current
browser shows nothing. It stays ES5 (`src/net/old-browser.test.ts`), and `eslint.config.js` bans regex
lookbehind in the client and the Worker, which stops a whole file from parsing before Safari 16.4.

## The one rule

CLAUDE.md rule 7 and SPEC §10.8: **the client sends intent and renders `viewFor`. It never
enforces rules and never sees hidden information.** In practice:

- Every component's only input is a `PlayerView` from `@jackioh/shared`. A component that wants
  something the view does not carry is a finding against §10.8, not a reason to reach past it.
- Legality comes from the engine's `legalActions`, never from the client. `game/actions.ts`
  filters that array; it contains no cost check, no keyword check and no zone check. Anything
  whose `data-testid` is not in the returned `Highlight.legal` renders greyed out and fires
  nothing on click (a hand card the view gives a `playReason` shows that reason, R979000).
- `EngineState` is opaque (`game/engine.ts`). The client passes it back to the port and cannot
  read a field off it, which is how "never sees hidden information" is enforced by the compiler
  rather than by discipline. Under it is the WASM module's `GameState` JSON, which no component
  reads.
- Choices split two ways per SPEC §11 R81: zone, X, embiggen, Tribute and a card's declared
  targets and modes are built **inline into the `play` action**; everything decided during
  resolution is a `PendingChoice` answered with an `answer` action. A declared target the viewer
  may not read (an enemy face-down backrow card) is lit and clicked by the zone its back lies in,
  which the view's `hiddenTargets` names (R3777001), as a prompt option names it (R821000).
  `game/Prompt.tsx` renders both with the same pickers. A choice of `DISCOVER_OPTION_LIMIT` (6, R7962000) options or fewer that name no
  card draws each option as a choice card (`game/ChoiceCard.tsx`, #2646): art, its label and what it
  does, which is prompt chrome and no card, so it opens no inspect overlay and reaches no zone or log.
  A picker of five or six cards, and the other seat's backs for one, stands three to a row (`cardsPerRow`, `data-per-row`).
  A live card picker (`data-prompt-layout="cards"`) is its cards alone over the dimmed board (`data-bare`, #2738): no panel, title or count, and no `prompt-submit` when one tap answers.
  The other seat's is its backs (`game/OpponentChoice.tsx`, R2739000) when the view's `pending` carries `optionCount`: that many of the opponent's card backs, laid out as the bare picker over the waiting notice's lighter dim and in the middle of the screen at every width (a phone docks the chooser's picker to its bottom edge), with no words or control and "Your opponent is choosing…" as the dialog's name; without it, the notice. Online, the back the opponent's pointer or focus is on is outlined in their color, still (R2739001): an engine card picker but the mulligan sends its option's index as it changes and null as it leaves, folds or closes (`game/choiceHover.ts`, `net.ts`'s `choiceHover` frame), which the server relays to the opponent alone and drops when the count is not shown; a play's own picker, a replay's, hotseat and practice send none.
  A Choose one of lanes (`lane-<n>`, #2757) opens no list: one oblong a lane (`game/LanePick.tsx`), answered from its zones as R514's cells are.
  A choice of one board zone (a play's zone, a `cell` prompt, a declared zone target; R3864000) opens no list either: the zones glow, a tap, Enter or Space on one answers, and the modal is the hint, a play's Cancel and any option that names no cell.

The arena (`src/game/arena/`, R3348000, R3348001): a living playmat that is only ever the viewer's own, and that
no rule reads. `SandSurface.tsx` answers a press on any tile with a press-in and a ripple in its half's playmat
family and that family's sound, harder on a legal tile and with a haptic on touch, and never stops the press. Each
of the ten playmats keeps two corner props (`CornerProps.tsx`, drawn by `PropArt.tsx`): a tap sounds and moves
one, `CORNER_ESCALATE_TAPS` taps in a row give its payoff, each tap rolls `CORNER_RARE_CHANCE` from the client's
own random source (`arenaRandom`, never the game's RNG) and four mats hide a tap sequence. The layer takes a mat id
and nothing else: it imports nothing from `net/`, `wire/` or `replay/`, sends and logs nothing, and answers quietly
while the animation queue drains. A prop that would cover a tile, a hand, a seat, the controls or the log, or leave
the screen, is not drawn (`fit.ts`); a phone 840 high or more gives the field a strip of mat above and below its
lanes for them (`arena.css`), a shorter one has none to give. Every number is in `arena/config.ts`, and `arena.css` states the same times
(`arena/arenaCss.test.ts`).

The web fonts (`src/fonts.css`, imported first by `index.css`): Alegreya for display
(`--font-display`, which `--tavern-serif` names) and Inter for text (`--font-text`), both OFL,
variable over weight, self-hosted in `public/fonts` with their licenses, in four subsets a browser fetches
only for a letter it draws: Latin, `latin-ext`, `vietnamese` and `cyrillic` (R9598000; `src/fonts.test.ts` holds the ranges to
the Fontsource packages and to what an English or Chinese reader is shown). Each is
`font-display: swap` behind a metric-matched local fallback, so text measures the same before and
after a face lands, and `cards/fit.ts` refits every mounted box once `document.fonts` reports
`loadingdone`. A font file's name carries its version, since `/fonts/*` is cached for a year
(`public/_headers`, held by `net/cloudflare-config.test.ts`). Dependabot leaves the two packages alone; to take a new version, bump both in `package.json`, copy their files to `public/fonts` under the new version's name with their licenses, rename them wherever `git grep` finds the old name, and rerun `scripts/font-fallbacks.py`. A number that changes in place or stands in a column (the clock, a count, a price, a wallet, a bar, a rank, a stats table) takes `font-variant-numeric: tabular-nums`; headings and dialog and toast titles balance their lines and paragraphs wrap pretty (`index.css`, `text-wrap-style`); a card face takes neither, since `cards/fit.ts` measures its text (`src/typography.test.ts`).

The logo is `public/brand`: the mark (two fanned cards, a gold J), the wordmark beside it or under it,
the stacked logo and the mark alone each on the tavern's wood, and opaque app icons, as SVGs, which a screen shows (smaller, and sharp at any size). Their PNGs are in
the repository's `photos/logo`, which no build reads. `scripts/brand-logo.py` draws them all, outlining
the wordmark from the self-hosted Alegreya, so no SVG needs a font; run it by hand and commit what it
writes. The share image `public/og.png` is rebuilt by the repository's `scripts/og-image.mjs` (`node scripts/og-image.mjs`), by hand, and needs Chrome (`google-chrome` on `PATH`). The logo's shadows are stacked strokes, not SVG filters: WebKit draws whatever a filter touches
at 1x, so an `feDropShadow` blurred the whole mark on a phone (the wood variants' grain and glow, which
no screen shows, still use filters).

The colors are one palette (#2105): `src/palette.css`, imported by `index.css` after the fonts. A board stylesheet (`index.css`, `buttons.css`, and `src/game/`'s but the deck builder's and `table.css`) names a palette color, or `color-mix()`es one, and never states a color of its own. Meaning stays in tokens that name palette colors: `--you`, `--opponent`, `--legal`, `--selected` and `--radiant` in `index.css`, the glows in `game/highlights.css`. `src/palette.test.ts` checks this, and holds every other stylesheet to its count in `UNMIGRATED`. Its colours are the table's materials, none of them Tailwind's defaults (R5012000); the card art paints from its own palette, `SCENE_PALETTE` (`src/cards/art/scene.ts`), and an owned look (`cards/cosmetics.css`, `game/table.css`'s playmats, a card version's finish) keeps the colours it had.

The text is one type scale (#2107, #5013, R8857001): `src/typescale.css`, imported by `index.css` after the palette, twelve sizes from `--type-2xs` (10px, card faces only) to `--type-7xl` (120px, the landing's wordmark), six weights (`--weight-*`) and six letter spacings (`--tracking-*`), the page's body being `--type-lg` (16px) and the board's `--type-md` (14px, `.app-shell--wide`). Each but `--type-md` has an em form, `--type-<step>-em`, the step over 14px, for text that scales with its box (the board, a card), where `--type-md`'s is `inherit`. No stylesheet outside `src/cards/` names a step under 11px. Headings, dialog titles, the result's word, banners, and a card face's name and rules text are set in `--font-display`; numbers, controls and dense lists stay in `--font-text`. A label is in sentence case unless it is one of the small-caps labels `index.css` styles in one rule at one letter-spacing, or a card face's printed inscription: `src/typography.test.ts` holds each sheet to its count of capitalised selectors in `UPPERCASE` (at most 20 in all) and checks the display face. The faces are `fonts.css`'s four families: `--font-display`, `--font-text`, `--font-mono` and `--font-signature`, the self-hosted Dancing Script (OFL) a Mythic full art signs its card's name in (R2655003), and beside it the sets' signature hands, `--font-signature-<face>` (R2715002: Kaushan Script, Pinyon Script, Mr Dafoe, Nanum Brush Script, Sedgwick Ave Display and Permanent Marker, each self-hosted with its licence, `cards/signatureFaces.ts` naming which set or card signs in which). A stylesheet gives every `font-size` a step (a `clamp()` or `max()` may hold a viewport or container term beside one), every `font-family` a family or `inherit`, every `font-weight` and `letter-spacing` a token, and `font` only `inherit`; a sheet in `src/cards/` may also size text as a share of the card, down to a `--card-floor-*`. `src/typescale.test.ts` checks this, and keeps `src/game/`'s components from setting a size or a face inline.

The surfaces are one token scale (#2109, #5015): `src/surfaces.css`, imported by `index.css` after the type scale, names the corner scale (xs 2px, sm 4px, md 6px, lg 10px, nothing larger: tight corners for wood and brass), the pill (chips, badges and toggles), the round (coins, gems, avatars and dots) and the settings switch's track, then a card face's own cuts, kept as its frame art is cut, and the shapes the effects and the table's marks draw; then four neutral shadow depths and twenty-one stacking levels, each layer holding its level's current number so stacking order is unchanged. No stylesheet but `surfaces.css` writes a `border-radius` length: every one is `0`, `inherit` or `var(--radius-*)`, and the pill appears only in the rules `PILL_RULES` lists. A board stylesheet also gives every neutral `box-shadow` a shadow (glows and selection rings keep their own), every `z-index` a layer, and keeps a background gradient only where it means something: card faces, the main button's `--primary-face*` and the table. Everything else is flat. `src/surfaces.test.ts` checks this, and keeps `src/game/`'s components from setting a radius, a shadow, a layer or a gradient inline. Every other stylesheet, the menus' among them, is held to its count of raw shadows, layers and gradients in `UNTOKENED_SURFACES`: a sheet that moves values onto the tokens lowers its number, and none gains one (the dungeon's sheets state none).

The motion is one vocabulary (#2110): `src/motion.css`, imported by `index.css` after the surfaces, names four durations (`--motion-instant` 80ms, `--motion-fast` 150ms, `--motion-base` 250ms, `--motion-slow` 400ms) and five curves (`--ease-standard`, `--ease-out`, `--ease-in`, `--ease-in-out`, `--ease-overshoot`). A board stylesheet gives every transition and animation a curve (or `linear`, or `steps()`; a `@keyframes` stop spells a curve's value out) and every duration a token, keeping its `* var(--anim-scale)`. These keep their own times: BUILD's (the event table in `game/animations.css`, the `activated` and `turnEnded` rows), R701's wobbles, the table's tap marks, loops, staggers, holds, the clock's 200ms repaint, and any time a `var()` feeds in. `src/motion.test.ts` checks this and lists each sheet's own times in `KEEP`. Every other stylesheet, the menus' among them, is held to its count of raw durations and curves in `UNTOKENED_MOTION` on the same terms.

A settings option is drawn through `settings/SettingRow.tsx` (R9368000): its name is a button and its explanation folds under the row, so a new one passes its `explanation` there rather than writing a line of its own.

Low graphics (#5128, R5128000) is the settings panel's switch for a slow device, `lowGraphics` in `settings/store.ts`, which puts `data-low-graphics` on `<html>`. The effects run on `fx/settings.ts`'s `getFxSettings()`, which under it holds the intensity and Big moments at `off` (`LOW_GRAPHICS_FX`), so every reader of either (the effects layer, the auras, the arena, the showcase, `useArtMotion`, `useDepthMotion`, `cardMotion.ts`'s calm level) follows it with no check of its own; `getChosenFxSettings()` is what the player chose, which the panel's controls show (disabled while it holds them) and the account sync carries, and `useFxSettings` watches both stores. `game/Backdrop.tsx` draws no particles under it, `table.css` stills the chase tables' pads, `emotes/portrait.css` the portrait's idle, and `index.css` drops every `backdrop-filter`. Reduce motion stops all motion; Low graphics keeps the card motion that reads the game.

The spacing is one scale (#3225): `src/spacing.css`, imported by `index.css` after the motion, names eleven lengths, `--space-1` (2px) to `--space-11` (40px): 2px apart to 12px, where the board's own lengths sit, then 16, 20, 24, 32 and 40px. A board stylesheet gives every `gap`, `padding` and `margin` (and the `--gap` they read) a step, `0`, `auto`, or a `calc()`, `clamp()` or `max()` holding one, and may keep an `em` or `%` term (it scales with its box), a viewport or container term and `env()`, never a px or rem length of its own. A length that is no step is composed of steps (`calc(var(--space-9) + var(--space-2))`), and a negative one is a step times -1. `src/spacing.test.ts` checks this and holds every other stylesheet to its count of px and rem lengths in `UNMIGRATED`; a sheet that loses some lowers its number.

The breakpoints are one named set (#3227), `src/breakpoints.ts`'s `BREAKPOINT_PX`. Each is the widest (or tallest) window of the smaller layout: `(max-width: N)` holds up to N and the layout above starts at `(min-width: N+1)`. They are `phone` 600 px (a phone held upright), `narrow` 760 px (a small tablet upright), `medium` 899 px (a tablet upright), `tablet` 1024 px (the desktop starts at 1025) and, for height, `short` 500 px (a phone on its side). Touch is `(pointer: coarse)`. A sheet spells the number out (CSS reads no custom property in `@media`), and a script builds its query with `upTo()`, `over()` and `PHONE_SHEET_QUERY`. `src/breakpoints.test.ts` holds both, its `KEEP` listing each other value with its reason.

Every menu is one screen (R1581000): at every size of `MENU_SIZES` (`e2e/support/config.ts`, R3728000:
desktop 1440x900 and 1280x720, iPad 1180x820, 1366x1024, 820x1180 and 744x1133, phone 390x844) the page is
no taller or wider than the window, and what a menu holds past its room scrolls in its one region, never in the page, with its
top (Back, the gear, the title) staying put. A menu's root takes `one-screen` (`index.css`, which
makes the shell the window's height); its region takes `one-screen__body`; a box between the two
that must shrink (a tavern panel) takes `one-screen__frame`, and a wrapper that stacks its children
as the shell does takes `one-screen__stack`. Inside the menus' shell "the window's height" is
`--shell-screen-h` (`shell/menu-shell.css`): the window less the top inset and a phone's tab bar, read with
`100dvh` as its fallback by every one-screen menu's sheet. Under 501 px tall (a phone on its side) the page
scrolls as it did. The deck builder and the almanac do the same on a phone (`deckbuilder.css`,
`workshop.css`, `almanac.css`), as they already did on a desktop. No type shrinks to make it fit.
The tavern home alone may be two screens tall (#1576). e2e spec `46` visits every menu at every
size and fails when the page is taller or wider than its allowance; it runs daily, so
`src/shell/oneScreen.test.ts` fails a pull request whose tavern menu's root is not `one-screen`
with a `one-screen__body`, unless the file is listed there with its reason.

The button that moves a player on is never scrolled away (R1581000, R9712000): `shell/FinishRow.tsx` is a row that
stays at the foot of what scrolls while the rest scrolls behind it, on a Dungeon run's screens, its setup and the
Infinite Assault's screens. It must be the last child of the region, since a sticky box cannot leave its parent's,
and a refusal or a question it answers goes inside it. `e2e/cypress/component/finish-row.cy.tsx` measures it.

Every menu screen renders inside one shell (#3728, R3728000–R3728002, `shell/MenuShell.tsx`,
`https://github.com/Jlore-Studios/JackiOh/blob/420720e596f81407126e3df47373fcbf6bea4fa1/docs/polish/10-menus.md`): `main.tsx` wraps each route that `menuShellOn` says is a menu, every path but a
board's (`isBoardPath`; practice's is inside, its setup a menu, R7326001), the series screen and the dev screens. The shell draws the screen's column, then its
navigation, Home, Play, Collection, Shop and Friends, in one place on every menu: a rail with labels at 1025
px and wider, the same rail with icons alone from 601 to 1024 px, a tab bar at the foot of the window at 600
px and under (`menu-shell.css`, on `phone` and `tablet`), inside the safe-area insets. The room the
navigation takes is `--shell-start` (the rail's width) and `--shell-bottom` (a phone's tab bar and the bottom
inset), each 0px outside the shell; the lobby's sticky answers sit above the tab bar by it, and the toasts' one
stack (`toast/`, R7325000) by the bar's height. A board drawn on a menu
path (`game/boardShown.ts`) takes the navigation away and keeps the screen mounted. Friends is the friends
panel's button (`FriendsButton`'s `rail`), which opens the panel as the Dialog's drawer down the right edge,
and the top bar no longer draws it inside the shell. The shell hands the screens a status row
(`shell/context.ts`'s `useMenuShell`): the live game to go back to, else this tab's queue search with Cancel,
on `/play` too (R3729001), which BackLink draws as its last slot and Home under its corner. The shell also holds a
place in the settings account sync (R634, R8892000) through a reader of its own, keyed on the stored sign-in (`sessionKeyOf`),
since its `account` is not read again after a sign-in inside the page; `main.tsx`'s `App` times every setting change
made while no sync runs (`recordSettingsChanges`, `settings/accountSync.ts`). e2e spec `51` clicks through the
five destinations and closes the drawer each way at every size, and spec `38` runs axe over the shell.
The shell's column is the page's one `main` landmark, beside its `nav`; `main.tsx` draws a `main` around every
screen outside the shell, and no screen draws one of its own (R7363000, `src/a11y.test.ts`). A screen whose body
its title names (the Almanac, the patch notes) makes it a `section` labelled by `PAGE_TITLE_ID`.

On a phone every control takes a tap across `--hit-min` (44 px) each way (R2122000). Under
`(pointer: coarse), (max-width: 600px)`, `index.css` gives each button, link, `role="button"` and
`tabindex="0"` shorter than that a transparent `::before` centered on it; one as tall but narrower
takes its band in its own stylesheet, since a band over a tall control's box would take the taps of
what it holds. The rule has zero specificity, so a control's own `::before` or `position` wins: the
switch draws none, and a browsable pile's band is its `::after`. An input or a select draws no
`::before`, so a small one takes `min-height: var(--hit-min)` in its own stylesheet. A checkbox or a
radio is tapped through its labels. Neighbours nearer than that split the gap. e2e spec `47`
measures the board and every menu of `46` at 390x844.

A phone highlights nothing but the chat (#3260). `index.css` sets `-webkit-tap-highlight-color: transparent`
on `html` at every pointer, since only touch browsers draw a tap flash, and under `(pointer: coarse)` sets
`user-select: none` and `-webkit-touch-callout: none` there, so a narrow desktop window still selects text.
Fields (`input`, `textarea`, `contenteditable`) take `user-select: text` back, since iOS will not type into
or put a caret in one that cannot be selected. `.chat-panel` (`together/together.css`) restores all three,
so a message can be pressed, selected and copied. The two-step sign-in's key keeps its `user-select: all`,
since it has no copy button. No stylesheet sets the tap highlight back to `initial` outside `.chat-panel`
(inherited, it would bring the flash back on every child); `src/highlight.test.ts` checks it.

A tap leaves no hover look either (#8772). A phone browser keeps what was tapped matching `:hover` until the
next tap, so `hover-gate.ts`, a PostCSS plugin of the build and the component tests, moves every rule with a
positive `:hover` into `@media (hover: hover)`, splitting it off a selector list or an `:is()`. Write a plain
`:hover`. Its one exception is an art-first card's name (`.card-name-hover`), which a tap is how you read; a
look that shows information on a tap otherwise takes a state of its own, as the dungeon map's `data-open` does.
A tap also focuses, so a sheet that draws a `:focus` as its hover look resets it under `(hover: none)`, as
`routes/stats.css` does.

The top bar is one skin (#3189). BackLink's `.screen-nav` and the landing's `.landing-corner` draw their
Back or Account link, Friends, language button and settings gear with one rule, `routes/top-bar.css`,
worn by the class `top-bar-button` (`--round` for the icon buttons, a 44 px circle; `--text` for a word in
a pill). A new top-bar control adds that class and never a copy of the skin; the Jlore pill is drawn alike
in `economy/jlore-pill.css`. The nav carries the three brass colors itself (`auth/tavern.css`), since
the replays and the deck screens are not `.tavern`, and the tavern's bare-button size rule and buttons.css's
link-button skip `top-bar-button` through a `:where(:not())` that adds no weight. The board's control bar
(`placement="game"`) draws its own buttons.

The buttons are five roles (#3219), each one skin in `src/buttons.css`, imported by `index.css` after the
motion and drawn the same on every screen, in the tavern or not, on a menu or the board: `button-primary`
(the one way on, `--primary-face`'s gold; the result panel's first action takes it by its place),
`button-secondary` (on a `<button>` or an `<a>`), `button-danger` (`--danger`'s red, for the act that
cannot be taken back: Concede, Delete account, Leave game, Leave fight) `link-button` (a quiet text
action) and `button-plaque` (a way in a menu lists, white on charcoal, R9987001; `src/plaque/` lays it out, and
`plaque.test.tsx` holds the menus to 14 px at least). A `<button>` that names no role looks like the secondary. A control keeps only its own layout
(size, margin, place), and the tavern only sizes its buttons. A button that stays on and keeps its words
(the shop's 1, 5 and 10, the Daily puzzle's past day, Both boards, the Collection's Show Radiant) also
names `button-toggle`, which draws `aria-pressed="true"` as the `Segmented`'s chosen item (R9217000).
`src/buttons.test.ts` checks this: it draws
each role inside and outside `.tavern`, finds no other sheet restating a role's skin or that of a one-off
it replaced, and holds the button skins that remain no role's (the top bar's, card-like tiles, pressed
toggles) to each sheet's count in `UNROLED`.

The dialogs are one component (#3220, R3220000): `Dialog` in `src/game/Dialog.tsx`, drawn by
`src/game/dialog.css`. A caller gives it its `role` (`dialog` or `alertdialog`), its `h2` `title`, an
optional `description` (the panel's accessible description), `onClose`, its `actions` (each a label, a
role among `primary`, `secondary` and `danger`, an `onClick` and a testid), its `testid`, and optionally a
`className` that restyles the panel only, `data-*` attributes, a `header` above the title, `children`
under the line and a `footer` under the row. An `alertdialog` takes a `cancel` too, the safe choice, which
is its close and draws no ✕; a `dialog` draws a ✕ named "Close" at its top right (`dialog-close`). The row
runs in one order: the safe choice first, holding the focus, then the actions as given with a `danger` one
moved last, at the right; three answers put the first on a row of its own, and at 360 px and under the
row stacks in the same order. Its scrim is one color at `--z-dialog` (`surfaces.css`), and its keys are
`useModalKeys`'s (`together/modalKeys.ts`), whose third argument, the control to focus, also gives the
focus back to the opener on close unless the caller has moved it: Escape, Back (a layer) and a click on
the scrim close it (not one whose press began in the panel, a selection dragged out, R3221000), and Tab
stays inside. `ConfirmConcede`, `ConfirmLeaveMatch`, `PracticeLeave`,
`ConfirmLeaveFight` and `PracticeResult` draw through it; `PracticeResult` keeps its look through
`practice-result`, and its ✕, Escape, Back and a click outside view the board.

A `dialog` given `owed` is a pick that has to be made (R9260001, Battlegrounds' augment offer): it draws no ✕, and
Escape, Back and the scrim leave it open.

Since #3221 (R3221000) the menus' dialogs draw through it too: `SettingsPanel`, the friends panel
(`FriendsButton`), `ChatPanel`, `ChallengeDialog`, `TokenOffer`'s and the shop's chase question, the
account's delete question, `/stats`'s card breakdown, `DungeonStats`'s run details, the dungeon's Your run
panel (`RunPanel`), `FieldGuide`, `PatchNotes`'s card, `ItemPreview`, `CardCosmeticsView`, `LooksScreen`,
`DevButton`'s panel, `CommandMenu` and `TutorialResult`. A caller may also give it an `id`, its own
`closeTestid` and `closeLabel` for the ✕, a `scrimTestid`, `focus` (what takes the focus on open, else the first answer,
else the ✕), `panelRef`, a `title` with markup of its own, and answers that are `disabled` or `busy`
(`aria-busy`), the `cancel` disabled too while a request is out. `sheet` makes it a sheet: centred on a
wide screen, at the foot of an upright phone and down the right edge of a phone on its side (Settings,
Friends, Chat). `DialogClose` is the ✕ alone, for an overlay that keeps its own body: the inspect
overlay's `CardDetail` and its sheets (`InspectSheet`, `CardListSheet`, `FaceDownSheet`, the Stack's
`StackSheet`), `HeroInspect` and the pack scene take it. `useModalKeys` and `useModalOverlay` act on Escape and
Tab only while theirs is the top layer (`useBackLayer` returns whether it is, and opens its layer in a
layout effect, so an Escape read as soon as the overlay is drawn finds it on top), so a dialog opened over
another closes first. The inspect overlay, portalled after every dialog, draws at `--z-dialog` while it
is the top layer (`useTopBackLayer`, as state) and, under a layer opened after it (a result that ends the
game over a card's detail), carries `data-under` and comes down to `--z-toast`, under every dialog, so the
dialog seen is the one that takes the keys. `useModalKeys` leaves Escape to an open tooltip inside (R279, R2098000), and its
Tab skips a hidden panel and a control at `tabindex="-1"`. `src/dialogs.test.ts` holds the sources to
it: no `"Escape"` comparison outside the shared hooks and its named exceptions, no scrim outside
`dialog.css` that paints itself or takes a raw layer, one ✕ glyph, no button labelled a text Close, and
the inline confirms' safe choice first.

The top bar is also one layout (#3218, R3218000), the same sheet's. BackLink's slots run Back, the line
(`title`, then its children as the extras), a flexible spacer, then the end group: the page-level tools (`tools`, R7326000), the Jlore pill, Friends
(off the menus' shell alone, R3728000; the inbox's bell inside it), language, the gear, so Back is the leftmost control and the gear the
rightmost; inside the shell a fifth slot, the status row, takes a row of its own under the rest (R3728002). It is every
menu screen's one page header (R7326000, `data-testid="page-header"`): a screen the shell's navigation holds (Home, Play,
Collection, Shop, Play together, `SHELL_DESTINATIONS`) draws no Back, so its title starts the bar, and inside the shell every
screen's bar starts `--space-6` down its column (`menu-shell.css`). On a phone (600 px, the touch
rule's) the line takes a row under Back and the end group; with no Back it keeps the first row where its whole title fits and otherwise wraps whole under the end group, the end group's gaps close to `--space-4`, and under 360 px Back and Home's Account are their glyph alone in a `--hit-min` circle, the word their hidden name (R7326000, R7362000). Only `routes/top-bar.css` places those controls:
a screen passes its title and extras to BackLink and never wraps the bar in a flex header or sets a margin on
a bar control, and the replay player's Back is BackLink's too (`onPress`, `testId`). e2e spec `46` measures it.

A menu names itself with one `PageTitle` (#3223, R3223000): its only `h1`, in `--font-display` at `--type-3xl`
(`routes/PageTitle.tsx`, `routes/page-title.css`). A menu passes its name as BackLink's `title`, so it sits in the bar's
title slot, and never draws an `h1` of its own (`routes/page-title.test.ts` counts them); the two prompts that
replace a menu and have no bar (the username's and the consent's) draw a `PageTitle` in their panel. The brand is
`Wordmark` (`routes/Wordmark.tsx`), not a heading. A section inside a screen is an `h2` of class `section-heading`
from the same sheet. No other sheet sets a font-size on an `h1`. A board names itself with one hidden `h1`, `Game`'s
`heading` (R7363001), unless its route draws its own (practice, the fights).

Every screen works by keyboard and screen reader (#7363). A sheet that takes the outline off a focused control
draws a ring of its own (R7363004, `src/a11y.test.ts`). On a board, `game/focusKeeper.ts` (R7363002) keeps a
keyboard player's focus off the page: when the control it is on leaves, it goes back into the place it passed
through (`data-focus-home`: the hand), else to End turn's housing, a group named by whose turn it is; a pointer's
focus is left alone. The mulligan, and a play begun from the keyboard, take the focus as they open (R7363003).
e2e spec `62` holds all of this with no server.

The dungeon map's node icons are drawn SVGs (`dungeon/map/NodeIcon.tsx`): single color in `currentColor` on a
24-unit grid, colored by `data-kind` in `dungeon/map/run.css` from the palette. No system emoji appears
anywhere under `dungeon/`, held by `dungeon/noEmoji.test.ts`; add a node kind's glyph there, never a
character. A node's button is its badge and nothing more, so a tap never reaches the node beside it
(#8946): its captions and tip hang outside it and take no pointer events. `MapGraph.tsx` has two column
pitches, a narrow one for a phone, whose captions are a badge wide with the full name in the tip, and a
wide one from `over("narrow")`; `e2e/cypress/component/dungeon-map.cy.tsx` measures both in a browser.

A menu panel waiting on a read draws a skeleton, `skeleton/Skeleton.tsx` (R2115000), in one of five
shapes: a card `grid`, list `rows`, `table` rows, a generic `panel` or a top-bar `control`'s pill, each a fixed number of blocks
and never a count from the read. The `control` is Home's Account while the account loads (R7482000): one pill, no mark,
as wide as its word, which it holds unseen, and sized by `routes/top-bar.css` as the text pill it stands for. The sentence it printed stays as a visually hidden `role="status"`
line with the same testid, and the blocks are `aria-hidden`. The blocks shimmer only under
`data-motion="full"` (the OS's preference and the settings panel's both stop it) and sit inside a
root that clips them, so the one-screen rule holds. Over them the blocks' layer draws the JackiOh
mark, still, in a dark halo (`skeleton.css`), but in a shell panel, which the logo heads. `main.tsx`'s `Loading` takes `skeleton` for the
same drawing. A route that waits before it can draw its screen draws that screen's own frame around the
skeleton, not a plain page: `/decks` does so through `game/deckbuilder/WorkshopFrame.tsx`, which the loaded
workshop draws too, so the bar (Back, the title, the gear) and the background stay put and only the body changes
when the read lands (R3228000). Still text: the deck builder's win-rate line and the chat's and the replays' "show
more" buttons (content or a button is already there), the practice start screen's shuffle and the
boards' "Joining …" panels, and, each for its reason:

- A button's or field's own busy word ("Checking…" and "Starting…" on a button, "Show older games" and "Show
  earlier messages" while they load, the username field's inline "Checking…"): a label or a field's status,
  not a wait for a panel.
- The deck history popover's "Loading…" and "No versions kept yet": the popover sizes itself to its words,
  which a full-width skeleton or empty state would stretch.
- One line inside a panel that already has content: the account's "No finished matches yet" and "No season
  best yet" (the figures above say it), the leaderboard's "No Jlorious players yet this season" (one section
  among the tiers, whose height spec 46 measures), the stats' "No … yet" sub-lines, the trio editor's slot
  "No cards yet." and the chat's "No messages yet" row.
- An option's text: "No other decks yet" and "No friends to invite yet".
- A card face's "No pieces yet", and the accessibility statement's and the activation page's sentences, which are
  prose of the page and not a panel's empty.

A wait shows only once it outlasts a moment (R2108000): `SKELETON_DELAY_MS` (300 ms) passes before
the skeleton's blocks or the shell's waiting panel appears, and a fast read never flashes either.
`useShownAfterDelay` sets `data-shown` on the skeleton and, through `shown`, on `ShellPanel`. It is
a timer because Reduce motion zeroes CSS delays. The blocks are brass. Every `ShellPanel` (a wait, a
refusal, the 404) is headed by the stacked logo, the `h1` whose name is the site's, on the tavern's
wood (`auth/tavern.css`); both are drawn only once the panel shows, so a short wait flashes no wood. An empty menu panel draws
`empty/EmptyState.tsx`: the tankard, the words with the old testid, and an optional `action` (`to`
for a link, `onPress` for a button). The ruling lists what stays text.
A menu panel whose read failed draws `failed/LoadFailed.tsx` (R7364000): a spilled tankard, a headline
that names what didn't load in a player's words (`what`), a line saying why by `failure.reason` (`readFailureOf`
in `net/gate.ts` sorts a cause into `offline`, `busy`, `signedOut` or `server`), a quieter line with the status
and the server's words, and Try again, which counts a 429's wait and, on a 401, asks the gate to read the account
again first. Its edge is solid lacquer where the empty state's is dashed brass. `testId` sits on the words and
`retryTestId` on Try again, so a screen keeps the testids its failure line had; `compact` fits a panel inside a
panel, `alert` marks a failure after the player's own act, and `children` add a screen's own actions. The client
never shows its own "the server answered N" (`net/api.ts`' `bodylessMessage`): the status alone goes on the quiet
line. `test/failed.ts`' `expectLoadFailed` holds a screen's test to the shape.

A lazy part drawn over a screen has a boundary of its own, `failed/PanelErrorBoundary.tsx` (#9582), so a failed
download takes the part alone: the Friends drawer's dialog says "Your friends didn't load." with Try again, and
the menu or match under it stays. Try again calls the chunk's `load()` before the remount, since `lazy()` keeps its
rejection; on an outdated build the dialog offers Reload instead, never over a board (R9582000). `lazy-parts.test.ts`
fails on a `<Suspense>`, `lazy()` part or `routeChunk` `Screen` with no boundary above it in its file, unless a row
of its table says why it is safe.

The 404 is a small game (R3119000, #3119). `main.tsx`'s `NotFound` keeps its words, its `not-found` and
`not-found-home` testids and its shell panel, and adds `notfound/NotFoundPlay.tsx`, a lazy chunk off the first load (#6061): `GlitchPath`
names the path in
Glitch's glyphs (`cards/glitch.ts`), seeded by the path, settling one character at a time while the element's text
stays the path; `NotFoundPlay` draws the lost card `notfound/lost.ts` picks by a hash of the path, which says its
voice line through the audio engine when tapped, beside three face-down `CardBack`s that turn over into
`ChoiceCard`s for Play, Practice and the Almanac (a tap turns one over and the next follows it; a mouse over it or
keyboard focus turns it first). Under Reduce motion all lie dealt, face up and settled. The page Cloudflare serves
for a path nothing routes, `404.html`, is the client itself (R3127000, #3127): `static-pages.ts` `notFoundHtml`
writes it from the built `index.html` (entry script, `noindex`, the 404 title, no canonical link), so the client
starts and draws that `NotFound` with the real path. Its body, which shows with no script and until the client
replaces `#root`, is a fallback in the app's look (`shellTestid.notFoundStatic`: the tavern board, the stacked logo,
the button home) whose hand is three placeholder `CardFace` Spells, Error 4, Not 0 and Found 4, that deal in, fan out,
turn over from the brand's card back and float in CSS alone (`notfound/hand.css` `.nf-hand`, which `main.tsx` imports so the entry stylesheet carries it, #6256; still under Reduce
motion). `handCardHtml` writes their markup from the art builders `CardArt` calls, and `static-pages.test.ts` holds it
to `CardFace`'s own render. No `public/404.html` ships beside it.

A menu opens on its last answer (R2125000): `net/readCache.ts` keeps, in tab memory only, the last answer of each
menu `GET`, keyed by path (query included) and account (the token's `sub`, so a renewal keeps it). The kept
reads are `keptPaths` in `net/api.ts` (collection, cosmetics, quests, packs, wallet, tracks, tokens, cosmetic
packs, decks, leaderboard), `cardStatsPath(options)` for one statistics filter's table (public) and
`FRIENDS_PATH` and `SHARED_REPLAYS_PATH` in `net/social.ts`. A screen starts its state from `cachedRead` (never an effect's dependency),
reads again and takes the new answer; a read that fails behind a kept answer keeps it and says nothing, so a
skeleton and an error show on a first visit only. A write's answer folds into its entry (`buyPack`, `openPack`,
`openAllPacks` (its last opening's), `openCosmeticPack`, `buyChase`, both token redemptions, the decks' and trios'
save, delete, sync (each item that landed) and import, a friend accepted or removed; a friend removed or blocked
also takes their replays out of the shared list), so a revisit never shows
the old value first. `clearSession` empties the cache and the
first answer kept for another account does too; a reload starts empty. Never kept: a match's, a series',
a duos room's, a watch's or a replay's reads and anything that is not a `GET` (`getFriends({ keep: false })`
for the watch and the replay share). `/decks` opens the workshop on the kept decks and reopens it, under a new
`key`, when the decks that land differ, since its store is made once.

A kept answer carries the time its read finished (R3206000): one younger than `READ_CACHE_FRESH_MS`
(`net/readCache.ts`, 45 s) is *fresh*, and `keptGet` returns it and sends no read behind it. The gate skips its
`/api/auth/me` read the same way (`freshRead`, for an active account that owes nothing; the renewal timer and the
401 path are as they were), and the wallet pill reads through `getWallet`, so a navigation inside the window sends
nothing. An older answer is drawn and read again as above. The leaderboard's is never fresh (R9581000):
`getLeaderboard` keeps each ladder's answer and ends its freshness, so every visit draws it and reads again, since
the server's page is already up to its own window old. A fold of a write's answer keeps the age it found,
`expireRead` ends freshness and keeps the value (a quest falling due), and a gate or a poll that only finished a
read keeps it with `keepRead`, which is no write. `apiRequest` shares a `GET` of one path and token while it is out
(one fetch, on its own controller that the last caller to abort aborts); a write is never shared. `writeEpoch`
counts every request with an `Idempotency-Key` that settles (a spend, a puzzle try, R9529000, or a daily seek, R9566000) and every `rememberRead`, fold, `forgetRead` and
`clearReadCache`: a read asked after it moved never joins an earlier one, and one that finished after it moved is
not kept. A write that changes a kept read without carrying it drops it (`forgetRead`; `forgetPaidReads` for a
game's paid result, which `announceWallet()` with no balance calls; it also has the mounted ownership providers read the owned cosmetics again, `forgetOwnedCosmetics`, R4780000), and a dev tool's success empties the cache.

A move between two menus cross-fades (R2117000): `net/navigate.ts`'s `showMove` runs it inside `document.startViewTransition`, the render flushed with `flushSync`. A move into or out of a board's route (`isBoardPath`), off a board on screen, within one screen, under Reduce motion (`settings/motion.ts`) or without the API is drawn at once; a move the leave guard holds (R1754000) waits for it.

A tab left open across a deploy loads the next build on its next menu move (R4605000): the build writes `dist/version.json` naming its entry script, the tab checks it when it wakes (at most once per `UPDATE_CHECK_MIN_MS`), and with an update waiting the move is a full page load to the target instead — the cross-fade above is skipped and the tab-memory read cache starts empty, one extra read per screen once. Never over a board: moves stay in place until it is gone. A screen that still fails on a stale chunk reloads once by itself, bounded by a `sessionStorage` key per entry, and so does a puzzle of a catalog version the build does not carry (R9308000): both ask `claimUpdateReload` (`net/update.ts`). So does the practice host when its worker never loads (R9589000): it holds its requests while the deployed version is read, and a stopped screen of practice or of a fight offers Reload beside Try again.

An `<a>` to a screen of the app (`href={paths.…}` or an address starting with `/`) carries `onClick={followInApp(…)}` (`routes/nav.tsx`), which moves in place and leaves a modified or middle click to the browser, or opens a new tab (`target="_blank"`); a bare one reloads the site, emptying the read cache and reloading the engine. `src/in-app-links.test.ts` holds it, with the links that load the page on purpose (`FULL_LOADS`) and why.

**Back closes the top overlay** (R2127000): `net/backLayers.ts` keeps the open sheets and dialogs as layers, newest on top, through `useBackLayer`, which `useModalOverlay` (`cards/inspect/store.ts`), `useModalKeys` (`together/modalKeys.ts`; `Dialog` in `game/Dialog.tsx`, the board's confirms, the practice result and, since #3221 (R3221000), `SettingsPanel`, `ChatPanel`, the Collection's `CardCosmeticsView`, `/stats`'s card breakdown and the menus' other dialogs, through it) and, through `BackLayer` mounted with their panels, the match's `Marketplace`, the deck builder's `DeckHistory`, `DeckCosmeticsPicker` and `PortraitPicker`, the home screen's `QuestsBookmark` and `NewsBookmark`, the match's `ModifierList` and the hero's `EmoteMenu` and `MuteMenu` (not drawn `inline` in hero inspect, which owns them) call with their own close. Where the browser has `CloseWatcher` the top layer holds one, and Escape is left to the layers' own keys; elsewhere the first layer pushes one history entry copying the address, spent when a layer closes another way, never piled up and stepped back off on Forward. `navigate.ts`'s `onPop` asks `popBackLayer` before the leave guard and the view transition, and its `go` lets `moveOverBackEntry` move over the entry. A prompt, a play being built and the mulligan are no layers, so Back leaves the screen over them as before.

**The command menu** (R2118000): Ctrl+K (⌘K) opens a modal menu on every menu screen —
`routes/CommandMenu.tsx` (the shortcut and the dialog, `commandMenuTestid` and
`commandEntryTestid`), `routes/commandEntries.ts` (the actions, the pages and the Almanac's
cards, Battlegrounds' aside, each a `navigate` move) and `routes/command-menu.css` (no animation). It is never
mounted on a board route, nor over a board sharing a menu's path, which `game/boardShown.ts`
marks; New deck goes through `newDeckPath` (`net/navigate.ts`), which the workshop makes and
opens, and a card opens its inspect detail at its own address, `/almanac/<id>` (`?card=` for a card with no page, R9231000). Presentation only (rule 7).

**Shortcut hints** (R2126000): the shortcuts the client has, shown and never added.
`shortcuts/shortcuts.ts` (no React) names each once in `SHORTCUTS` and writes it: `shortcutText`
(⌘⇧Z on an Apple device, Ctrl+Shift+Z elsewhere, by user agent), `ariaKeyshortcuts`
("Control+Z Meta+Z") and `shortcutTitle` (a tooltip's "Undo (Ctrl+Z)"), with `touchOnly` and
`subscribeTouchOnly` for `TOUCH_ONLY_QUERY`. `shortcuts/Kbd.tsx` draws them: `useShortcutHints`,
`Kbd` (one keycap) and `ShortcutHint` (a sentence around some, `t("Press {keys} to inspect")`).
They show in the hover preview of a card (`keyHint` on `useInspectTrigger`, "Press I to inspect"; the key inspects the
hovered card through the preview's own key handler, or `onKeyInspect`, R8685000),
in the Undo, Redo and replay step and turn buttons' tooltips and in the command menu (Enter on the
selected entry, a legend of its keys); the site footer names none (R5373000). A touch-only device
(`(hover: none) and (pointer: coarse)`) shows no hint, though `aria-keyshortcuts` stays. A widget's
own keys (Enter, Space, Escape in a dialog) are unhinted, and no hint adds a key:
`shortcuts/shortcuts.test.tsx`'s `BOARD_KEY_HANDLERS` freezes the key handlers of the board's sources,
so a new one fails it (there is no End-turn key). Presentation only (rule 7).

**Card depth** (R3344000, R3344001): a face that is Epic or rarer, or prints full art, draws its picture as four stacked planes
by the roles its painter tags its layers with (`cards/art/pictures.ts` `PLANE_OF_ROLE`: the background far, the props
in the middle, the subject near, what lies over it, its light and its motes nearest), and tilts toward the pointer up to
`CARD_TILT_MAX_DEG`, the planes shifting by their depth (`CARD_DEPTH_STEP_PX`) under a glare that lies opposite the tilt
(`cards/depth.ts`, `cards/tilt.ts`, `cards/depth.css`). A Legendary or Mythic face in the viewer's own hand and in inspect
lets its subject break the window's top edge. A delivered art file (no layers), a Starship in play and a Legacy card (one
picture), a restyled picture and Immersive, Out of frame and Extended art (layers of their own) stay as they were, and the
Reduce motion setting, the system's and the fx intensity off draw the flat picture with its foil still. `CardFace`'s `tilt`
says where a face listens: `"host"` its parent (a card in hand, on the board, in the Collection), `"window"` the whole
window's pointer (the hover preview, which takes none; the pointer is read against the box of the card the preview is
anchored to, `tiltAnchor`), `"drag"` that and a touch drag on the face (inspect, where the
sheet's own swipe does not start on it); the card views also tilt with the phone's orientation once "Tilt with my phone" is
on (`deviceTilt`, a device-only card setting; iOS asks leave once, inside the switch's tap). One face tilts at a time and
none while the animation queue drains (`useTiltHold`, `game/Game.tsx`). The face's rotation is the one 3D thing: `.cf` is
an isolated group, which draws what it holds flat, so the planes move by `translate`. Presentation only (rule 7).

**Dioramas** (R3350000): a Mythic's normal picture, and a token printed Mythic's, draws a diorama of its own in place of the
planes, one file per card in `cards/art/dioramas/<set>/` (`DIORAMA`: five to eight slices, back to front, each a pick of
the painter's still picture's pieces, `dioramas/pieces.ts`, at a depth and in a plane, some bent, two or more on a loop
written for the card). Each slice is a picture of its own (`dioramaSliceUri`, from the card's id and face alone); the face
draws the farthest in its window and the rest as `.cf-plane[data-slice]`s over it (`data-diorama`), their loops running
only in a motion slot (`data-diorama-motion`); at an animated level, and on the board, each slice also moves its pieces as
the card's moving picture does (its roles' layers, the particles in the nearest), so the level keeps its motion. It turns up to `DIORAMA_TURN_MAX_DEG` in inspect, the hover preview and the
Collection (`CardFace`'s `turn`), `CARD_TILT_MAX_DEG` in hand, and never breaks the frame; a board Mythic stacks every slice
in its window while it moves (`CardArt`'s `diorama` "all"), in place of the live layers, its window swelling on a hover and
its slices over the farthest swinging on an attack (`artLive.css`); the full-screen view draws the slices, scaled as it turns
as little as keeps the screen covered (`fullscreenCoverScale`), and the takeover flies through them (`fx/takeover.ts`,
`fx-takeover-fly`). Alt art, a restyle and every flat face draw none. `dioramas.test.ts` lists any
Mythic without one (`PENDING`, empty) and holds every slice to its picture's colours, no text and `ART_DETAIL_MAX_BYTES`.

**Layer memory on a phone** (R4493000, R4493001): every DOM effect part is a GPU layer held at the device's full density,
and a phone's browser kills the tab past its memory. So on a phone (the window's narrower side under `FX_MOBILE_WIDTH`) a
takeover's stage merges its slices or planes into `FX_PHONE_STAGE_LAYERS` pictures (`fx/layers.ts`'s `mergeStage`). No
effect element covers more than `FX_LAYER_MAX_SCREENS` at its largest scale. On a phone, or a device with
`navigator.deviceMemory` of `FX_LOW_DEVICE_MEMORY_GB` or less, the director keeps what its mounted and coming DOM cues hold
within `FX_PHONE_LAYER_BUDGET_MB` (`budgetTakeover`, from `layers.ts`'s tables). It mounts a takeover in the fullest form
that fits: merged, then without its art, then without its stage, and at the least its dark and its sweep. No other cue is
reduced. `fx/layerBudget.test.ts` estimates every DOM cue kind from `fx.css` (`src/test/layerEstimate.ts`) and holds the
tables to it per pull request; `e2e/cypress/component/fx-phone-layers.cy.tsx` measures the phone scenes at 3x daily.

**Win pieces** (R7053000, R7053001): every card whose effect wins the game (or makes its controller lose) has a piece of
its own in `fx/wins/`, its key in `winCards.json` (catalog id to key), its shape and colors in `WIN_PIECES` and its
planner in `WIN_PLANNERS`, no two alike. When `gameOver` names the card (`wonBy`), `winClaim` (first in `Game.tsx`'s claim
chain) holds the `gameOver` entry for the piece as a beat of its own (`ownBeat`, outside `SET_PIECES_PER_ACTION`) and
`WIN_LAND_MS` more, `planWin` (in `planFx`) draws it, and the result overlay shows when the queue settles after it. Big
moments "short" shortens it; "off", Reduce motion and the effects off hold nothing, so the overlay shows at once. The
tools' acceptance test fails when a card script's code can win and its id is not in `winCards.json`.

## Three flows at the table

None of them is a rule (CLAUDE.md rule 7): each reads the view, takes its moves from `legal`, and
sends intent. The testids are `contract.ts`'s `testid`, and e2e reads the same strings.

**The mulligan is both seats' at once** (SPEC §2.1, R265–R268). Each seat answers its own, in
either order; an answer is sealed until the other is in, and the hand does not change until then.
The view says so: a seat that still owes sees its own `pending` mulligan, one that has answered sees
`pending: { forYou: false, pendingFor }`, and `view.mulligan = { youReady, opponentReady, kept? }` is
present for exactly that window.

- The picker (`Prompt.tsx`) keeps its testids (`prompt-modal` with `data-prompt-kind="mulligan"`,
  `prompt-option-<id>`, `prompt-submit`); its confirm reads "Ready". Under the cards,
  `mulligan-opponent-status` (`data-ready="true|false"`) says "Your opponent is choosing…" or holds
  `mulligan-opponent-ready`, "Your opponent is ready".
- After Ready, until the game starts: `mulligan-waiting`, "Your opponent is choosing…", with the
  hand and each card stamped Keep or Redraw from `kept` (`mulligan-waiting-card-<id>`,
  `data-verdict`; `data-returning` counts the cards going back). It has no `data-prompt-kind`, so no
  picker helper takes it for a question.
- Practice: the AI owes its mulligan from the first snapshot and answers it after
  `promptAnswerMs` (controller.ts), never after the human; the human's Ready goes out whenever it is
  pressed, queued behind an AI step already in flight.
- Hotseat: the device follows the view's `pending.pendingFor`, so after one seat's Ready it goes to
  the seat that still owes one, whichever answered first (p2 may answer first after a manual
  hand-over). Turn 1 is then handed over with the button, as every turn is.
- Online, the window has one clock (R268): the server reports its deadline as the frame's
  `promptDeadline` and as each seat's `clockMs`, and `Clock.tsx` (with `mulligan` set by the match
  route for exactly the window) shows it on both sides, the seat that is ready included, as
  `data-kind="mulligan"` over `MULLIGAN_CLOCK_MS`, with no turn clock.

**Concede asks first** (`ConfirmConcede.tsx`, drawn through `Dialog.tsx` and mounted by `Game.tsx`, so every mode has it). The
`concede` control opens `concede-dialog`, a modal `alertdialog` "Concede this game?"; only
`concede-confirm` ("Concede") sends `{ type: "concede" }`. `concede-cancel` ("Keep playing") has the
focus on open and is what Escape, Back and a click outside do; Tab stays in the dialog, and the focus goes
back to the control when it closes. A hotseat hand-over or the game's end drops the question. A dungeon fight passes its own `concedeBody` saying the run ends (R2972000).

**One press is sent once** (R3060000). `Game.tsx`'s `dispatch` remembers the last `endTurn`, `answer` or
`mulligan` it sent and the view it was sent against, and drops an equal body against the same view, so a
double click on End turn, a double tap on a one-tap choice or a double press of the mulligan's Ready is one
intent (after a card that gave an extra turn the second End turn was legal and ended the extra turn unseen).
A new view or an `error` that gains text releases it; the error line clearing does not. Everything else, the
board click and drag paths included, goes straight to `onAction`. Hotseat's views are new objects on every
render, so it never blocks.

**Card motion** (#3347). Cards move like cards, all client-side presentation keyed on public events and the
player's own input (CLAUDE.md rule 7); the engine sends nothing new. A card played from the hand flies on an
arc to its tile (the effects layer's stand-in, `fx/stage.ts`), starting where a drag let go
(`game/drag/landing.ts` `dropPointOfTestid`) and turned toward the tile (`--fx-rot`), inside the play row's own
time. A played Unit charges first (`game/unitCharge.ts`, R10183000): the card swells and lights up for
`UNIT_CHARGE_MS` (`game/damageFeel.ts`) while its picture comes out of the frame, then flies the same arc and lands
on the slam beat; Large and heavier tiers wash dust into the neighboring lanes. The charge is one length for every
Unit, shrinks with the effects speed and the burst budget, and stays off under reduced motion and with the effects
off. A deck riffles once per action, after its last `shuffledIn` or `traded` (`game/animations.ts`
`riffleEntries`, `RIFFLE_MS`, drawn by `Board.tsx`'s `pile-riffle` leaves); a mulligan's returned cards fly from
their hand into it. The opening hand (a game whose first view is in the mulligan phase, `game/opening.ts`) is
dealt a card at a time from the deck, `DEAL_STAGGER_MS` apart, the opponent's as backs; a tap ends it and goes
on to what it was on. The fan springs where it reflows on `translate` (`game/handSpring.ts`,
`--ease-overshoot`), and a timer ends a spring still in flight `HAND_SPRING_GRACE_MS` past its own end, since a
browser that draws no frame never moves a transition (#8546), and the hand wears `data-springing` until every card
stands at its place, which clips its sides (`overflow-x: clip`), so a card a spring left out never widens the page
(#8662); a hovered card parts its neighbours. A dragged card's ghost leans with the pointer's
speed up to `DRAG_TILT_MAX_DEG` and settles flat, the tile under it lifts (`data-drag-over`), and a card let go
over nothing springs back to the hand (`game/drag/tilt.ts`). Pick-up, drag-over, drop, return, deal and riffle
each have a soft sound (`audio/sfx.ts`), and lifting a card buzzes a phone (`haptics/`). Speed scales it all
(R201); `game/cardMotion.ts` gives the level: reduced motion is `still` (every move snaps to its end, no flight, no
deal), effects off is `calm` (the sounds stay, the flourishes go), the rest `full`. `Game.tsx` writes it as
`data-card-motion` and board.css reads it.

**A drawn card is shown large** (R10185000, #10185). Your own draw crosses from the deck to the hand as a card,
turning face up and grown large enough to read, right of the field (centered above the hand on a phone held upright),
`DRAW_REVEAL_OUT_MS` out, `DRAW_REVEAL_HOLD_MS` held and `DRAW_REVEAL_HOME_MS` home at speed 1. `game/drawReveal.ts`
marks the `drawn` entries the queue plans (never an opponent's, a burn, a cast on draw or a mulligan's replacements,
and none below `full` card motion), the `flight` motif then flies no card back, and `game/DrawReveal.tsx` draws the
card from the entry's `start` signal. It answers nothing, so the entry stays 250 ms and the board stays live under it;
the card's hand slot is unseen (`data-draw-reveal`) until it lands, and a press, or the pointer or focus on that
slot, ends it at once (no key does, R2126000). Several
draws fan out, `DRAW_REVEAL_FAN_SHARE` of a card apart.

**The board's other moments** (R10186000, #10186; `docs/moments/README.md` has the table against Hearthstone's).
The opponent's own play stays held up `SHOWCASE_LINGER_MS` past `SHOWCASE_HOLD_MS`: for that time the showcase drops
`data-showcase`, so the AI and the coach go on, and the next play takes its place at once. A phone, a cast, a Trap and
anything below full card motion keep to the hold. `waveEntries` (`game/animations.ts`) plays `WAVE_MIN` or more copies
one source summons in a row as the first landing and one entry (`wave`) for the rest: they land on one beat
(`slamFor`) with one shake, one thud and no second line. A win's scrim (`.result-scrim`) takes the board's color with a
`backdrop-filter`, never a `filter` on `.game` or `.board`, which would re-anchor their fixed children, and its panel
shows the viewer's own portrait.

**A chain of effects reads as its cause, then its effects** (R8519000–R8519004). `Game.tsx` hands the runner each new event's cause
(`view.causes`), and `game/causes.ts` works out from them which card each entry answers, how deep it nests and how long its beat holds;
the runner (`game/animations.ts`) plays the beats as entries of their own, with no events, so whatever listens to it must accept one.
`game/CauseMarks.tsx` outlines the cause and its targets, `showcase/CardShowcase.tsx` holds up a cause the board has no place for, and
`fx/motifs/causeLink.ts` draws the links, which alone go with the effects off or under reduced motion. The constants are in `causes.ts`, and
`game/legibility.rules.test.ts` holds the plan of the recorded streams to its three legibility rules on every pull request (#8520, `e2e/README.md`).

**The board keeps up with a chain** (R10440000, R10440001). `game/trail.ts` rebuilds the boards of `view.trail` from the view
back; `Game.tsx` hands them to the runner with the batch, and `showSteps` (`game/animations.ts`) gives each entry the board to
show as it ends, which `onShow` puts in `shown`. A board on the way asks nothing and `legal` stays held back until `shown` is
`view`, and a Jlore Jlards one holds no `premoves`. `Game.tsx` keeps two lists of played entries: `popping`, whose numbers stay
up, and `ahead`, what the shown board does not hold yet; beside them `turn`, the last turn event played, which the banner reads.

**A match just paired may still be starting** (R9575000). A 4403 or 4404 before `/match/<id>` has shown a view reads the
account, and while it still names the match `game/net.ts` opens the socket again on its backoff, `MATCH_JOIN_RETRIES`
times at most, still "Joining the match…"; `match-refused` shows once it does not.

**Back in a live online match asks first** (R2479000). While `/match/<id>` shows a view with no result on a socket neither voided nor refused, `routes/match.tsx` holds the leave guard (`useLeaveGuard`, `net/navigate.ts`): every way off opens `ConfirmLeaveMatch.tsx`'s `leave-match-dialog`, naming `DISCONNECT_GRACE_SECONDS`. `leave-match-stay` has the focus and is what Escape, Back and a click outside do; `leave-match-leave` makes the held move. A result or leaving the route releases the guard. The co-op board asks too (R2973000, §13.8): DuosRoute.tsx holds the same guard while its view is live, and its line names the teammate playing on and the AI taking the seat after DISCONNECT_GRACE_SECONDS. So do a Puzzle Rush and a Rush battle until the player's own run or the battle is over (R9110000, §17.12): `puzzles/RushScreen.tsx` and `BattleScreen.tsx` hold the guard, and `LeaveQuestion` (`puzzles/LeaveQuestion.tsx`) draws `rush-leave-dialog`.

**A phone's screen stays on while there is something to lose** (R9562000). `useScreenAwake(on)` (`game/screenAwake.ts`)
holds one screen wake lock while `on` and the page is visible, asks again when the page shows, and says nothing where the
browser has no lock or refuses one. It is called by a live 1v1 or co-op board on the tab that holds the seat
(`routes/match.tsx`, `duos/DuosRoute.tsx`), by `App` (`main.tsx`) while the tab remembers a queue, on every screen, by
`/play` for a queue blocked storage kept it from remembering, and by a Puzzle Rush, a Rush battle and its queue
(`puzzles/`). `screenAwake.test.tsx` holds the list, so practice, daily games, replays and watching never ask.

**A draw offer is a question with two answers** (SPEC §2.5, R36, R269). Only the active player
offers, and `view.drawOffer = { by }` stands on both seats until the offer is answered or lapses at
the end of the offerer's turn. `DrawOffer.tsx` draws one element, `draw-toast` (the element the
animation table's `drawOffered` and `drawAnswered` rows play on), inside an always-present
`aria-live` region across the top of the screen:

- the offerer: `draw-offer-status`, "Draw offered — waiting for reply";
- the other seat: `draw-offer` (a `region`, not a modal), "Your opponent offers a draw", with
  `draw-accept` and `draw-decline`, live exactly when `legal` lists the matching `answerDraw` (the
  engine withholds it while a prompt is open) and sending that listed body;
- afterwards, `draw-outcome` with `data-outcome`: "You declined the draw" / "Your opponent declined
  the draw" for the rest of that turn, "Draw accepted" (the result reads "Game drawn by
  agreement."), and "The draw offer expired" through the turn after an unanswered offer lapsed.
- the offerer, after a decline: while `view.drawOfferBlockedTurns` is set (the viewer's own block, R36, never the opponent's), the `offer-draw` control reads "Draw blocked (N)", with "Offer draw blocked (N of your turns left)" as its tooltip; it is dark because `legal` lists no `offerDraw`, never because of the count.
- Sound (`audio/cues.ts`): the answering seat hears an urgent notify (a doorbell, `urgent: true`);
  the offerer hears `cancel` on a decline, and an acceptance is sounded by the `gameOver` that
  follows. That is online: in hotseat the offer and the answer each hand the device over, and a
  hand-over plays nothing (SPEC §10.11), so there the notice itself is the whole of it.
- Hotseat: an offer from the seat holding the device hands it to the other seat to answer, and the
  answer hands it back to the player whose turn it is (`hotseat.ts`). Only the offer moves it: if
  the players pass the device back unanswered with the seat switch, the offerer plays on and the
  offer lapses with the turn (R269). Practice and a dungeon fight draw no Offer draw
  control (their `Game`'s `showOfferDraw={false}`, SPEC §9.9, R188; practice.css hides it on every other
  `.practice-table` board); an offer made anyway is declined at once and reads as declined.

## Patch v0.2.0 at the table

**Activate** (SPEC §6.2, R384, R510, R1751000). A card whose view lists `activations` (the engine gives
them to its controller's own view of a card acting on the field) wears one control on the card itself
(`ActivateControl.tsx`), however many abilities it lists: a lightning glyph and a badge with the uses
left this turn ("∞" for Activate ♾️; on a card listing several, the sum of its usable abilities'), the
ability's words (its `{key}`s filled from the card's `params`) as tooltip and accessible name. A fused card's
definition declares no numbers, so its words, the picker's too, fill from the ingredient that prints the ability
(`printedOn`, R5049000): the card's `params` for a key its `tuning` moved, else the ingredient's printed number.
It is `activate-<instanceId>` with its badge `activate-uses-<instanceId>`; each ability counts its own uses and
cooldown (R1751000). It is
live exactly when `legal` lists that card's `activate`; otherwise it is greyed and its tooltip gives the
view's `reason`, and a press shows that reason in the board's reason line and sends nothing (R3768000). A press reports `{ on: "activate" }`, and `actions.ts` builds the activation exactly as a
play's choices are built: one listed body is sent at once, except on a card listing several abilities,
which asks which first (the `ability` need, a Discover of choice cards in `Prompt.tsx` showing each
ability's words and uses left, even when only one is legal) and leaves the card's other abilities usable
the same turn; the rest wait for a target clicked on the board (or dragged to from the
control, or from a card of yours that has nothing to attack and one ability), a Tribute, or a mode
in the inline picker. Heroic Power is built the same way: `power` (the first power) and
`power-<instanceId>` (any further one) report the power's activation: the `activate` naming the
power the card rolled, which is all `legal` lists for it since R752 (an old `activatePower` still
matches). The control flashes (`data-flash="activated"`, a static ring under
reduced motion) while the `activated` row plays on its card.

**A play's payments** (B5 E5, E11, E19). Plays that differ by `discards` (Classic #89's targeting
cost) ask for them after the target, in the `hand` picker; plays that differ by `plague` (Classic
#74) ask how many Plague Counters pay, in a `number` picker of chips with "Pay in mana only" first. A
Tribute and its zone are narrowed together as whole candidates (R391), so a Tribute onto its own
zone is picked by clicking the unit or its zone.

**The Trade** (SPEC §6.1, §10.10, R1838000). A hand card of the viewer's that `legal` lists a `trade`
for, or whose view carries a `tradeReason`, gets the Duos pass control's bar when pointed at
(`TradeControl.tsx` over `cardBar.ts`, which `duos/CardActions.tsx` shares): `trade-bar` holding
`trade-<instanceId>`, "Trade" with the Trades left from the view's `trades`. It is live
exactly when `legal` lists that `trade` and sends that body; otherwise it is greyed (`aria-disabled`, focusable) with the engine's
reason as its tooltip and accessible description, and a press shows it in the board's reason line and sends
nothing (R3768000). On a Duos board the button rides the card bar beside the pass control, and
Game's own bar is off (`tradeBar={false}`).

**Plays from the graveyard** (B5 E11). While `legal` lists a `play` for a card in the viewer's
graveyard, that pile glows and its sheet (`cards/inspect/CardList.tsx`) puts "Play"
(`pile-play-<instanceId>`) under the card; it reports `{ on: "graveyard" }`, closes the sheet, and the
play is built as a hand card's.

**Credits** (issue #1840, R1840005). `Hero.tsx` draws each seat's `marketCredits` from the view alone,
as a pill in the hero's badge row beside the Jade Counter's (`market-credits-<side>`, on both seats),
and nothing while the view carries none; a count of 0 still shows. A Resource is a hand card since
#2250 (R2250000), so the hand draws it and there is no Resource tray. A Resource's face prints
`Credits: <min>–<max>` under its text, its face's `resource` prices (the face model's `creditsLine`, jackioh-shared, R2521009),
and so does Spice, tagged Resource, which pays Credits as one does, with the engine's range for it (R5524000).

**Hero counters** (#4251). The oval keeps one badge on each corner — health lower right, Armor lower
left (both `emotes.css`), the Jade Counter top left and the Credits top right — so no two overlap.
Luck (R987), Burn and Toxic (R3540000) and Woozy (R3548000) ride the hero's tray instead
(`HeroTray.tsx`'s `hero-counters-<side>`), as labelled chips with their names beside their counts
(`hero-luck`, `hero-burn`, `hero-toxic`, `hero-woozy`, each keeping its `data-*` attribute),
outside the tray's overflow allowance: every counter reads at once however many effects the seat
carries, and a counter rising from 0 never moves the plate. Holding a hero (or Shift+F10 on it)
lists every counter above 0 with its name and number in the inspect view (`HeroInspect.tsx`). #4270: where
the tray has only its plate's width (the opponent's on a phone held upright, where it hangs below the
seat's pills, and both seats' on a phone on its side, where each hangs above its plate) its counters show
their counts alone, each name staying in its chip's title and label and in that inspect list.

**The Marketplace** (issue #1853, R1853003). Once the view carries `marketplace`, `Marketplace.tsx` puts
a toggle (`marketplace-button`) in the board's control bar (the pill at the bottom left where the board has
its sidebar; #2645) that opens its panel (`marketplace-panel`), upward from the bar's top edge: the viewer's
Credits, the turn the offering re-rolls on, and each lot on its face with the price and the copies left
the view gives and its "Buy" (`market-buy-<offer>`), live exactly when `legal` lists its `marketBuy` and
sending that body; otherwise it is greyed (`aria-disabled`, so a touch press reaches it), its tooltip the
engine's `reason`, and a press shows that reason in a line above it (`market-reason-<offer>`, nothing when
the view gives none), over its own lot so no other moves (#9906), and sends nothing (R3768000); the line
goes with the next view or when the shop closes. There is no "Sell": a
Resource or Spice pays its Credits as it is played or discarded, and shows its quote in braces in the hand
while the Marketplace is open (R3047004, R4410000).

**The match menu** (#2645, R7329000). On every layout ⋯ (`match-menu`) is drawn, and its menu
(`match-menu-panel`, `game/MatchMenu.tsx`) holds Offer draw, the route's `controlExtras` (practice's New
game and Menu, a fight's Menu) and Concede, last and `button-danger`, each a full-width 44px row with its
whole label, so nothing that ends the game sits beside End turn. It decides nothing, so Concede still only
asks (`ConfirmConcede`) and Offer draw keeps its words, ⋯ wearing a dot while a declined offer blocks it.
A press on a row, ⋯, Escape and Back close the menu, and the menu and the shop are never open together.
On a phone (`game/phoneBar.ts`, board.css's two phone layouts) the control bar keeps to one row: End
turn, the Marketplace toggle while the view carries a marketplace, the log toggle, ⋯ and the gear, with
Friends a row of the menu. Where the controls have a column (a desktop's sidebar, a tablet's rail) they
read: the turn plate (Turn N, whose turn and the route's `turnNote`, practice's "The AI is thinking…"), the
route's `matchStatus`, End turn, then one row of icon buttons of one size, ⋯, the mute, Friends and the
gear; ⋯'s menu opens down over the log on a desktop. Wherever the plate shows (`TURN_PLATE_QUERY`,
`useTurnPlate`), End turn reads its action in every state, sunk and disabled until it can be pressed
(R7329001); on a phone held upright it still reads "Opponent's turn", "Mulligan" and "Game over".

**Board notices** (#3868). In-game transient notices (`action-error`, `attack-reason`, `lethal-hint`, `DrawOfferNotice`, match-gone / read-only, practice-unearned) render in an overlay layer (`.board-notices`) positioned over the field (`.field`) near the viewer's side, rather than in normal flow in the control rail. Showing, stacking or clearing notices alters zero board dimensions or flow across desktop, phone portrait and phone landscape viewports. The layer container has `pointer-events: none` so clicks pass through to cards underneath, while interactive buttons and links retain `pointer-events: auto`.

**The phone board's top strip and field badges** (#2932). Only on a phone held upright (`@media
(max-width: 600px)`, `usePhonePortrait` in `game/phoneBar.ts`); wide screens and a phone held sideways
are unchanged. A route that has a rail (a match's, a replay's, a watch's: `← Back` and the compact rank
line) passes `phoneRailTop` to `Game`, which then draws the rail as its own first child
(`board-rail--top`, `data-rail-top` on `.game`) beside the turn banner's pill, in the row the pill already
took, instead of in the control bar: the rank line is one line (its words and the crests' pip rows are
hidden visually, the crests and the names carrying it), and the control bar keeps only End turn, the log,
⋯ and the gear. The Duos board keeps its own bar, and an upright phone's replay passes `transportBelow` instead (R9625000, below). A field card keeps a card shape (width over height
between `--field-ratio-min` 0.72 and `--field-ratio-max` 0.86) and grows by height; the seats are one
fixed, thinner size (`--hero-h`, `--tray-chip-h` and `--tray-channel`), and that height is the field's.
A face-up field card's Activate control and keyword marks leave its face for `game/FieldBadges.tsx`, a
stack standing in the top-left inner corner of the card's own zone (#3257) as a sibling of the card, as
the switch is, so DEF's rotation never turns it. It never leaves the zone, so no mark reads as a
neighbour's and a press on a neighbour's ⟳ is never this unit's Activate, and it stays above the card's
name plate (`max-height`): the marks that do not fit fold into the face's `+N`, which `FieldBadges.tsx`
measures. It may cover the card's art and its cost, and the cost gem is hidden while it does; it never
covers the name, the attack or the health, nor the zone's own switch (⟳, top-right). A DEF card is
turned a quarter, which puts its name, attack and health in a strip down its left, under that corner, so
over a DEF card the stack starts at the same corner and stops above the turned card's box: the same
control, the named marks that fit in the band above it and a `+N` for the rest (`FieldBadges.tsx`
measures again when a card's position changes). The Activate control is never dropped, and nor is the
`+N` while the unit has a mark to draw (#3315), so a DEF unit's keywords never vanish with no sign.
Where the band above the turned card is shorter than they are (about 4px at 390x664, 18 to 28px at the
other phones) they overlap the turned card's top-left, its attack gem and the start of its name, by the
difference. The control's tap band (up to
44px) reaches down from the control only, never out of the zone; the marks let a tap through. An empty
zone's placeholder (`.zone::before`) is sized to the box a field card takes there less a 2px inset, so
the unit's picture (#3341: its art runs up to the frame) and the backrow's outline keep a card's shape.

**A short phone held upright** (#4427) keeps the same layout. Measured in Cypress's Chrome, the upright board
needs no scrolling down to a window 491px tall with nothing above it and 537px tall with the top strip's rail,
and End turn stays on the screen down to 484px and 530px (in the practice frame, which hides what overflows,
down to 484px). So End turn and the whole hand stay on the screen of an iPhone SE in Safari (375x548), a
320x568 phone and a 360x560 Android in Chrome, with every field row at its 44px floor or above;
`e2e/cypress/component/board-layout.cy.tsx` holds those three sizes (its `#2876` and `#4427` rows). The Duos
board, the only one that draws its rail in the control bar on an upright phone, budgets its cards in
`duos.css` and is not measured here. A phone shorter than these would need a peek of the hand, as a phone on
its side has.

**Hand hints** (#2267). The viewer's own hand cards can wear a row of small pips top-left,
under the cost gem. `game/HandHints.tsx` draws the row as a child of each card's root
(`Card.tsx` `hintRow`); `game/handHints.css` styles it. The hints are one list, `HAND_HINTS`
in `game/handHints.ts`. Each is `{ id, icon, applies(card, view, face) }`, reads only the
`CardView`, the part of the view `HintView` names (the viewer's `trades`; `Hand.tsx` hands it
one object while they are one, #3609) and the card's face the way `Card.tsx` reads it, and returns null
or `{ n?, dimmed?, label }`, its label through `t()`.
No row when no hint applies. No pointer event. Never on the opponent's backs, the revealed
hand, the board or the menus. Adding a hint is one entry plus its icon (`cards/icons.tsx`).
The list ships the Tradable hint (#2269): a small swap-mark pip on each of the viewer's own
hand cards with the Tradable keyword, dimmed once the turn's Trade is spent. It also ships
`tribute` (#2268, R2268000): the Tributes a play of the card asks now, the view's `tribute`,
which the engine sets on the viewer's own hand cards only and never at 0.

**Card redraws** (#3609). A card is drawn again only when what it draws changes. A view arrives as
fresh JSON (the wasm module's `viewFor`, a socket frame), so `Game` shares the cards a view holds
unchanged with the view before it (`game/shareView.ts`: the two seats and the viewer's `trades`,
never `events`, which the animations and the sound director match by identity, and nothing across a
change of viewer), and `Card`'s `sameCardProps` and `useLiveFace` then see the same card object. A
selection or a hover builds a new `Highlight` for every card, so `sameCardProps` counts only a
card's own slice of it (`game/cardHighlight.ts`: its testids, its Activate controls, the hovered
attack where it is the target or the attacker); a new read of the highlight in a card's tree is
counted there too. The drag ghost memoises its face (`useLiveFace`), and the pointer's position stays
in the drag layer's own state and the aim's hover only changes when the target does, so a pointer in
motion draws no card. `game/Game.render.test.tsx` pins each, through `<Game>`.

## Commands

```
pnpm --dir apps/web dev            # vite dev server on :5173
pnpm --dir apps/web build          # production build, from .env.production
pnpm --dir apps/web build:staging  # staging's: the same build with .env.staging's values over it
pnpm --dir apps/web build:e2e      # the build e2e drives: development mode, so window.__jackioh stays
pnpm --dir apps/web typecheck      # tsc -p apps/web/tsconfig.json
pnpm --dir apps/web test           # vitest (jsdom)
```

`dev`, `build`, `build:staging`, `build:e2e` and `test` first run `scripts/build-wasm.sh` (their `pre`
scripts), which needs the Rust toolchain `rust-toolchain.toml` pins; `typecheck` reads the module's
generated `.d.ts`, so run one of them (or the script) once first.

`src/perf/` owns the busy-board frame probe's numbers and statistics (issue #3605):
`frameBudgets.ts` names every budget and duration (CLAUDE.md rule 9), `frameStats.ts` the pure
summarize-and-judge the e2e spec shares. The probe itself runs as e2e spec 50
(`pnpm --dir e2e probe:frames`): idle frames, combat frames, and (#8397) the input phase, each move's wait
from its dispatch to the frame after it. Each budget is `budgetByRecipe` of the three runs `FRAME_PROBE_RUNS`
records (five times the worst, rounded up to two significant figures), and `frameStats.test.ts` fails a budget
that is not, so a budget moves only with three new runs written beside it.
`layerBudgets.ts` names how many animations one looping effect may run, a portrait, a keyword treatment and a
mark's aura each (issue #5391, R5391000); `perf/layerBudgets.test.tsx` holds each to it.

Both deployed builds are `production` mode, so neither serves the dev-only routes; `build:staging`
puts `.env.staging` in the build's environment (`node --env-file`), where Vite never overwrites a
variable. Cloudflare serves `dist/` (wrangler.jsonc): `public/_redirects` routes the screens,
each public one to a page of its own that `static-pages.ts` writes (`PUBLIC_PAGES`), one with
nothing to index to the build's `noindex` page (`NOINDEX_FILE`, R9229000), and one `robots.txt`
blocks to its `signed-in` page (`SIGNED_IN_FILE`), the home page's head with nothing to see, so only
`/` answers with the home page's HTML. That HTML's `#root` (`index.html`) is the client's own first
frame, the menu shell's frame and the three doors, and a change to what the landing route draws there
is made in it too (R9506000). Each public page whose screen reads in Chinese has a twin
under `/zh-cn` (`net/navigate.ts` `CHINESE_TWINS`, R9232000), written by the same `static-pages.ts`
from `zh-CN.json` and the Chinese card tables; a twin needs a rule in `_redirects`, and every sentence
its page prints needs a dictionary entry, or the build stops. `public/_headers` sends the security headers, and the build
fills its CSP's `connect-src` with its
own hosts (`static-pages.ts` `connectSources`): `'self'`, its sign-in service (`VITE_AMPLIFY_BACKEND_URL` when it names one, R9324005, else
`VITE_SUPABASE_URL`) and `wss://` on its own host, since the server shares the site's origin. Beyond those the CSP lets in only Google
Identity Services, Google's own sign-in button on `/login` (R2983000): its script
(`https://accounts.google.com/gsi/client`) and, under `https://accounts.google.com/gsi/`, its frames,
styles and requests (`connect-src` names it beside the sign-in service). `scripts/check-production-bundle.mjs`
(`--staging` for staging's) refuses a bundle that would deploy without its settings or that CSP, or
that holds what only a development build carries: a Cypress handle on `window` (`__jackioh…`) or an e2e
storage key (`jackioh.e2e.…`, the fixtures' session among them, R632).

The tests share their support in `src/test/`: `setup.ts` patches jsdom's gaps (`matchMedia`,
`scrollTo` and a `PointerEvent` that keeps `pointerType`) and has the engine load on a test file's first call
to it (#9033), so a test cannot use `wasmLoaded()` to prove the module is absent (asking loads it), and a test
close to its time limit calls it at the top of its file rather than raise the limit;
`lazyTableList.ts` lists every lazily loaded table (the Chinese card tables, the scene tables, the cosmetic
offers and the sound-effect recipes). In vitest, `lazyTablePlugin.ts` installs one when a test file imports
its reader; `lazyTables.ts` holds `installLazyTablesForTests`, which installs them all for the component specs'
support (`e2e/support/component.tsx`) to await before any spec loads. A table the client starts loading lazily
gets an entry in the list, an installer in `tables/` and a line in `lazyTables.ts`, and `lazyTables.test.ts`
fails when one path lacks it (#5437);
`fixtures.ts` holds the fixture `PlayerView`s; `stubServer.ts` the stubbed `fetch`, `must` and sign-in;
`fakeIndexedDb.ts` an IndexedDB whose transactions run one after another;
`settle.ts` the one wait for the page to settle, whose depth (`ticks`, `macrotasks`) and fake-timer
mode (`advance`, `runAllTimers`) are named options; `history.ts` the browser's Back and Forward
(`pressBack`, `pressForward`), which need real timers; `seedSearch.ts` `seedWhere`, which finds a
test's seed at run time instead of pinning one a card change re-deals (#2569); and `board.tsx` `withCatalog` and `renderBoard`,
the board mounted inside the shipped catalog. `src/test/helpers.test.ts` fails any test file that
defines its own `settle`, `withCatalog`, `renderBoard` or `ensurePointerEvent` (#2215).

What a first visit downloads is held to a gzip limit, and to what must stay out of it, by `net/first-load.test.ts` (#3499).
Half of it reads the built client in `dist/`, as `net/check-assets.test.ts` does, through `src/test/builtClient.ts`: with no
build here those tests skip, and `pnpm --dir apps/web build:e2e` makes one. In CI `web (client build)` runs both files on the
client it builds, where a missing build fails them; a test that needs the build imports that helper and joins them there
(`src/test/builtClient.test.ts`).

`scripts/github-releases.ts` prints every shipped version's GitHub release as JSON (`src/patches/github.ts`:
the Patch notes page as Markdown, a pre-release while only staging has the version), which
`.github/workflows/releases.yml` publishes. It loads the WebAssembly module from `src/wasm/pkg` (a card's
words are diffed by the face model, #3161), so run `sh scripts/build-wasm.sh` first, as the workflow does
(#3601); `src/patches/github.test.ts` runs it in a process of its own. To read the newest one's notes:
`pnpm --dir apps/web exec tsx scripts/github-releases.ts | jq -r '.releases[-1].body'`.

The dev hotseat route is `/dev/hotseat?seed=42&a=first20&b=first20`. It runs `reduce` in the
browser and exposes `window.__jackioh = { state, dispatch, seed, … }` whenever
`import.meta.env.MODE !== "production"`, which is what the Cypress specs drive (BUILD M5-T3).

`/dev/puzzle` (`routes/dev/puzzle.tsx`, development only, as `/dev/hotseat`) plays a puzzle pasted or loaded as JSON
on the practice worker's machine (R8355000–R8355002, SPEC §17.7): the normal board with End turn reading Submit and
the automatic turn end pinned off (R8352001), Undo and Reset, and the judge's verdict once it is over. It holds no game of its own, only a practice controller.

`/dev/fx` (`routes/dev/fx.tsx`, development only, as `/dev/hotseat`) is the card-animation gallery
(R2784000, `https://github.com/Jlore-Studios/JackiOh/blob/cefa23e20e843ca685cb4bf4b9cce979b3aa0046/docs/polish/9-card-animations.md`): over the fixture board it plays any drawn motif
(`fx/motifs/`) in any flavor's palette or sub-look (#2792) at any gallery scale, and every entry of its set's
effects table (`fx/cards/<set>.json5`, #2793, #2796, #2798, #2799, R2794000) other than `none` (`galleryPlayOf`): a cast,
a cry, a card recipe or Flourish (over its fixture, `RECIPE_FIXTURES` in `fx/motifs/gallery.ts`), a set piece or an aura
plays as the card's play, a death, trigger or activate motif from its hook's `hookResolving` marker (R2797000), a Field
card's aura stands in the first backrow zone, and a marquee Unit's entrance plays as it lands. It also lists every card
whose entry is its signature by set (R3332000), each played over the board its entrance reads (Felinor Fiender's over
three Felinors, R3332001), a signature Unit standing in its entrance's zone wearing its tile aura (Classic+'s, R3399001);
Stinkyscape part two's 23 (R3407000) each play on their module's own fixture (`fx/cards/stinkyscape/`), a hook's marker
naming the card it plays. It calls no engine.

To look at the client rather than test it (a layout, a card face, the phone view, a board mid-game),
an agent drives a headless browser with `sh scripts/browse.sh` (#811): Microsoft's Playwright CLI,
installed on first use into `.cache/` and named in no manifest, so no one else pays for it.
`.claude/skills/ui-walkthrough/SKILL.md` is the walkthrough: serving the client, the routes, setting a
board up through `window.__jackioh`, waiting for animations, the viewports and the screenshots. It is
for work on what a player sees, and nothing else.

Replays (SPEC §9.3, §9.9, R768, R768000) open from three places: `/replays` (`routes/replays.tsx`) lists
the practice games kept on the device and, signed in, the account's online games a page at a time, a tavern menu like the others with Open replay JSON a button in its page header and each game a card whose answers wrap under its words (R7362001; an account
that owes the age check or the terms meets the consent screen there first, R970000; closing a replay returns
to the list where it was left, here and on Shared with me, `shell/useKeptScroll.ts`, R768000;
`?match=<id>`, which the account's Watch the replay leads to, opens that online game once the list holds it,
and closing it leaves plain `/replays`, R9056000); the
practice result dialog and an online match's result panel offer "Watch the replay" (step 0) and "Share the
last turn" (the last step, its turn's GIF already being made). A practice result reads the kept game from
the worker's final snapshot (`replay`) and asks its pages through the practice controller's queue; a
match result loads its first page to learn the replay's length (`OpenedReplay`, `openOnlineMatchReplay`).
**The player on a phone held upright** (R9625000, `usePhonePortrait`). `ReplayPlayer` passes `Game` `transportBelow`:
the board's control bar is its first row (Back, "Replays", log, ⋯, gear), no End turn is drawn and the result chip
lies over the foot of the field. The toolbar (`.replay-transport`, `replay/replay.css`) stands under `Game`, outside
the keyed board, so a jump moves nothing. Share as GIF, the modifiers, the automated line and the route's `actions`
are ⋯'s rows (`data-menu-keep-open` for those that open in place), and the GIF panel is a sheet above the
transport (`ShareGifSheet`). The co-op replay's toolbar wears the same rows above its board.
`e2e/cypress/component/replay-phone.cy.tsx` measures it at 390x844, 393x660 and 320x568.
Each source answers `portraits()` (R3976000: an online one from its pages, a practice one from its summary, an
opened file from the file), which the board draws read-only (`Game`'s `portraits`, no emote menu) and the GIF
draws too; a source with none draws the default.
The GIF code still loads on demand, never in the main bundle.
Each `/replays` row that can be watched also offers "Download JSON" (R1141000): every step's view through the
row's own source, the row's facts and the build's catalog version, no account named, made in memory and saved
to the browser's downloads, for a bug report. The file is packed (`replay/pack.ts`, R5124000): the first step whole and
each later one as its change from the one before, gzipped by the browser's CompressionStream into
`.json.gz`, about a fiftieth to a hundredth of the plain JSON; a browser without CompressionStream saves plain
`.json`, and Open replay JSON opens either.
Every mode's end-of-game result offers one **Main menu** button after its own ways on (R4742000, issue #4742):
`game/MainMenuButton.tsx` draws it for the result panels and screens (the online match's result, the dungeon run-over
screen and fights, the Infinite Assault fight, the daily game's result, the co-op result), and `mainMenuAction` is the same label as a
`DialogAction` for the two Dialog results (practice's and a lesson's). The button decides nothing: each result's
`onClick` is where it leaves for (a fight's is its board Menu's handler, so Assault's still reports the fight
first; Duos' comes from `DuosChrome.onMenu`, and `/dev/duos` hangs none). Practice's Menu, its leave
question's Save and leave and both Dialog results leave for `playSoloPath()` (`/play#solo`): `PlayHub` reads
that fragment once on arrival, scrolls its Solo group into view and focuses the Practice card.
A finished co-op game's result panel offers "Watch the replay" too (§13.9): `duos/DuosReplay.tsx` reads
`GET /api/duos/matches/:matchId/replay` once and steps the seat's `DuosView`s on `DuosBoard`'s replay mode,
with the player's controls, a round standing for a turn; it is never in `/replays`.
The panel takes the focus on its first way on as it comes in; its "View the board" folds it to a "Result" button on the board's rail (`duos-result-reopen`) that opens it again, the replay door and the XP reveal with it (#1755).
A loaded co-op replay offers "Download JSON" too (R1242000, `duos/download.ts`): the seat's views as one file, packed as the 1v1 file is, made in the page, which `/replays` opens again from its Open replay JSON.

```
src/replay/
  source.ts       ReplaySource (a total and pages of steps), `memoryReplaySource` over verified steps, ReplayFailure
                  and the sentence each reason shows
  sources.ts      the two sources: the practice worker's `replay` requests, the server's replay routes (each page
                  through `withSession`, so a replay left open outlives its token, R194)
  steps.ts        the pages fetched so far, by step; load, prefetch, and the turn moves' search; a clip's ends
  ReplayPlayer.tsx  Game on a step's view with no legal action (`replay`), the seat's own open prompt read-only and folded (`replayPrompt`, R2211000), the controls in its rail slot;
                  `start` and `shareOnOpen` for a result screen's two buttons (R768000)
  ReplayToolbar.tsx  the controls both replays share (#2025): step and turn buttons, Play, the scrubber (the board
                  moves when it is let go), the readout and an actions slot; `replayTestid`, `isTyping`
  OpenedReplay.tsx  a source loaded first (a finished match's first page), then the player; `ReplayLoadStatus`, the
                  loading or failure both loaded replays show (this one and the co-op replay)
  ShareGif.tsx    "Share as GIF" (#513, R513000): the clip, the shape, progress, cancel, Share or Download
  download.ts     "Download JSON" (#1141, R1141000): every step of a source and the row's facts as one file, and
                  `readReplayJsonFile`, then `replayStepsOf`, opens one again (#1160);
                  the download both it and the GIF's share.ts hand a file to
  pack.ts         a replay file's packing, the co-op file's too: each step as its JSON change from the one before
                  (`diff`, `apply`), gzipped through CompressionStream, and read back under the byte and step caps
  gif/            what it loads on demand, never in the main bundle: plan.ts (a clip's views to frames, a pure
                  function on a fixed frame clock), raster.ts and raster.worker.ts (the frames drawn on an
                  OffscreenCanvas, in a worker where it can), encoder.ts (GIF bytes by hand), share.ts, export.ts
  config.ts replay.css
```

## Decks, the lobby and the series

The screens an account uses between games (SPEC §9.4, §9.5, R250–R264, R330–R341). None of them
decides a rule: every verdict they show comes from `@jackioh/validator` (the Rust validator through
WASM), the module the server runs at queue, and the server's refusal, when it comes, is shown in its own words (rule 7).

```
routes/decks.tsx        /decks: loads GET /api/decks and the collection, hands them and the shipped catalog to the workshop; Back leads to the Collection's Decks tab (R1579000, R3734000), and `?deck=<id>` opens that deck (R3734000);
                        takes the gate's account and reads none of its own (R3207003)
game/deckbuilder/       the deck workshop: up to ten named decks and five trios (R250, R252), the pool
                        browser (CardBrowser.tsx, which the Card Almanac renders read-only too, R630, its
                        grid mounting only the rows of its 700 cards near the view, poolWindow.ts, #2334),
                        the trio editor that marks every card two of its decks share (R251),
                        deck codes (deckCode.ts, R255), trio codes (trioCode.ts, built on deckCode.ts's
                        parts, R339) with Copy trio code in the trio editor and Import trio
                        (TrioImportPanel.tsx, R340), Duplicate on each deck's row and in its editor (a
                        new deck with its cards, portrait and picks, named "<name> (copy)", #2096), and
                        autosave with a local mirror of unsaved edits (sync.ts, R256): one POST
                        /api/decks/sync a pass of at most `DECK_SYNC_ITEMS_MAX` items, decks, then trios,
                        then trio and deck deletions, each item judged alone (R3212001), a deck or trio
                        new at its limit waiting for the pass after the deletion that makes its room, since
                        the server saves before it deletes (R9415000), and every pass
                        with `keepalive`, as every settings save, so one out as the page closes gets
                        through (R9031000, `net/api.ts`'s `KEEPALIVE_BODY_MAX_BYTES`); a trio import is
                        one POST /api/trios/import, never the autosave (R341); the open deck's History
                        popover in the editor's head (DeckHistory.tsx, R2100000): the versions the server
                        kept, newest first, each with its date and the cards in and out since the one
                        before (deckHistory.ts), and Restore on all but the newest, one POST that the
                        server keeps as a new version, never the autosave; unsaved edits go first, and a
                        deck whose edit has not landed restores nothing;
                        Undo and Redo of the open deck's edits, each one step sent as any edit (history.ts, #2099);
                        a deck holding a card the newest patch changed wears a badge listing them until saved
                        under it (DeckPatchBadge.tsx, R2097000);
                        a pool card is dragged into the deck by pointer events, so a finger works (DeckDrag.tsx,
                        R3734001: a touch lifts it on a move across, `touch-action: pan-y` leaving a move down to
                        the pool's scroll), and the rail, the pool and the deck sit side by side from 601 px
                        (workshop.css; R3956000: the pool and the deck beside each other from 601 px, the sidebar
                        232 px up to 760 px), taking turns only at 600 px and under
routes/play.tsx         /play, the Play hub (R1578000, R3729000): one screen that does not scroll, whose one
                        region (`.play-body`) holds `PlayHub`'s three groups of cards, Online, With friends
                        and Solo, with Replays and Friends under them; the words, times and
                        needs of every card are `routes/playModes.ts`'s catalog (`playCards`, `GAME_MINUTES`).
                        For a visitor with no account (`token` null) a Sign in and the Solo cards, and no read
                        at all. An Online card opens `QueuePanel` (one dialog: the rank of the mode's ladder,
                        R661, R2778000, the deck or trio choice with the validator's verdict as UX, the
                        server's refusal, and Find a match; Best of 1, Conquest, All Random, R257, R330), on
                        the last mode and deck used; the Private lobby card opens the private lobby's panels
                        (`lobby/LobbyPanel.tsx`, R3730000). It waits on /api/auth/me's currentMatchId and
                        currentSeriesId; both ladders' ranks are read at mount and shown in their cards' details; a queue
                        it joined is remembered for the tab, so the player may leave while they wait and it
                        picks the wait up again (R765); inside the shell the search is the shell's banner
                        (R3729001) and Cancel there ends the wait here, outside it the hub draws its own beacon
                        and Leave the queue; a Leave the server answered `cancelled: false` keeps the wait,
                        which finds the game or ends as left (R9565000); a queue the server no longer holds
                        ends the wait with a rejoin message (R897000); it takes the gate's account (`me`) and sends no
                        /api/auth/me read at mount for a fresh one that names no game, reads the queue readout on
                        mount and then every QUEUE_POPULATION_POLL_SECONDS while it waits, its account
                        read keeping SERIES_POLL_SECONDS for the ticket (R3207000, R3207003)
routes/playModes.ts     R3729000: the hub's catalog of cards and groups: name, line, time, needs, testid, action
routes/PlayHub.tsx      R3729000: the groups of cards; routes/QueuePanel.tsx the Online cards' one panel
routes/PlayDetail.tsx   R9987000: what the picked card is, its picture, words, facts and one button, in the
                        panel beside the cards from 900 px and in the dialog a tap opens under it
modes/                  R10049000: a way to play's rendered scene (`ModeArt`; `ModeScene` behind its own screens, by
                        `scenes.ts`'s paths; `scripts/mode-art/` makes the files), and R10049001's `WaitingLine`
plaque/                 R9987001: `Plaque`, a menu's button in the `button-plaque` role (name, emblem, lines, tag), and
                        R9987002's `ResetTag` and `ResetLine`, "Resets in 8h 12m"
resetClock.ts           R9987002: the time to the next UTC day or Assault week in its two largest units, redrawn
                        as it runs down
routes/playTestids.ts   /play's testids, with no imports, which e2e/support/testids.ts mirrors
shell/useKeptScroll.ts  R768000: a list's scroll position kept while a replay or a puzzle stands in for it
shell/FinishRow.tsx     R9712000: the row that finishes a screen, pinned to the foot of what scrolls (finish-row.css)
shell/QueueBanner.tsx   R3729001: the queue search in the shell's status row, on every menu screen: the mode, a
                        ticking clock, the expected wait (net/queueReadout.ts) and Cancel, disabled while a
                        Cancel that canceled nothing waits to learn its ticket's fate (R9565000);
                        R3792000's unreachable notice when the follow's reads cannot reach the server
toast/                  R7325000: every toast is a card (`Toast.tsx`: the kind's mark, a title, one line of
                        body, any field, its answers and a ✕ named Dismiss; an error an `alert`, the rest a
                        `status`) in one stack (`stack.ts`, made at boot by `main.tsx`): at the window's
                        bottom end inside the safe-area insets on --z-toast, above a phone's tab bar, newest
                        on top, TOAST_STACK_MAX shown (TOAST_STACK_MAX_PHONE on a phone) and the rest counted,
                        clear of what a screen marks with `useToastClearance` (the lobby's and practice's
                        sticky answers, a pack's, a finishing row (`shell/FinishRow.tsx`), the deck editor's column);
                        news goes after TOAST_INFO_MS,
                        the deck editor's echo after TOAST_ECHO_MS, a toast that asks waits; the stack waits
                        while a board is shown (`game/boardShown.ts`); `ToastScope` gives a dialog its own
                        stack (the friends drawer's Undo)
inbox/                  R3729002: the bell (`InboxBell`, in the top bar's end group and the landing's corner)
                        and its sheet (`InboxPanel`, a lazy chunk the bell prefetches on pointer, focus or touch,
                        `inboxPanelChunk.ts`, #9059): under "Waiting on you", live challenges, lobby invites
                        (`invites.ts`, kept in the tab), daily games on the player's move, daily challenges,
                        friend requests and shared replays, in `order.ts`'s order, each answered inline;
                        `store.ts` reads the daily list, friends and shared replays beside the social read,
                        and the daily list alone when `dailyWaiting` changes inside their gap (R9213000).
                        R4039001: under "Recent" (`RecentSection.tsx`, `feed.ts`), the notification feed the
                        server keeps (R4039000, `net/notifications.ts`), newest first, each row in words, its
                        time ago and Open, "Show older" a page at a time; opening the panel marks it read up
                        to the newest row shown. A dot on the bell when the feed holds unread rows and the
                        badge counts nothing (the social read's `notificationsUnread`); while the tab is
                        hidden its title carries the badge's count, except on a board or /daily (`title.ts`);
                        one toast for the newest row the socket pushes, none for a lobby invite (it has its
                        own), gone after TOAST_INFO_MS on screen (R7325000), held while a board is shown and dropped once its sender takes back the request
                        or challenge it tells of (R5535000; `NotificationToast.tsx`, in `main.tsx`); and a
                        desktop notification for a daily move, a daily challenge, a lobby invite or a friend
                        request while the tab is hidden, when the player turned them on (`desktop.ts`)
net/clientErrors.ts     #3619: a crash in this browser told to the owners: the route boundary's error, an
                        uncaught error and an unhandled rejection each POST one small report (message,
                        trimmed stack, route pattern, catalog version) to /api/client-errors; never state,
                        a query or an id; lazy-chunk failures and stacks with no file of ours are left out
net/useCopied.ts        #8814: a Copy button's state: the write, Copied for COPIED_MS, and whether the
                        browser refused it, which only the new bot token's panel says (BotsPage.tsx)
net/roomLink.ts         R767, R3730006: the room link (/play?room=…&mode=…) and the lobby link
                        (/lobby/:code): built for the share sheet or the clipboard, read once off the
                        address bar into this tab, through a sign-in, for the lobby screen
net/spending.ts         R2378000: whether one of the tab's spends is out, from its press until its answer or
                        its failure (`net/api.ts`'s spends run through `whileSpending`); the Shop's Buy and
                        the pack panel's Open, Open all, sealed pack, Reveal all and Next pack and the
                        cosmetic pack panel's Open and chase Buy (R2683000) wait on it, Buy, Open and Open
                        all turning economy/spend.css's wheel, and a 429 keeps its press's key
net/liveGame.ts         R765: the player's online game, read off /api/auth/me: the queue this tab joined,
                        which main.tsx's useQueueFollow follows on every screen but /play ("Match found!", naming the
                        opponent, R3729001, then the game), and useLiveGame, the live match, series or co-op game the menus'
                        banner offers (R1566000), or the game the player's bot is in (R8982000), read every
                        LIVE_GAME_POLL_SECONDS (R3207001); an ended
                        queue is forgotten after QUEUE_ENDED_AFTER_READS reads (R897000); it holds the
                        pressed-Leave mark (R9565000) and counts unreachable reads toward
                        R3792000's notice, which useQueueUnreachable reads
net/steadyInterval.ts   R8986000: the interval a long-hidden tab does not slow, its ticks from one shared worker
                        (steadyInterval.worker.ts), or the page's setInterval where there is none: the queue
                        wait, the series pick and the lobby's read while the social socket is down use it
routes/GameBanner.tsx   R765: the one banner atop a menu while there is a game to go back to: a saved
                        practice game (Resume, on /practice) and the live online or co-op game (Rejoin,
                        in the menus' shell's status row on every menu but the game's own, R3728002, and
                        on /practice), or one line with no action while the player's bot is in a game
                        (R8982000); game-banner.css draws it as the tavern's notice
routes/series.tsx       /series/:id: a Conquest series (R330–R336): score, both sides' won (locked) decks,
                        the history, forfeit between games, the result
routes/SeriesPicker.tsx the deck-selection phase before each game, laid out as the mulligan (R331–R333,
                        R338): choose a deck that has not won, lock it in, wait sealed; one clock
profile/                the profile picture and frame (#10039, R10039000 to R10039002): ProfileFace.tsx is the
                        fixed box drawn beside a player's name, face.ts what an answer's `face` draws as,
                        FaceArt.tsx the drawings, a chunk of its own; the wardrobe picks them, and the
                        account's own picture leads there
routes/SeriesBanner.tsx the board's banner for a series game, each side's won decks as pips, and its
                        "Continue" once the game is over; while the match socket is open it takes the
                        socket's `series` frames and reads nothing after the result (R3213000)
routes/leaderboard.tsx  /leaderboard: the global ranked ladder (R608, R612) — Jlorious #1–#100, the
                        Grape tiers, the Raisins — and the caller's own standing, on Constructed or All
                        Random by its switch (`?ladder=random`, R2778000); rank/rank.ts says
                        a visible rank in a player's words and rank/RankCrest.tsx draws it as a crest
                        (#1650), for this screen, the account, Play, the board and a ranked match's
                        result panel, where rank/RankMoves.tsx draws each seat's crest before and after
                        under the reason, keeping its room until the record lands (R2388000, #8996);
                        rank/LadderRow.tsx is a ladder's row, this screen's, `/arena`'s (#8997) and the
                        puzzle leaderboards' (#9174);
                        rank/StreakFlame.tsx draws a ranked win streak as a flame on the account and a ranked match's
                        line (R2101000)
routes/account.tsx      /account (#3733, R3733000): a profile header (the picture and frame picked,
                        else the last game's portrait, name#tag with Copy,
                        Member since, each ladder's rank, season record and flame) over a settings list of six
                        sections by `?section=` (routes/accountSections.ts: Overview, Match history, Sign-in &
                        security, Notifications, Privacy & data, Delete account; only the open one mounts); the
                        list beside the section over 600 px, the list and then one section on a phone; the history
                        is GET /api/replays worded by routes/replayWords.ts, shared with /replays, each row's
                        Watch the replay opening that game there (R9056000)
routes/collection.tsx   /collection (#1307, #1579, R1579000, #3734, R3734000): four tabs over the whole window,
                        Cards, Decks, Cosmetics and Progress, by `?section=` (net/navigate.ts `useSearch`; Cards
                        when it names none), the route holding the Cards and Cosmetics tabs' search and filters so
                        they survive a switch; the page never scrolls, a tab's body does. Cards is
                        one virtual grid of every collectible card (collection/CardGrid.tsx, the pool's windowing
                        in game/deckbuilder/poolWindow.ts) with the deck builder's search, chips and sorts
                        (game/deckbuilder/filters.ts `collectionPool`, FilterBar.tsx's `part`), an owned count and
                        a bar for each set, its filters a sidebar over 1024 px and a sheet under it
                        (collection/BrowsePanel.tsx); Decks is a tile for each deck with the validator's verdict
                        and modes (collection/DeckTiles.tsx, each opening `/decks?deck=<id>`); Progress is the
                        wallet, set tracks, Fleet track and quests, each panel
                        reading for itself and saying why when its read fails, each track a filling bar
                        (economy/FillBar.tsx); Cosmetics is where one is equipped, with the same search and filters
                        (collection/CosmeticsFilters.tsx, cosmeticsBrowse.ts) (and a pack reveal's Equip,
                        collection/EquipButton.tsx, R1955000): the wardrobe (collection/Wardrobe.tsx, R10043002),
                        a tab a kind by `?kind=` beside the player as an opponent sees them
                        (WardrobePreview.tsx), every tile a WardrobeTile.tsx whose full view is
                        CosmeticFullView.tsx: pictures and frames (FaceTiles.tsx), heroes (HeroTiles.tsx),
                        emotes (WardrobeEmotes.tsx, which shows the hand and opens the Settings panel's
                        Emotes tab, the one place it is picked, EmoteHandPicker.tsx over emotes/picked.ts,
                        R10041001), playmat, backdrop and card back (AccountCosmeticTiles.tsx) and Starship
                        looks, on the same store and `cosmetics` settings group as before (R633); several
                        favorites of a kind are collection/favorites.ts's, saved by their own route and drawn from
                        by the server (R10043000); nothing to press until the ownership and the favorites
                        are read (AccountCosmeticsRead.tsx), with no list of what the account owns (R2731000) and no
                        defaults of every card, so a card with no pick
                        of its own wears its kind's default (R1953001); a card of the Cards tab opens large
                        wearing its own picks
                        (collection/CardCosmeticsView.tsx, R1655000), over a strip of the foils, finishes
                        and borders it may wear drawn as live previews and, R3015007, its variants as ladders
                        of their levels (collection/VariantLadders.tsx, `cardLadders`: the Default first,
                        each rung owned, next or locked and naming what it needs; a full-art card's retired
                        tiers are listed nowhere, the levels they map to standing for them), which equip on
                        that card alone, one level a card (`writeCardLevel`), kept on the device
                        (`jackioh.cosmetics.cards.v1`, cards/cosmetics.ts) and worn where the ledger says
                        the account owns them (cards/ownedFullArt.ts); while ownership decides, the tiles
                        and the deck builder's slot picker offer what the account owns, and an unowned
                        stored pick draws as the default (R1833000); holding a tile, a strip item, a rung or a
                        card, or its inspect key, opens it full screen (collection/ItemPreview.tsx,
                        R2730000), a grid card as the card, in hand and on the board with a Radiant
                        toggle (collection/LookViews.tsx, R3016000), and a mouse resting on a grid card,
                        or the keyboard's focus, opens the same views beside it (collection/LookHover.tsx);
                        Equip or buy on either opens the card's equip and buy screen
                        (collection/LooksScreen.tsx, R3016001): its ladders, Equip on an owned level, Buy on
                        the next with a held token or the full Chase Shard bar after a question, and what a
                        later level needs; a rung hovered there or in the card view shows that level.
                        Only there does a locked item a held token covers offer the token (of a
                        ladder, its next rung alone, R3015004)
                        (collection/TokenOffer.tsx): a Rare, Epic or Legendary cosmetic token through
                        POST /api/tokens/redeem-cosmetic (R1953001, R2728000), or a card token through
                        POST /api/tokens/redeem-card. The offer asks first (R2480000), and ownership or
                        the collection is read again. An owned card's view also shows its proficiency
                        (collection/ProficiencyPanel.tsx, §14.14, R3013001): its level, its plays to the
                        next on serverConfig.ts's curve and a picker of its stamps, a locked one with the
                        level it needs; the account's copy is cards/stamps.ts's, loaded and each pick sent
                        by cards/proficiencySync.ts (GET /api/proficiency, PUT /api/proficiency/stamp),
                        loaded again when a counted game's result pays (routes/match.tsx, R4977000), and
                        the faces wear the pick (R3013002);
                        collection/
                        holds the panels (OwnedCards, WalletPanel, TracksPanel), their
                        model, CosmeticLook.tsx, a cosmetic's look in the reveals and the shop's rows, and
                        CosmeticPreview.tsx, one tried before it is owned: a hero's entrance and lines, an emote
                        played, a picture in the frame worn (R10042003), here and in the Shop;
                        every one renders the server's answers and decides nothing (rule 7)
routes/stats.tsx        /stats (§9.11, R654). Its Grid views (the Cards tab's and Experimental's) are drawn by
                        stats/VirtualGrid.tsx, virtual as the Collection's grid is (#8886): only the rows near the
                        view are mounted, every cell of a view one height (routes/stats.css reserves each figure's
                        tallest case, so a new figure reserves its own there), and Plain text, whose cells are
                        uneven, draws every card. Its tables mount every row, each memoized, so a keystroke or an
                        opened card redraws only the rows that changed
routes/QuestsPanel.tsx  /collection's Progress tab's quests (§14.9) from GET /api/quests: each held quest's progress and
                        reward, and the countdown to the next; moved from /account (#1307), and Replace on each, behind
                        a confirm, while a replace is left today (R2210000). The landing's bookmark
                        shares `useQuests` and `QuestsView` (R2035000), and both read again once when the next quest falls due (R4818000)
routes/NewsPanel.tsx    the landing's news (§14.13, #2875) from GET /api/news: the live entries, newest first (R2875001),
                        each with its reward in words (R2875003) and Claim, POST /api/news/:id/claim, a spend sent
                        once (R2875000); the bookmark's count is the entries the server says are unclaimed (R2875002)
routes/shop.tsx         /shop (#1577, #1580, #5816, R1580000): the card pack storefront, one cabinet of wood and brass
                        that stands still while its section changes (R10187000, `shop/storefront.css`): the top bar (`shop/StorefrontTopBar.tsx`), the category nav
                        (`shop/StorefrontNav.tsx`: Featured, Card packs, Cosmetics and Tokens, chosen by `?c=`,
                        `shop/storefront.ts`; a medallion each (`shop/medallions.tsx`), a left rail on desktop, a row on a phone; a new
                        category needs its drawing there), Card packs in a row per set family (`packRows` in
                        `shop/shop.ts`), prices and the balance on a plate with `economy/JloreMark.tsx`, and the four
                        categories' panels, all kept mounted with the inactive ones hidden, each folding the
                        answer of a spend (a buy's, an opening's) that it shows, and the page reading the rest
                        once, when the opening scene closes (R3211000), and at its foot one "Odds & pity" link to
                        /purchases (R1665000); the scene's close has the open screen and the next read the owned
                        cosmetics again; the page never scrolls, only the category body does (R1579000)
routes/purchases.tsx    /purchases (#1665, R1665000): the Purchases disclaimer, public, linked from the site
                        footer (routes/SiteFooter.tsx) and the foot of /shop; with a session, the odds tables
                        (card packs, duplicates with the global roll's column (R1661001), cosmetic packs) GET
                        /api/packs and GET /api/cosmetic-packs state, the chance of each new kind there and what the featured
                        section and the bundles cost (GET /api/shop, R10042000, R10042001), and the pity table with the account's
                        counters, shown as the server answers them (a zero rate as a dash); every read goes through
                        `withSession`, so a 401 renews the session once (R194); a visitor sees the disclaimer
                        and a link to sign in
economy/                #1651: the economy's shared pieces: `wallet.ts`, the balance the Jlore pill shows
                        (GET /api/wallet, or the balance a later answer carries, `announceWallet`; never a
                        client sum); `JlorePill.tsx`, the pill in routes/nav.tsx's top bar and the
                        landing's, linking /shop (R1651000); `FillBar.tsx`, the bar that fills from before
                        to after, bursts when full and restarts with the overflow, each fill on its own
                        step's size where the answer gives one (R2728000); `RewardReveal.tsx`, a
                        filled bar's reward flown out one at a time; `OpeningBars.tsx`, the opening's
                        token bars pinned at the top of the screen, each slot's points (`slotPoints`)
                        flying from its card into them and a full bar pulsing before its reward
                        (R1953000, R1999000); `XpReveal.tsx` and `xp.ts`, a finished game's tracks,
                        level by level with each level's rewards, and its quests, from the server's
                        `economy` answer (the match and Duos results, a paid practice game's); `bars.ts`
                        the pure stages; Reduce motion (the setting or the system's) shows every end state
                        at once, and the effects' intensity off flies and pulses nothing; `spend.css`, the
                        loading wheel a spend button turns while one of the tab's spends is out (R2378000)
routes/lobby.css        the lobby's, the series screen's and its picker's tavern look, and the banner's pips
routes/DevTools.tsx     R1300000: a dev account's own tools (XP, Jlore, fill, every cosmetic, the token bars,
                        give or complete a quest §14.9, Fetch live, the clears), in sections under headings
                        with a Danger zone whose clears each ask once (R7327000); the server decides every
                        grant, and each section's line shows its answer or refusal. `DevButton.tsx`
                        (R3156000), made once by the menus' shell and placed by each top bar, opens it in a
                        dialog on every menu screen, loaded when the dialog first opens (#8811, behind a
                        skeleton), for a dev account when /api/auth/me says
                        isDev, on a phone too (R9832000); /account's Sign-in & security section shows every account
                        its account secret ID, hidden until Reveal, with a copy button
packs/                  #1308: the card packs on /shop (R1580000, SPEC §14.3, §14.4; `PackOpening.tsx`, imported
                        by routes/shop.tsx): the packs held, in the held-packs tray under Card packs
                        (`HeldPacksTray.tsx`, #5820: a collapsed entry naming the total, opened a shelf of one
                        stack per kind, the chosen one brought forward with Open and Open all; the top bar's
                        badge and a buy's "Open now" open it through its module store, `openTray`), each a
                        physical pack (`PackObject.tsx`, #1663: a
                        foil wrapper with crimped seals, its set's emblem and colors, a sheen and a tilt
                        that follow the pointer, a press and a tear, the shelf and the scene drawing the
                        same object), and the scene that opens one (`POST /api/packs/open`; Open all is one
                        `POST /api/packs/open-all` per up to `PACKS_OPEN_ALL_BATCH` packs until every held
                        pack of the kind is open, shown a pack at a time, R3212000, R7052000), its token bars
                        pinned at the top from the answer and played once every card shows
                        (economy/OpeningBars.tsx, R1953000); the pity counters and the odds are on
                        /purchases, not here (R1665000); the scene is a room (R10189000, `PackAltar.tsx`, `altar.css`):
                        the held packs in a tray and an altar, where placing the pack by a drag, a tap, Enter
                        or Space is the one spend; it rests there while the server answers, then tears by
                        itself or under the finger, waits open for a late answer, and reseals on a refusal,
                        whose retry spends at the tear's threshold (R5568000); its cards fly out into a ring
                        (a phone keeps its rows), and Next pack or Done dissolves them and brings the next
                        held pack forward; Reduce motion keeps the answer-gated instant path; the best rarity tints the glow only from the
                        tear, cards turn one at a time (Epic and above on a hold), and the scene keeps its
                        stinger and fx per rarity, skip-all, batch opening and a new cosmetic's Equip
                        (R1955000); a Rare turned by hand charges and cools from white-hot over
                        `PACK_RARE_TURN_MS`, a new card keeps its outline, an Open all lands as a
                        heap before its haul, and every back grows under the pointer (R10191000);
                        the server decided every slot before anything animates (`packs.ts` holds the
                        pure model and the test ids, `fixtures.ts` the fixture responses, `packs.css` the look)
shop/                   #1309: spending what the economy pays, on /shop (R1580000) beside the opening
                        (`Shop.tsx`, `TokenPicker.tsx`, `CosmeticPacks.tsx`, imported by
                        routes/shop.tsx): the Jlore shop buys set and global packs at
                        `GET /api/packs`' price (`POST /api/packs/buy`): a grid of pack tiles, each a PackObject
                        with its name, price chip and held count, and the newest shipped set as the Featured hero
                        (`FeaturedHero.tsx`); a tile or the hero's Buy opens the product detail (`PackDetail.tsx`:
                        the pack on a stage in its set's colors, with more packs beside it for a larger quantity,
                        up to `STAGE_PACKS_MAX`, R10188000; what's inside, a quantity from 1 to `PACKS_BUY_MAX`
                        pinned to what the wallet covers, R5817000, the shortfall shown when the wallet, `GET /api/wallet`, is short,
                        and a Buy that asks first and sends the one spend on Confirm, R2378000), whose answer
                        flies a copy of the pack into the top bar's held-packs badge and shows a short
                        confirmation of the count bought, with "Open now" into the tray; the token picker shows both token
                        bars as filling bars and the cycle's next step (`GET /api/tokens`),
                        the tokens held, with a link to the Collection, where each is spent from a locked
                        item's preview (R1953001, R2730000); the
                        cosmetic packs open through a simple reveal (`POST
                        /api/cosmetic-packs/open`), with the Chase Shard bar (`GET /api/cosmetic-packs`)
                        with a new cosmetic's Equip (R1955000), filling from the opening's `shardBefore` and, only when full, its reward moment: the
                        Legendary-or-Mythic choice (`POST /api/cosmetic-packs/chase`), whose Buy asks
                        inline first, "Buy Galaxy? This spends your full Chase Shard bar.", Cancel
                        focused, Escape answering Cancel, and sends once on Confirm (R2683000); every
                        refusal shows the server's reason through `t()` (R711000) and changes nothing; a buy or an opening
                        that lands hands the page its answer (`onChanged`), which folds it into the panels that show it
                        (`bought`, `opened`, `opening`), and the page reads what no answer carries once, when the
                        opening scene closes (`onClosed`, `settled`, `revision`) (R3211000) (`shop.ts` holds the
                        pure model and the test ids, `fixtures.ts` the fixture responses, `shop.css` the panels'
                        look, `pack-grid.css` the grid, the detail and the flight, `cosmetics-tokens.css` the
                        Cosmetics and Tokens sections, `storefront.css` the frame). R10042000: the cosmetic packs'
                        section also sells them, through `PackDetail.tsx`'s `PackBuyDetail`. R10042001, R10042002: under
                        the Featured hero, `CosmeticOffers.tsx` reads `GET /api/shop`, never kept, and draws the
                        featured cosmetics (`FeaturedCosmetics.tsx`) and the hero bundles (`Bundles.tsx`), each
                        opening `OfferDialog.tsx`, the preview with a Buy that asks first; `featured.css` lays
                        them out, and what was bought plays in `economy/GrantReveal.tsx`, a hero, an emote, a
                        picture and a frame each arriving as what it is (R10042003)
```

A practice game offers the account's complete saved decks by name, read from `GET /api/decks`. The setup
remembers a saved deck by its id, not its place in that list (R9143000).

**A deletion is undone, not asked** (R2119000, `undo/`). Delete deck, Delete trio and
Remove on a friend's row take the item off the screen at once and show a toast, "Deck
deleted" with Undo and the like, for `UNDO_WINDOW_MS` (`undo/hold.ts`'s `useUndoHold`, drawn by
`UndoToast.tsx` as a card of the one toast stack, R7325000: a status that takes no focus, inside the
safe-area insets, with no slide under Reduce motion; its ✕ sends the request at once). The request waits for the window to close and goes at once when a second deletion takes the
toast, when the page hides (as a `keepalive` request, `net/api.ts`'s `SendOptions`; the workshop's autosave
always goes that way, R9031000) or when the screen
goes away; the workshop also sends it before a new deck or trio, a duplicate or an import, since the item
counts against the server's caps until then.
A deletion within `UNDO_REPEAT_MS` of the one taken is a double click's second press: `hold` refuses it
(returns `false`) and every caller leaves the item in place and stays where it is (R3059000).
Undo puts the item back and sends nothing. A refusal puts it back in the server's words; a deck or
trio whose deletion could not reach the server stays deleted and is retried (R256). While a deck's or
trio's deletion is held, `sync.ts`'s `hide` keeps it out of every list, every trio slot and every save,
and `unhide` (Undo) brings it and its trio slots back. Block and Concede still ask.

## Play together and Duos

Play together (SPEC §9.4, §9.5) and Duos co-op (SPEC §13) are screens over the server's answers and
views, and decide nothing: a friend's status, whether they may be challenged or watched, a chat
message's mask and every refusal come from the server, shown in its own words, and a Duos board's
legality comes from the `legal` array its socket sends (rule 7). Every screen here needs a signed-in,
active account, and asks for one the way `/play` does.

```
routes (net/navigate.ts paths, and public/_redirects):
  /together              together/TogetherRoute.tsx: Friends (R3732002), five tabs by `?section=`
                         (together/anchors.ts): Friends (the add form by name#tag and the friends in
                         groups, together/FriendList.tsx), Requests (in and out: accept, decline,
                         cancel, block; the challenges sent), Recently played (R3732000, from
                         `GET /api/friends/recent`, each with Add friend), Blocked (unblock) and Shared
                         with me (`#shared` opens it); together/TogetherPanels.tsx draws the last four, and
                         the friends read's loading and failed states for Friends, Requests and Blocked (R7364000).
                         The co-op lobby panel is on /play now
together/FriendList.tsx  R3732002: the drawer's list and the Friends tab's: a search, the requests, and the
                         friends in groups, In a game, Online and Offline (collapsed), each heading with
                         its count; together/friendGroups.ts is the pure read of the server's facts
                         (`status`, `watchable`, `matchId`, `lobbyCode`, `turn`, `lastSeenAt`, R3732001):
                         the groups, the one primary button (Watch, Join, Challenge or Daily), the ⋯ menu's
                         items and the status line
together/FriendMenu.tsx  a row's ⋯ menu: Chat, Daily challenge, Invite to lobby, Watch, Remove and Block;
                         a layer of its own (Escape and Back close it alone, a press outside closes it)
together/useFriendActions.ts  what the drawer and the page do to a friend: Remove behind Undo
                         (R2119000), Block, Invite to lobby (R3874000), one change at a time
  /watch/:matchId        together/WatchRoute.tsx: a friend's seat over /ws/watch, Game on a view with no
                         legal action, SPECTATE_DELAY_MS behind; its turn clock counts down silently from each frame's
                         `clockMs` (together/WatchClock.tsx); Reconnect now once its own reopens run out;
                         with &coop=1 (a friend whose `duos` is true) the co-op seat's views on DuosBoard,
                         drawn as a co-op replay step is (R2881000); the watcher's emotes from the
                         sidelines (R2990000–R2990002): the socket's `spectatorHand` is the hand the
                         sideline strip's Send an emote offers while it is open, a pick goes out as
                         `{type:"emote"}` and shows at once as You, and the other watchers' relays show by name
                         With &battlegrounds=1 it is battlegrounds/BattlegroundsWatch.tsx instead (R9939001)
  /duos/:matchId         duos/DuosRoute.tsx: the networked co-op board over /ws/duos; a watcher's emote
                         (`spectatorEmote`) shows in its sideline strip, as on /match/:id
sideline/                R2990000, R2990004: the sideline strip (SidelineStrip.tsx, sideline.css), the watchers'
                         emotes at the screen's inline end (along its top on a phone), each with its watcher's
                         name, on /match/:id, /duos/:matchId and /watch/:matchId; useSideline.ts over
                         session.ts (a watcher's gate at the server's SPECTATOR_EMOTE_* numbers, R2990002, one
                         show per watcher), wire.ts (the frames' checks); its Mute lasts the match and the
                         Audio tab's Mute spectator emotes mutes every match's from its start
  /dev/duos              duos/DevDuosRoute.tsx: a four-seat hotseat Duos game over the WASM Duos
                         bindings, with a seat switcher (development only, as /dev/hotseat)
  /puzzles, /puzzles/infinite, /puzzles/daily, /puzzles/rush, /puzzles/battle, /puzzles/leaderboards,
  /puzzles/hall-of-fame
                         puzzles/PuzzlesPage.tsx (§17.12, #8360), one lazy chunk with no EngineGate (R9337000), served while
                         PUZZLES_OPEN (puzzles/config.ts) or outside production: Hub.tsx, InfiniteScreen.tsx and
                         DailyScreen.tsx. No menu imports the board or the engine; `main.tsx` starts the module's
                         download as one mounts. The hub opens on the difficulty TierPicker.tsx last kept on the
                         device (R9113000). A line waiting on the player's numbers keeps its room, unseen
                         (held.ts, R9218000). PuzzleScreen.tsx is one puzzle played, sent (useAttempt.ts) and judged;
                         PuzzleBoard.tsx is the board alone, on the practice worker's machine, for every puzzle
                         mode, holding the finished board, which takes no move, until the next puzzle is ready: it
                         submits a board that Submit solves (R9269002) and asks `Game` for the execution of a solved
                         one (`execute`, `planExecution` in fx/cues.ts, R9269003). A puzzle newer than the build loads the
                         newer one or says so (R9308000). It is
                         a chunk of its own (boardChunk.ts), drawn only through LazyPuzzleBoard.tsx, which waits for
                         it and the engine on PuzzleSetup.tsx; a Rush and the battle queue wait the same way
                         (`useWhenPlayable`). RushScreen.tsx and BattleScreen.tsx (#8361) share RushPlay.tsx and useRushRun.ts, a
                         run on the server's clock; together/RushChallenges.tsx is the shell's half of a battle. LeaderboardsScreen.tsx (#8362) is the boards and
                         HallScreen.tsx (#8366) the Puzzle Hall of Fame. net/puzzles.ts has
                         the calls and their types.
                         Where Battlegrounds is open (R9974001) Hub.tsx has a side for each game; sources.ts holds
                         what InfiniteScreen.tsx and DailyScreen.tsx read of either, `?game=battlegrounds` naming
                         the mode's. BgPuzzleScreen.tsx is one of its puzzles tried and judged, with
                         net/battlegroundsPuzzles.ts's calls, and BgPuzzleBoard.tsx its table (R9974000), a chunk of its own
  /dev/puzzle            routes/dev/puzzle.tsx: a puzzle pasted as JSON, on the practice worker's machine
                         (R8355000, development only, as /dev/hotseat)
net/social.ts            fetch wrappers for every Friends route, typed (Friend, FriendRequest,
                         Challenge, ChatMessage, SharedReplay, RecentOpponent, PlayerRef); errors are ApiRequestError
net/duos.ts              fetch wrappers for the co-op routes, and the ping types (PingKind, PingTarget)
together/ChatPanel.tsx   a conversation, polled every CHAT_POLL_MS while open and the social socket is
                         down, and read on its friend's chat push while it is live (R3214000); a message holding
                         this site's room link draws a Join button that navigates in-app (R2094000);
                         a send shows at once, sends go one at a time, a failed one offers Retry and
                         Discard (R2120000); a message of another day than today shows its date with its
                         time (R8893000)
net/roomLink.ts          R767's room link (/play?room=…&mode=…), R2094000's co-op link
                         (/together?coop=…) and R3730006's lobby link (/lobby/:code): built for the share
                         sheet or the clipboard, read once off the address bar into this tab, through a
                         sign-in, for the lobby screen, which every one of them opens
together/FriendsButton.tsx  the Friends button on every signed-in screen (the menus' shell's navigation,
                         R3728000, which opens its panel as a drawer, R3728001; the top bar off the shell;
                         a board's controls) with its badge (incoming requests, challenges
                         and unread chats), and its panel: the player's name#tag, the add form, the
                         list of FriendList.tsx (the requests in, the friends in groups, each row with
                         one primary button and a ⋯ menu, the rows of FriendRows.tsx, shared with
                         /together) and a link to /together; the friends list is read only while the
                         panel is open, ChatPanel (the drawer too, from the shell) and ChallengeDialog
                         open from it without leaving the screen; a link inside any of the three closes
                         it and then moves (R9097000)
together/socialPoll.ts   the one SOCIAL_POLL_MS read per tab (challenges and unread counts, one
                         GET /api/social, R3210000) the toast,
                         the button and /together share, and the badge's count (paused while the tab is
                         hidden unless a challenge of the player's is open, R3205000); it holds the tab's
                         social socket and sends no read while it is live, and hands its chat and
                         friends pushes to onChatPush and onFriendsPush (R3214000); a tab hidden for
                         HIDDEN_QUIET_MS lets the socket go and opens it again when it shows (R3576000)
together/socialSocket.ts  the tab's one /ws/social socket (R3214000): the token as a subprotocol
                         (R1379000), the server's social read and chat and friends nudges pushed over it,
                         the match socket's backoff and wake probe (R1441), a 4401 reopened with a renewed
                         token and a refusal final for its token (R1115000), a socket replaced once the
                         session holds another token, its frames never shown; off under vitest
                         unless a test installs a factory (test/fakeSocket.ts)
together/config.ts       the social reads' pace: the friends list every FRIENDS_POLL_MS (a heartbeat,
                         PRESENCE_HEARTBEAT_MS), the challenges and unread counts every SOCIAL_POLL_MS;
                         both paused while the tab is hidden; HIDDEN_QUIET_MS, how long a hidden tab
                         waits before it goes quiet (R3576000)
together/ChallengeToast.tsx  mounted once in the shell; reads the challenges (socialPoll.ts's GET /api/social) while signed in and
                         toasts an incoming challenge anywhere with a deck picker (the last deck used for
                         its mode): Accept joins the room with it and goes to the game (R1831000), a
                         refused join offers Open in lobby, the room's /lobby/:code (R3730006);
                         Decline declines; its ✕ is Later (R3729002); a card of the one stack (R7325000)
together/presence.ts     usePresenceHeartbeat: POST /api/presence once PRESENCE_HEARTBEAT_MS passes with
                         no signed-in request (onSignedInRequest, R3210000), none while the tab has
                         been hidden for HIDDEN_QUIET_MS (R3576000)
lobby/LobbyScreen.tsx    /lobby/:code (R3730000 to R3730006, R3731000): a private lobby, 1v1, co-op or
                         2v2: its code with Copy and Copy link, its seats (player, presence, the host's
                         crown, the deck state; an empty seat invites a friend; co-op's other two the
                         AI's; a 2v2's four in two team rows, Switch team for a guest, the host's Move
                         and dragging a seat onto another), the host's settings, the member's own deck with the validator's verdict and Ready
                         (a 1v1's picker, and a classic 1v1 room's join card, start on the deck or trio used last,
                         kept once the server takes it, R9176000; co-op and 2v2 keep their own), the
                         friends to invite (read every FRIENDS_POLL_MS while shown, R8891000; one invited can be again once
                         they have sat and left, R9417000), Leave, the host's Remove and Start, and the countdown to the
                         board; read again on every `lobby` push and every LOBBY_POLL_MS while the social
                         socket is down; with no lobby under the code, the classic room's join card
net/guestPlay.ts         R10420004: whether the server has guest play on, from the account read or a signed-out screen's own
net/casualGame.ts        R10420006: this device's count of a guest's Casual games, for the result's line
lobby/guest.tsx          R10420003: a guest's ready-made decks in the lobby, and what needs an account
routes/useOnce.ts        one action as a screen opens: what a visitor pressed before they had a guest account
puzzles/useGuestRush.ts  R10637004: a guest's Puzzle Rush, which the page keeps and the server only deals
auth/GuestGate.tsx       R10420000: what `Gated`'s `guests` hands a visitor with no session to, on /lobby/:code and in the
                         game it starts: the device's guest (net/guest.ts) if it has one, else auth/GuestScreen.tsx
                         (R10420001, R10420002), else the sign-in, while the server has guest play off. The one place
                         auth/Turnstile.tsx is drawn, so Cloudflare's script loads nowhere else. R10421004: and on a
                         Battlegrounds lobby's link, its game and its door
lobby/LobbyPanel.tsx     Create a lobby, Join by code and the player's own lobbies: "Play a friend" on /play,
                         and under it the co-op panel (with the way back to a live co-op game there, and
                         Create a 2v2 lobby, R3731000; it left /together with R3732002)
lobby/LobbyInviteToast.tsx  mounted once beside the challenge toast, its cards in the one stack (R7325000): a friend's `lobbyInvite`, Open or
                         Dismiss (R3730005); taking a seat in the lobby drops it however the viewer came in (R6209000), and a
                         `lobbyInviteGone` drops a non-member's (R5476000)
lobby/seats.ts           the seats a lobby view shows, whether Start may light, a seat's deck words
lobby/inviteRefusal.ts   R3874000: a friend's refused invite from the Friends page or drawer, said once on its lobby's screen
duos/DuosBoard.tsx       Game.tsx for the own duel, the life strip (both teams' own HP and pools, a
                         spent seat's bar giving way to its pool), the pass control, the portal, the
                         Both boards toggle (R2095000), the teammate strip and the ping wheel
duos/DuosReplay.tsx      a finished co-op game's replay (#965): the server's steps read once, stepped on
                         DuosBoard's `replay` mode (nothing live) with the replay toolbar (`replay/ReplayToolbar.tsx`)
duos/PingArt.tsx         the five pings' drawings (#8998), in the emoji emotes' style: the ping wheel's and
                         the marker's
duos/download.ts        a finished co-op replay's "Download JSON" (R1242000): the seat's views as one
                         file, and `parseDuosReplayJson` opening one again from `/replays`
```

The landing page offers three doors — Play (to the `/play` hub, R1578000), Collection and Shop (#1577) — with a quiet quests bookmark under them for an active account on a live economy (R2035000) and beside it the news' (R2875002), a red count of its unclaimed entries, none with no live entry (R2875001), and no door to Play together, which the hub links and which lives at `/together` behind the gate. The fan's card back is the one an active account has equipped and owns, else the Standard back (R9365000). A fan card that account has something equipped on wears it as its own copy does, on its preview, detail view and outgoing card too; every other card draws as for a visitor, and the deal holds a full-art card that will print its words to its text (R9366000, `routes/landingFanCopy.tsx`). A visit's fan is Battlegrounds Units instead as often as the device's finished games were Battlegrounds (R9961000): `battlegrounds/BattlegroundsRoute.tsx` counts them in `stats/battlegroundsTally.ts`, and `routes/landing.tsx` rolls once and reaches `battlegrounds/landingFan.ts` through `import()` alone, only when the roll asks for it. Below the hero are the stats, when there are any, and the site footer, with no text about the game for anyone (R9367000): the home page's description, How it plays, Ways to play and links to Practice, the Tutorial, the Almanac and the patch notes are in the static page `static-pages.ts` writes alone, for a reader that runs no script (R9230000), and the client draws no hidden copy. `routes/landingAbout.ts` is the one source of those words and links; it is plain English and imports by relative path. The site footer starts with the privacy policy and links neither Practice nor the Tutorial, which the Play hub holds. The replays list and the replay player offer
"Share with a friend". The match board's rail says how many friends are watching while any are
(`match-watchers`, from the match socket's `watchers {count}` frame, which `game/net.ts` keeps as the
snapshot's `watchers`). While any modifier is live on either side, the rail carries `game/ModifierList.tsx`'s chip (`modifier-list`, its count in `data-count`), which opens every label in full under You and Opponent; on a phone the badges beside each hero are cut short, and each is a button (`game/ModifierBadge.tsx`) whose tap opens its own whole label beside it (`modifier-full-<id>`, #2321) and whose second tap, a tap elsewhere or focus leaving it closes it, with no key handler (R2126000). Practice and the lessons show the same chip in their HUD, under You and AI, a dungeon fight's rail shows it under You and the enemy's name (R3912000), the Duos board shows it for the seat's own duel, and the watch screen (the newest view) and the replay player (the step on the board) show it in their rail. A finished ladder match whose `view` frame says the daily Jlore cap held back the account's Jlore (`jloreCapped`, R1483000, kept by `game/net.ts` as the snapshot's `jloreCapped`, false when absent) shows "Daily Jlore reached" in its result panel (`result-daily-jlore`); the page works nothing out, and a seat is only ever told its own. The same frame carries what the result's write paid the seat (`economy`, kept by `game/net.ts`: each set track's XP before and after, each level it reached with its rewards, each quest it completed), which the result panel plays once it has come in (`economy/XpReveal.tsx` under `game/Result.tsx`'s `OnceRevealed`) and tells the Jlore pill of; the Duos result plays its own the same way. On the Duos board:

- the pass control on an inspected hand card sends `Pass` only when `legal` holds it, with the pass
  cost and the passes left beside it (SPEC §13.5); it is the only way to pass, and a hand card
  dragged onto the portal or the teammate's board passes nothing (#2619);
- the portal flips the board to the teammate's duel, read-only (`legal` empty, a no-op `onAction`),
  where cards can be hovered and inspected; the teammate strip always shows their own HP, mana, hand
  count and whether they have ended, and "Waiting for your teammate" shows once the seat has ended;
- the Both boards toggle (`duos-both`, `aria-pressed`) shows the teammate's duel beside the own one
  (R2095000): the second board is the portal's read-only board in `duos-board-teammate` next to
  `duos-board-own`, silent so it feeds no audio and draws no effects layer, with pings and inspection working on it and a hand
  card dragged onto it doing nothing. The choice is kept per device in
  `localStorage` (off until pressed); the portal stays mounted and CSS hides it on a wide
  screen while both boards show, and below 600px the toggle hides and the board falls back to one
  with the portal flipping: the rail rides whichever board the portal names, so the one drawn
  always carries it;
- the ping wheel on a hovered or inspected card offers the five pings, each printing what it sends on a
  touch screen (#7433); a received ping plays its
  sound, marks its card for `PING_SHOW_MS` on either view and flashes the portal when the card is on
  the other view (SPEC §13.10). A Duos board deals no emote hand and draws no aim arrow.
- on a live game's result, Play again (`duos-result-again`, R2092000) sends this seat's offer
  (`POST /api/duos/matches/:matchId/again`) with the device's "More cards from" pick, and
  `duos-result-again-status` reads `GET` every `SERIES_POLL_SECONDS`: waiting, the teammate wanting
  to play again, the teammate gone (the button hidden), or a refusal in the server's words. An
  answer naming the new match takes both people to `/duos/:matchId`. A replay, `/dev/duos` and a 2v2
  (`unavailable`, R3731003) show no button.
- a game a duel's ending decided (`duelResult`) says which board and how in its result panel (#3697): "On your board: …"
  in `game/gameOverWords.ts`'s `resultReason` words for the seat (through `game/Result.tsx`), else "On your teammate's board: …" in words written for the
  teammate's side (`DuosBoard.tsx`'s `teammateReason`), else the old "One of the duels decided the game."; the turn cap
  reads as the 1v1 one does.

The Duos WASM bindings (`duos_create`, `duos_begin`, `duos_reduce`, `duos_legal_actions`,
`duos_view_for`, JSON in and out like the 1v1 ones) are reached only through `src/wasm/index.ts`, for
`/dev/duos`; a networked co-op game's state stays on the server. Only the normal module carries them,
and only the dev server's build (`predev`'s `JACKIOH_WASM_DUOS=1`, crates/wasm's `duos` feature): in
any other build each throws the reason.

Test ids, mirrored in `e2e/support/testids.ts`: `together-add-input`,
`together-add-submit`, `together-friend-row`, `together-request-accept`, `together-request-decline`,
`together-challenge`, `together-watch`, `together-chat-open`, `friends-button`, `friends-badge`,
`friends-panel`, `challenge-toast-accept`, `chat-input`, `chat-send`, `chat-message`, `chat-join`, `lobby-create`, `lobby-code`, `lobby-ready`, `lobby-start`, `lobby-settings`, `lobby-deck-select`, `lobby-team`, `lobby-switch-team`, `lobby-move`, `lobby-create-2v2`,
`duos-portal`, `duos-both`, `duos-board-own`, `duos-board-teammate`, `duos-pass`, `duos-pool`,
`duos-own-hp`, `duos-teammate-strip`, `duos-ping-wheel`, `duos-ping-<kind>`, `duos-ping-marker`,
`sideline-strip`, `sideline-emote`, `sideline-menu` and `sideline-mute`.

## Daily games

Daily games (SPEC §9.13, #3727) are a 1v1 game played a move every 1, 3, 7 or 14 days, by a challenge to
any friend or the daily queue. The browser runs no engine and opens no socket for one: every read and
action is one HTTPS request (`crates/server/README.md`, Daily games), and who holds the move, until when,
what is legal and every refusal are the server's (rule 7). The times per move, the urgent hours and the
list's sizes are `crates/shared`'s, read from the WebAssembly module (`wasm/index.ts` `dailyConstants`).

```
routes (net/navigate.ts paths, public/_redirects, behind the gate as /together is):
  /daily                 daily/DailyRoute.tsx: Your move (least time left first), Their move, the
                         challenges in and out, the seeks, the games that ended (daily/order.ts); each
                         game one row (opponent and portrait, mode, turn, both lives, "Your move · 1d 4h
                         left", urgent under DAILY_URGENT_HOURS); New daily game; the notifications
                         (email on or off, push on this device, Add to Home Screen on an iPhone or iPad
                         outside it); the tab reads "Your move (n)"; read again when the social read's
                         dailyWaiting changes, every DAILY_REREAD_MS while the tab shows and when it
                         shows again (R3840000)
  /daily/:matchId        daily/DailyBoard.tsx: Game.tsx on the server's view, legal and forecast (the
                         opponent's name on its hero, the modifiers in its rail, an aimed attack's
                         outcomes, R3855000); each action one
                         POST sent after the seq it read, under a fresh nonce; End turn says it sends the
                         move; the clock pill in days and hours (daily/DailyClockPill.tsx); Next game to the
                         next game waiting once the move has passed; "Lost on time" and "Won on time"; a
                         notice when the game plays on an older card version; once it ends, Rematch (a new
                         daily challenge to the opponent at its mode and time, NewDailyDialog's rematch)
                         and Watch the replay (the server's replay of it, none for a voided game); read
                         again the same way until the game is over, so an end on the opponent's move
                         shows (R3840000); a finished game whose moves the retention purge took (its
                         read says `expired`) shows its result, both heroes' life, when it ended, a line
                         that its moves are no longer kept and Back to daily games, with no replay or
                         rematch (R3934000); daily/opponentTurn.ts: a game opened on the opponent's new
                         moves plays them a step at a time first, with Skip, and Replay last turn shows
                         their last turn again, from GET /api/daily/games/:id/opponent-turn (R9238000)
net/daily.ts             fetch wrappers for every daily route, typed
daily/NewDailyDialog.tsx challenge any friend (online or not) or find an opponent, with daily/DailyFields.tsx:
                         the mode, its deck or lean, and the time per move on the segmented toggle; as a
                         rematch, only the deck or lean, to the finished game's opponent; a send the server
                         takes is remembered, as is an Accept's deck (R9176000, `together/challengeChoice.ts`)
daily/NotificationSettings.tsx  email and push on or off, and (R4039001) desktop notifications while JackiOh is
                         open, this browser's own (`inbox/desktop.ts`; a refused permission leaves them off
                         and says so); a server with no mailer (`emailAvailable` false) shows no email toggle,
                         only where JackiOh tells the player instead: /daily's panel and /account's
                         Notifications section
daily/DailyBadge.tsx     the count of games waiting on the player (the social read's dailyWaiting), on
                         the Play hub's Daily games
daily/push.ts            this device's push subscription from GET /api/daily/settings's vapidPublicKey,
                         kept at POST /api/daily/push; dropped at sign-out (auth/signOut.ts)
public/sw.js             the service worker: shows a push and opens its game; caches nothing. Every push
                         alerts, even over an unread one, and each address keeps one notification (#9523)
public/manifest.webmanifest  the web app manifest, so iOS and iPadOS deliver web push once the site is
                         added to the Home Screen
```

The friends panel's and /together's Challenge or Daily (`together/ChallengeDialog.tsx`) offers Live (an online, idle
friend, as before) or Daily (any friend). Test ids are `daily/testids.ts`'s, mirrored in
`e2e/support/testids.ts`.

## Practice

`/practice` (SPEC §9.9, R187) is a game against the AI with no account and no server. The practice
session itself is Rust, `crates/shared`'s `host/practice` (#3099): the engine, the AI and that machine
(as WebAssembly) run in a Web Worker, which stands where SPEC §9.1 puts the server, so
rule 7 holds exactly as it does online. The worker's driver feeds the machine's events and carries out its
outputs; it decides no rule (how a game is dealt, the nonces and seats, what the AI may take, the save, the kept
games and the claim are the machine's, and the server's claim check steps the same machine natively):

```
src/practice/
  protocol.ts         the request/response shapes: everything the page ever learns about a game
  driver.ts           the ONLY practice file that holds the game (the machine's `PracticeHost`, with the
                      GameState inside it) and calls the AI's `decide` and `lethalHint`: it feeds the
                      machine its events through `wasm/index.ts`'s `practiceCall` and carries out the
                      outputs (the save store, the AI's search and the lethal check under their wall-clock
                      caps, the public catalog, a preset's cards and a lesson's decks put into the config)
  practice.worker.ts  the worker entry: driver.handle per message
  host.ts             a module Worker in a browser, the in-thread driver in jsdom; one answer per
                      request, strictly in order; a worker that never loaded on an outdated build
                      reloads the page (R9589000)
  controller.ts       one request in flight, and the pacing loop that plays the AI's turn one
                      visible action at a time (think indicator, gaps from config.ts)
  aiTable.ts          the hooks that pace the AI at a table (controller state, board busy, the voice and
                      showcase holds), shared by the route, a dungeon fight's screen and an Infinite Assault fight's screen
  FightStages.tsx     the screens around a dungeon fight's and an Infinite Assault fight's board: the shell, the
                      no-setup, stopped (Try again, Reload) and shuffling stages and the board's Menu, each
                      screen passing its test ids
  savedDecks.ts       `useSavedDecks`: the one loader of the saved decks the route's and the Assault's deck pickers
                      offer, each with its portrait and board cosmetics (R9486000)
                      (a puzzle config, R8355000, rides the same driver: built from its position, no save,
                      no AI, `undo`, `reset` and `puzzleReport`)
  config.ts testids.ts PracticeSetup.tsx ThinkIndicator.tsx PracticeLeave.tsx PracticeResult.tsx practice.css
  decks.ts            random, the three named practice decks (hand-built lists), the account's saved decks by name
  lastBoard.ts        the human's last practice board (C+ #29, R417, R508) in localStorage
                      `jackioh.practice.lastBoard`, try/catch
  saveStore.ts        the worker's save of a free game in progress (R668): config, log, AI cursor,
                      catalog version, hash, in IndexedDB `jackioh.practice` (memory in jsdom), and a dungeon
                      run's fight and an Infinite Assault fight each in a slot of its own (R3476000, R4582001),
                      and the last PRACTICE_REPLAYS_KEPT finished free games (R768), each appended to
                      what is stored in one transaction, so two tabs keep both (R8808000). A connection the
                      browser drops is reopened, and only what no transaction completed is written (R9522000)
  resume.ts           the page's half (R668): only the setup it chose, in localStorage
                      `jackioh.practice.game`, try/catch, marked `saved` once left with Save and leave (R765)
  todaysDeal.ts       today's deal (R2882000): the UTC day's seed daily-YYYY-MM-DD and seat, on a random deck
  DeckPreview.tsx     the chosen deck's name, identity, mana curve and cards, before Start
  sandbox.ts SandboxPanel.tsx sandbox.css
                      a sandbox game's dev tools (R923000–R923003): the card search, the cards the
                      human can name, and the panel that sends each tool as a `sandbox` act
routes/practice.tsx   the route: the tutorial path, setup, HUD, and Game.tsx unchanged inside the worker's catalog
```

- The page holds snapshots, never a state: `{ view, legal, aiToAct, error }`, where `view` is
  `viewFor(state, human)` and `legal` is `legalActions(state, human)`. The AI seat's hand and
  library never cross the worker boundary. A finished free game's snapshot adds `lastBoard`, the
  engine's `lastBoardFor(state, human)`; the controller keeps it on the device and sends it with the
  next start, as the human's seat's last board (R508). The AI's seat and a lesson never have one.
- In every game against the AI (each tier, a sandbox game, a lesson) the snapshot adds
  `lethal: true` while the human has a sure win this turn by what they can see (R2102000, R2291000):
  the machine asks (a `lethal` output) and the driver runs `lethalHint(state, human, deadlineMs)`, which the Rust AI answers from the human's own
  redaction, so the AI's hidden cards never change it, under a wall-clock cap of its own
  (`PRACTICE_LETHAL_HINT_CLOCK_MS`; past it, no hint). The route passes it to `Game`'s `lethalHint`
  while the Lethal hint setting is on, and the board shows it (`data-lethal-hint` on the game, which
  outlines the enemy hero and End turn, and the `lethal-hint` line "You have lethal") once it shows
  the newest view, never on a replay. Online and hotseat boards never set it.
- Every snapshot adds `forecast` (R3477000), the engine's `combatForecast(state, human)` (R3100000): what
  each of the human's legal attacks would do, as the board shows it, and whether the attackers that reach the
  enemy hero finish it. It reads nothing the human cannot see, and the tutorial's coach names its attacks by it
  (`tutorial/advice.ts`), so the client does no combat maths. Outside a lesson the board draws it too: while
  an attacker is selected or dragged, each legal target with an entry wears a label (`game/AttackOutcome.tsx`,
  `outcome-<target testid>`) with the damage dealt, the damage taken back, a skull on whichever dies and the
  struck-through shield mark for a broken Divine Shield, each unit a Cleave attack strikes beside it its splash
  (`outcome-splash-<card testid>`) and the hero a Trample attack reaches its overflow (`outcome-overflow-<hero
  testid>`, R4290000); the Show attack outcomes setting (`attackOutcomes`,
  on by default) hides it. A seat's 1v1 and Duos `view` frames carry the same field (`net.ts`,
  `duos/socket.ts`), and a watcher's never does.
- A puzzle's snapshot adds `canRewind: true` while its log holds an accepted action (R8355001). The puzzle
  board's Undo and Reset are off without it, so at the opening both are off.
- A claim's answer (`net/practice.ts`) carries `jlore` as the server paid it and `jloreCapped` (R1483000): when the daily Jlore cap held some back, the result dialog's line keeps the paid amounts and adds "Daily Jlore reached" (`practice/earning.ts`). It also carries the `tracks` the game moved and the `quests` it completed, which the result dialog plays (`economy/XpReveal.tsx`). A seed the server refuses (the account holds `PRACTICE_SEEDS_OPEN_MAX` open ones) leaves the game played as before, earning nothing.
- A question sequence's 60 seconds (Meditative+ #20 KY's Competition, R1563006) are the machine's: an answer carries `timers`
  (`PracticeTimer`, a delay in ms from the answer), the controller keeps each as a timeout and sends `timerFired` when it is
  due, and the machine answers Stop for the human. The prompt's countdown (`game/sequenceClock.ts`) only shows the seconds left.
- A game on a server seed decides under `PRACTICE_AI_CLOCK_MS` like every practice game: the server folds a claim's log and re-runs no AI move (R2560000, superseding R2208000).
- A free game in progress survives a reload (R668). After every answer the machine's `save` output is written
  to the worker's store by the driver, which never crosses to the page (the log names the AI's hidden cards); the
  controller remembers the setup when the game is dealt and forgets it when the game ends, and the
  route forgets it when the player leaves. A visit with no parameter that starts a game sends
  `{ type: "resume", config }`, and the machine folds the log back under the same nonces to the saved
  hash, with the AI's stream at its saved cursor, or answers `failed` and the route shows the setup.
  Only a `failed` marked `refused` (the machine will not fold the save, or this build cannot parse it)
  forgets the game; a worker, engine or IndexedDB that did not start leaves it, kept as `saved`, and the
  setup says it could not be opened just now (R8807000).
  A lesson is never kept, so only a lesson in progress asks before the page unloads.
- Keeping a free game is the player's choice when they leave it (R765). "Leave this game?" offers
  Save and leave beside Leave without saving: the first marks the remembered setup `saved`, and the
  next `/practice` shows the setup with a banner at its top (`routes/GameBanner.tsx`) whose Resume
  sends the same `resume`; the second forgets it. A reload while the player is in the game still
  resumes it at once, and starting any game from the setup or the lesson path ends the saved one.
  A Resume that is refused drops the game and says so; one that only fails keeps the banner (R8807000).
  The same lobby shows the live online game's banner (Rejoin) for a signed-in player in a match.
- A finished free game is kept for its replay (R768): when it ends the worker appends its config, log,
  catalog version, final hash and a summary to what is stored, so two tabs keep both (R8808000): the
  newest PRACTICE_REPLAYS_KEPT of them, but not a lesson, a dungeon run's fight (R2706000) or a game
  Glitch voided (R679). An Infinite Assault
  fight is kept with them, its summary naming its level and enemy (`assault`), and its result offers
  Watch the replay (R5125000). `{ type: "replays" }` answers the summaries, newest
  first, and folds none of them: each has `unavailable` set to `earlier_patch` when it was played on
  another catalog, or to `rules_changed` once opening it found that it no longer folds to its hash;
  `{ type: "replay", game, from, count }` answers a page of `{ step, turn, view }` in the seat the
  human played at each step (R677), and `total`, from the fold the worker holds of each of the last
  PRACTICE_REPLAYS_CACHED games opened. Both are refused while a game is in progress, a game that is
  unavailable is refused with its reason, and neither ever carries the log, the seed, the decks or a
  state. Nothing on screen sends them yet.
- The one exception is `debug`, which carries the raw state, the log, the decks, the handicaps and
  the dealt seats for spec 13's replay check. The core answers it only when `MODE !== "production"`,
  and the route sets `window.__jackiohPractice` under the same condition, like `window.__jackioh`.
- A practice game replays exactly from `(seed, decks, handicaps, lastBoards, dealt, sandbox, log)`: nonces are `h<n>` for the
  human and `a<n>` for the AI, counted over accepted actions only, and the AI draws from its own
  stream (`${seed}:ai`), never the match rng.
- A sandbox game (R923000, the setup's Sandbox box) is created with `sandbox: true`, the only game
  whose engine takes the `sandbox` action. The panel's tools are the human's acts, logged as `h<n>`;
  its "Hold the AI's turn" is one more `controller.setHold` reason. It records no statistics, brings
  and leaves no last board, and resumes only as a sandbox.
- The random deck is dealt, not built (R433): `createGame` is told the human's seat was dealt, so
  the human's deck pile lists only what they have been shown of it and a card back for the rest. A
  preset, a saved deck and a lesson's fixed deck are listed in full; the AI's seat is never dealt.
- URL params (all optional): `?seed=`, `?difficulty=easy|medium|hard`, `?deck=random|preset:<id>`
  (both together start a game at once), `?seat=p1|p2`, and `?pace=fast` for e2e, which a
  production build ignores.
- `vite.config.ts` sets `worker: { format: "es" }` for the module worker.
- The setup previews decks from the page's own catalog (`registeredCatalog()`, loaded by `EngineGate`
  before the route renders), so no worker boots before a game starts (#6060); the worker's
  `{ type: "catalog" }` stays for the replays screen.
- The AI's next step waits while anything on the board carries `data-animating`, while any
  element on the page carries `data-speaking` (Game marks its root while a voice line holds the
  audio engine's channel; a mark that is never cleared holds the AI for at most
  `PRACTICE_VOICE_HOLD_MAX_MS`), and while the showcase holds up the card the AI has just played
  (`data-showcase`, at most `PRACTICE_SHOWCASE_HOLD_MAX_MS`). `?pace=fast` waits for neither the
  voice nor the showcase. A dungeon fight's `FightScreen` holds the AI the same way, through
  `practice/aiTable.ts`; it has no `?pace=fast`. The controller's general form is `setHold(reason, held)`. The settings panel's "Reduce motion" gives the reduced pacing,
  as the media query does.
- A lesson in progress asks before a reload or a closed tab ends it (`beforeunload`), and the HUD's
  Menu leaves for the Play hub's Solo group (`/play#solo`, R4742000), asking first (Save and leave, or Leave
  without saving) while the game is on.

## Battlegrounds

`src/battlegrounds/` draws the hero pick, the shop, the augment pick, the find (#9260), the fight, its damage and the final
places (#9261; SPEC §18), and its online half: the door, the ranked queue, custom lobbies and the live game (#9262), with
its leaderboard and statistics (#9263). `/dev/battlegrounds` is a game against seven bots with no server, in the dev and e2e
builds only: `?seed=` makes the game the same each time, `?skip=9` starts at round 9's shop and `?cosmetics=1` dresses every
seat (`devLoadouts.ts`), the viewer's one way and the others' another.

- The mode shows only where `/api/auth/me` says `battlegroundsOpen: true` (R9262000). `net/battlegroundsOpen.ts` keeps the last answer for
  the Play hub, the command menu and chat links, and `BattlegroundsRoutes.tsx`, everything under `/battlegrounds` in one chunk, waits for one.
- `Door.tsx` is `/battlegrounds`: ranked, unranked while guest play is on, custom lobbies, a visitor's door (`SignedOutDoor`, R10421004) and the way to `HowToPlay.tsx`. Its queue is `net/liveGame.ts`'s, followed by
  the shell on every screen (R9262002). `CustomLobby.tsx` shares `lobby/shared.tsx` with the private lobby.
- `online.ts` is the `/ws/battlegrounds` client. The connection itself (backoff, nonces, close codes, another tab, coming back) is
  `game/gameSocket.ts`, which the 1v1 board's and Duos' sockets use too. `BattlegroundsRoute.tsx` holds it for `/battlegrounds/game/:id`, with the way out
  (R9262004) and the rating at the end (R9262001).
- `Leaderboard.tsx` is `/battlegrounds/leaderboard`, with the reader's own row above every page (R9263000). `Statistics.tsx` is
  its tab of `/stats` (`routes/statsRoute.tsx`, R10561000): one read holds a patch's figures for every tab (R9263002), `statsRows.ts` names, filters and sorts them and
  leaves a row with too few games its count alone (R9263001), and `YourStatistics.tsx` is the player's own tab, by its own read. Each
  page is a chunk of its own. They say where their numbers come from as "players' ranked games".
- No screen of a ranked game, nor any page about ranked games, may tell a bot from a person (R9262003): draw "Bot" only from `seat.bot`, which the server leaves out there.

- `store.ts` is what the screens read (`useBattlegrounds()`: the `BgView`, the clock's end, the round's fight, the last
  refusal) and call (`act`, `next`). It says nothing of who holds the lobby: `local.ts` does on the dev page, and is the only
  file that sees a `BgState`; the server does online.
- `moves.ts` turns a card and a place into an action, for a drag (`BgDrag.tsx`) and a tap alike. It pre-judges nothing: a
  move the rules refuse is sent, and the crate's sentence is shown. A target is any card the view's `targets` names, on the
  board, in the hand or in the shop, and a hand card pressed or let go on an occupied lane of its row asks for that lane.
- `ShopScreen.tsx` puts the shop's parts on one board (R9950000), each a file of its own in `shop/` with the sheet it needs:
  `table.ts` holds what they share, `TavernBar.tsx` the controls round `TavernKeeper.tsx` (the bartender's place), `ShopRow.tsx`,
  `Lanes.tsx`, `HeroSeat.tsx`, `HandRow.tsx`, `Purse.tsx`, and `ShopBar.tsx` the hint and the chosen card's buttons. `Note.tsx` is
  a mark's words, on a rest, a hold or the keyboard's focus. `shop.css` alone says where each part stands at each size.
  A round control there takes its width from its row's variable or its container, since WebKit misreads a percentage
  height with `aspect-ratio` on a later layout and sizes the width from what the control holds (#10156).
- `bartender/` is who stands there. `who.ts` is who: the same one in every lobby (R10344000), `remarks.ts` says
  what is worth a word, `keeper.ts` when it is said (R9954001), behind the cards on `useBattlegroundsSound`'s floor, and `quiet.ts` keeps
  the choice to quiet them (R9954002). Their words are `lines/<who>.json`, a line and its Chinese to each moment and card. After a
  change to one, the owner's computer speaks it again (`assets/voice/SOURCES.md`), and `node scripts/gen-voice.mjs --bartenders --takes <dir>`
  puts that take, `<key>.flac`, into `public/audio/bartender/` and `recordings.json`, under a cap of its own (R9954003, R10344001).
  `--bartenders --check` is what the tests run.
- `PuzzleTableContext` (`store.ts`), null in the mode, makes the shop and the fight a puzzle's (R9974000): `PuzzleParts.tsx` is the goal,
  the enemy and the next Refresh, `puzzle.css` where they stand, and `puzzles/bgPuzzleStore.ts` the store, a log the module plays again on
  each move. Raise `BgTable.rewinds` with any view that goes back, or the shop tells an undone buy as a sale.
- `shop/events.ts` reads what happened in the shop from the views before and after it. Sound and speech listen with
  `onShopEvent`; `motion.tsx` plays the same list, over a table that is right at once.
- `face.ts` makes a card's face from its entry (R9260002), and `content.ts` reads the content and the constants once.
- `wear.ts` says what a seat wears (R9962002): `BgTable.loadouts`, which the server froze (R9962000) and `online.ts` fills, or the
  defaults. The viewer's own seat wears it too, never the device's picks. A card for sale or on offer is under `PLAIN_LOADOUT`: with no
  `TheirCopy` above it a face counts every look as owned. The tavern's playmat is `game/table.css`'s, on `.bg-mat`. No full
  face under `BattlegroundsScreen` is full bleed, a fight's preview included (`FullFacesFramed`, `cards/fullArt.ts`), so its
  words and tribes stay.
- `playback.ts` plays a fight again from its input (R9261000) and `FightScreen.tsx` steps `Game` through the views, each in a
  time of its own (`Game`'s `maxViewMs`): `fight/pace.ts` makes the plan (R9952000) from `intensity.ts`, the number the music reads
  too, and from `fight/moments.ts`, what happens in each step. The input names the enemy's Traps, so nothing but those views may reach the
  screen. A fight that comes to another end than the host's is reported once and only its result is shown. Each view's `defs`
  define the fight's cards at `input.numbers`, so its stats are marked against the Battlegrounds card (R10022000).
  `stepsOf` gives a step in which nothing is seen to happen no time of its own, and keeps each event's cause, which the board's
  marks and links are drawn from (R10317002). A view holds its own step's events alone: the board is told every step, and the
  log is told from all of them through `LogStepsContext` (`game/logSteps.ts`, R10337000), so a skip or a slow page loses no line,
  and `Game` holds back the lines of what its board has yet to show (R10354002). `fight/moments.ts` reads what the board says over
  a Unit (R10354003), and `fight/held.tsx` puts the Unit in a Sack on the Sack (R10354004).
- What only the card game has stays off a fight's board (R10317000): the engine's side cleans the views
  (`crates/run/src/battlegrounds/combat/shown.rs`), and `FightScreen.tsx` sets `BoardModeContext` (`game/boardMode.ts`), which `Card`,
  `Log` and `CardShowcase` read. Its default is the card game, so a new difference between the two boards goes there, never by the page.
- `BattlegroundsMusic.tsx` holds the mode's music for as long as a game is on screen (R9953000). `modeMusic.ts` reads the moment
  off the store, and a fight's step off the page (`bg-battle`'s `data-step`, and `bg-fight` once it is over), so keep those three
  if you change `FightScreen.tsx`. `fightMusic.ts` turns the moment into a request, pure. `intensity.ts` is the one number for how
  intense a fight is at each step (R9953001): anything that follows a fight's shape reads it, and computes none of its own.
- `HeroPortrait.tsx` draws a hero everywhere: a bust of their own (`portraits/`, by hero id) in the card game's portrait frame, never
  their card's picture (#9951). `heroState.ts` picks its face (R9951000). A new hero needs a bust in `portraits/index.ts` and colors in
  `heroLooks.ts`; `e2e/cypress/component/battlegrounds-heroes.cy.tsx` fails if any two look alike at 32 pixels, and draws the sheet
  `docs/battlegrounds/hero-portraits.png` with `--expose shots=1`.
- Ten of its busts are the card game's heroes too (R10040001): `emotes/heroes/` maps each hero to its bust, its rarity, its entrance
  and a Mythic one's dressing (R10040002), and `emotes/favorite.ts` holds the account's favorite (R10040000). A new hero there needs a
  bust, colors in `emotes/portraitLook.ts`, a voice and five lines; `e2e/cypress/component/heroes.cy.tsx` fails if it looks like another
  at 44 pixels, and draws `docs/heroes/` with `--expose shots=1`.
- `fight/Finale.tsx` tells the damage on the fight's board (R9952001). `finale.ts` turns the host's parts into stars and beats, and
  timers alone tell the count; `flight.ts` only draws what flies. Nothing is added up: the parts are the crate's (R9261001).
  `FightResult.tsx` is the sum where there is no board; both draw the damage through `DamageCount.tsx`, so a watched fight and a
  skipped one read the same (#10557). `next()` says the fight was seen, once. With no time left it is all there at
  once (R10353000).
- Every motion of the mode starts through `animate` in `moving.ts`, which leaves out one the browser refuses (R10353000):
  `fight/ending.test.tsx` fails on an `Element.animate` anywhere else.
- `fight/Passage.tsx` is the motion between the tavern and its fight (R9952003): a copy of the screen that is left, over the one that
  comes. It finds both by the class names and test ids of the shop's and the board's parts.
- `bgLookup` (`face.ts`) hands the shared board the mode's words for the card game's ids, through `CatalogContext` (R9952002).
- `FinalScreen.tsx` is the viewer's place, and everyone's once the game is over (R9261002). `local.ts` plays the bots on a
  round at a time after the person is out, while a screen listens.
- `Spectator.tsx` is the screen of a viewer who is out of a game that goes on (R9939000): `table.watching`, which only `online.ts`
  fills, drawn by `WatchedShop.tsx` or the same `FightScreen.tsx` under a store of its own (`watchedStore`, which sends nothing),
  and the pop-up docked beside it. `SpectatorContext` holds the viewer's own seat, so the screens name the watched one. `BattlegroundsWatch.tsx` is the same
  screen for a friend's game (R9939001): `online.ts` with a `friendId` opens `/ws/watch`, and `NO_SEAT` is the viewer's seat. Each gives the fight its lines
  through `BoardLinesContext` (`useBattlegroundsSound`, or `useFightLines` where there is no shop). The dev
  page has no watching and keeps `FinalScreen.tsx`'s card. `e2e/cypress/component/battlegrounds-spectator.cy.tsx` measures it.
- The content reaches `t()` through variables, so `i18n.test.ts` walks it: a new unit, hero or augment needs its Chinese.

## Jlore Jlards

`src/jlards/` draws what the mode (SPEC §19, `docs/jlore-jlards.md`) adds to the duel's own `Game` and `Board`, wherever the view has
`jlards`: a duel's screen reads none of it. `JlardsRoutes.tsx` is everything under `/jlards` in one chunk.

- The mode shows only where the server has it open: `net/jlardsOpen.ts` keeps the last answer (`/api/auth/me`'s `jlardsOpen`, or
  `/api/jlards/constants`), as `battlegroundsOpen.ts` does (R10378000). Elsewhere its pages are missing ones, and no menu names it; a dev
  or e2e build always has the game against the AI. `net/queueModes.ts` says which modes a lobby or a challenge may offer now.
- `Door.tsx` is `/jlards`: ranked, or unranked for a visitor while guest play is on (`SignedOutDoor`, R10637000), the way to the AI, a private lobby (`lobby/LobbyPanel.tsx`), and the ways to `HowToPlay.tsx` and the
  leaderboard's `?ladder=jlards`. It queues as Battlegrounds' door does and leaves the wait to the shell. `HowToPlay.tsx` types no
  number: each is a `JLARDS_*` constant of `@jackioh/engine/config`.
- `/jlards/practice` is `routes/practice.tsx` with `page="jlards"`: the same worker, save, replays and claim, started by
  `JlardsSetup.tsx` with the deck choice `{ kind: "jlards" }` (R10376000). `?difficulty=` and `?seed=` start one at once; `?complexity=` picks its level.
- A game's complexity level (R10807001): `complexity.ts` has the levels' words, the last one picked and what a request says of it, and
  `ComplexityPicker.tsx` the picker (setup, challenge, lobby, rules page) and the line that tells a level somebody else picked. What a level
  has is the engine's `JLARDS_LEVELS`; in a game the board reads the view alone, which has no `radiantPrice` or `prophet` where there is none.
- `/dev/jlards?seed=42&turn=9` is one board: the engine plays both seats to that turn by a fixed script. Dev and e2e builds only.
- `Shop.tsx` and `ShopPile.tsx` are the shop. Where the board has its sidebar (`SHOP_DOCK_QUERY`) it stands in the log's place and the
  log opens over it; elsewhere it is a sheet its control bar button opens. A pile is one button: it sends the `buy` that `legal`
  lists, or says the engine's own reason. Nothing here works out a price or a refusal.
- The shop, the purse, the premove strip and marks and the deal's chips come in chunks of their own (`jlardsChunks.ts`), which a duel
  never asks for. The place each stands in loads with the board (`slots.css`, `slots.tsx`): a rule that moves the board or sizes a slot
  goes there, never in an entry's own sheet, so an entry that arrives moves nothing (`e2e/cypress/component/jlards-slots.cy.tsx`).
  The shop's button is the board's own (`slots.tsx`) and the sheet is drawn only while open, so where a game's mount warms
  nothing (Save-Data, #10802) the sheet's code comes on the first press.
- `Purse.tsx` stands where the duel draws its mana crystals: Valor, Prophet, Buys and mana. `cardLists.ts` groups the shop's two lists.
- `handDeal.ts` reads the draw that ends a turn as one run of events, so `game/animations.ts` plays it as one entry of at most
  `CHIP_BUDGET_MS`, and `HandDeal.tsx` flies its chips, and a purchase's, on the queue's signals.
- Everything a player does on the board goes through `dispatch` in `game/Game.tsx`: a click, a drag, a prompt's answer, a button and a
  purchase, and the queue of premoves stands there: on the other player's turn a move is queued instead of sent.
- Premoves (JJ9 of that document): `premoves.ts` is the queue, pure (queue, narrow, take back, run, stop with a reason);
  `usePremoves.ts` holds one a seat over the board and sends its moves as the turn starts; `Premoves.tsx` draws the strip
  and the numbered marks, which `Zone`, `Hand`, `ShopPile` and End turn place by their own testid. Nothing of it is in a
  view, a log or the socket.

## The tutorial

The practice lobby opens with the tutorial (SPEC §9.10, R290–R294, R320–R322, R2205000–R2205003,
R2434000–R2434003): five lessons on a path, each about one thing and each a practice game with two fixed
decks (the human's Training Grounds cards, the AI's Core cards), a fixed seed and seat, the tutorial
handicap on the AI seat (`AI_TUTORIAL`, the tier below Easy), and `TUTORIAL_HUMAN` on the human's, with
the pool hold on both in lessons 1–4 (`lessonHandicaps`). Lessons 2–4 had other ids before #2434:
`EARLIER_LESSON_IDS` reads `spells`, `traps` and `advanced` as the lesson in their place (R2434000). A lesson is a practice config whose `lesson` names it
(`tutorial/start.ts`), so the same worker, controller and board play it; the worker reads the
decks from `tutorial/lessons/<id>.ts` and nothing else the page sends changes them (R291).

```
src/tutorial/
  lessons.ts lessons/*.ts   each lesson as data: title, its Field Guide entries, seed, seat, both decks, pool hold, retry tip
  scripts/*.ts              each lesson's coach script: its moments, built with scripts/kit.ts (page only);
                            scripts/testkit.ts's lessonSuite is every lesson's test
  coach.ts                  the coach machine, pure: coachObserve per snapshot, ack, hint, display (R292, R314,
                            R2205000: moments, discoveries, escalating hints)
  discoveries.ts            the Field Guide's entries: each mechanic, its rule, and how the view shows it found
  steps.ts targets.ts       reads of the view and legal actions, step factories, anchors → board testids
  advice.ts                 the coach's own line (the next play, trade, hit or End turn), picked among the
                            engine's combat forecast of each legal attack (R3100000)
  tracker.ts                feeds every controller snapshot to the coach and holds the AI for `holdAi`
  Coach.tsx layout.ts       the ring round what it points at, and the bubble docked to a corner, never the middle of the
                            board (R2434003; a panel above the board on phones)
  TutorialPath.tsx          the lesson path at the top of the lobby (locked / open / done), with Hide / Show
                            tutorial (R322; its look in path-visibility.css)
  TutorialHud.tsx TutorialResult.tsx   the lesson's HUD (step counter, Field Guide, Leave tutorial) and its result
                            dialog, which names what the game did not show found (R314)
  FieldGuide.tsx            the Field Guide's button and dialog, from the HUD and the path's header (R2205002)
  progress.ts               completed lessons, the Hide/Show choice, and the Field Guide's found entries and the
                            lessons lost by a concede (the device's alone, R2205002, R2434002) in localStorage
                            `jackioh.tutorial.v1`, try/catch (R294),
                            and R321's merge with another copy (a union, the newest choice)
  accountSync.ts            an active account's copy (`GET`/`PUT /api/tutorial`, R320) kept level with the
                            device's (R321); the practice route mounts it
  harness.ts                test support only: a lesson played through the real core by a policy: coach,
                            coach-passive, autopilot, random or reckless (R293, R2205001)
  config.ts testids.ts devHandle.ts   the numbers, the testids (mirrored in e2e), `window.__jackiohTutorial`
```

- The coach reads the snapshot the page already holds (`view`, `legal`, `aiToAct`, and a lesson's
  engine `forecast` of its attacks, R3100000) and nothing else, and never sends an action (rule 7).
  `advice.ts` names the coach's own line by that forecast and computes no damage, Armor or shield itself. A step points at a board element by its testid and
  completes when the view shows it done. There is no Skip step, and nothing needs one (R314): only
  a tip or an `info` step holds the AI, and each shows "Got it"; an action step never holds it; a
  step expires after `TUTORIAL_STEP_TURNS_MAX` of the player's own turns (the lesson's `final` step
  ends with the game); and Leave tutorial is in the HUD throughout. Nothing strands a lesson.
- A `moment` step (R2205000) asks a question with nothing pointed at, and is done once the view
  shows the player found what it sets up (`discoveries.ts`, read from the fresh events, the view
  and the public catalog). Its hint escalates a level per own turn it stays unfound, or per Hint
  press: the nudge, then the pointed hint with its ring; past `TUTORIAL_MOMENT_TURNS_MAX` it
  retires. It never holds the AI. Each entry found for the first time shows a discovery bubble with
  Got it, unless a later lesson holds it (R2434001), and the tracker hands it to the device's Field
  Guide (`markFound`).
- A concede is the one way to lose a lesson (R2434002): the result says "You conceded. That counts
  as a loss.", and the path marks the lesson lost until it is won.
- The bubble adopts a new step only once the board has caught up (no `data-animating`), so it never
  points at a card the board has not drawn; a step or tip with `holdAi` holds the AI through
  `setHold("coach", …)` until its "Got it".
- `?lesson=<id>` starts a lesson at once (`&pace=fast` works as for practice); `?seed=` and
  `?seat=` never override a lesson's own. `window.__jackiohTutorial` (dev builds only) exposes the
  coach's display and the action its current step asks for, which spec 22 performs through the UI.
- `scripts/lesson-deal.ts <lessonId> [seed | --scan …]` prints a lesson's deal, which is how a
  lesson's seed is picked: `pnpm --dir apps/web exec tsx scripts/lesson-deal.ts basics`, after
  `sh scripts/build-wasm.sh` has written `src/wasm/pkg` (it loads the module from disk through
  `src/wasm/`, as `src/test/setup.ts` does).
- Progress lives on the device and, for an active account, on the account too (R320, R321). The
  device's copy is the one the page renders; `accountSync.ts` reads the account's once per visit,
  merges it in (the union of completed lessons, the newest Hide/Show choice by the time it was
  made), sends up what the account lacks, and after that sends each change as it happens. A request
  that fails changes nothing on screen and throws nothing; the next visit catches the account up.
  Signed out, pending or banned, nothing is sent at all.
- Hide tutorial (R322) sits in the path's header while a lesson is still to do and folds the path to
  one Show tutorial button in its place; focus moves to the button that undoes the press. The choice
  is stored with the progress, so it holds on the next visit and on the account; a finished path
  folds to its header by itself and offers no Hide.

## Regenerating the music

The music is composed as code (R631): `scripts/music/tracks.mjs` holds every track's score (card intros live in `scripts/music/intros/`), built
on the toolkit in `compose.mjs` and `theory.mjs`. That means keys, tempos, progressions,
arrangements, and melodies, the station tracks' on one shared motif. `scripts/gen-music.mjs` turns each score into MIDI,
renders it with FluidSynth and the FluidR3 GM SoundFont, and encodes it with ffmpeg to stereo AAC at
44.1 kHz and 80 kbps. The tracks are committed with `src/audio/music-manifest.json`, so CI never
renders. After editing a score, run `pnpm --filter @jackioh/web gen:music` on a machine with
`fluidsynth`, `ffmpeg` and the SoundFont (Debian or Ubuntu: `apt install fluidsynth
fluid-soundfont-gm ffmpeg`); with any of them missing it exits 2.

- It renders only the tracks whose input hash changed: the MIDI, the render and post settings, and
  the encoding.
- It deletes orphan files, rewrites the manifest, and fails if the set passes `MUSIC_BUDGET_BYTES`.
- `--only <id>` renders one track, and `--force` renders everything.
- A looping track's file holds its intro, one pass of the body, and a short tail. The loop points
  live in the manifest. The renderer crossfades into the audio before the loop's start, ending 0.1 s
  before the loop's end, and copies the loop's start from there to the file's end. So the jump is
  sample-exact even for a decoder that keeps AAC's 48 ms of encoder priming.
- A track may be several stems that play in step (R9953001, `scripts/music/battlegrounds.mjs`): they lie one after another in its
  file, each with its own loop, and the manifest's `stems` says where. They share the tempo, meter and intro, and each body is a
  whole number of the track's `turn`, in bars. One gain is set from the stems' sum, or one for each where they never sound
  together (`apart`). A request's `stems` sets their gains, and a change lands on the beat.
- `node apps/web/scripts/gen-music.mjs --check` needs no renderer, runs anywhere, and is what
  `music-assets.test.ts` calls.
- Each track is fetched under its manifest hash (`/audio/music/<id>.m4a?v=<hash>`), so Cloudflare caches
  it for a year (`/audio/*`, #4393) and a browser returns to it without re-validating.
- Record a new track's source in `assets/music/LICENSES.md`. A station switch or a card's intro is an entry in
  `src/audio/music-cards.json`, and the music system needs no change for it. No card plays a theme (R822000).
  A Legendary's or Mythic's intro is also its play sting (R3332002): with dynamic music off or the music at zero, its
  first `MUSIC_STING_S` play on the effects bus instead, and the shared `entrance` sting plays only for one with no intro.
- A card's intro (R1352, R5827000) is a score in `scripts/music/intros/`'s `INTRO_CARDS`: the card's facts as the catalog printed them, its `family` and
  its `tune`, from which `introSpec` derives the rest (key, tempo, meter, motif and answer from the id; instruments,
  accompaniment and modes from the family; the set's glint; a Mythic's shimmer). Each family builds it in an idiom
  of its own, its forces, opening and ending listed in R5825000 (the shared orchestral fanfare of R2722000 survives
  only in the epic station's family), its music ending on a bar line (R631), all FluidR3's (no other SoundFont).
  `scripts/music/intros/README.md` says how to add a family. A Legendary's file runs at most 9 s and every Mythic's longer, to 12 s at most. It renders as a sting
  with a 1.2 s faded tail (`tail`, `post.fadeOutS`), its loudness measured over the file it keeps
  (`post.loudnessOverFile`); a track without those fields renders exactly as before. A Legendary or Mythic added to a
  set that ships needs its row in `intros/cards/<family>.mjs`, its `intro` in `music-cards.json`, a render and a license row:
  `music-assets.test.ts` refuses a shipped one without them.

## Regenerating the voice lines

Every card's sounds are in `src/audio/card-audio.json5` (R655), a JSON5 file edited by hand, whose
header explains it: a `voices` bank, an `effects` bank (a procedural recipe from `sfx.ts` at its own
`pitch` and `gain`, which renders nothing), and `cards`, in catalog order with each card's name in a
comment beside its id, where each hook (`play`, `attack`, `death`, `cast`, `trigger`, and R5188000's
recurring `startOfTurn`, `endOfTurn`, `whenever`, `activate`, `hurt` and `hit`, and R5189001's
recurring `onPlayHook`, `whenAttacks`, `afterAttack`, `afterAttacked`, `allyAttacked`, `allyAttack`,
`startOfGame`, `entersHand` and `delayed`, each sounding at its `hookResolving`; `CARD_HOOKS` in
`constants.ts`) gives a voice line (its `voice`), an `effect` (or a list of effects, played in order,
each `EFFECT_SEQUENCE_GAP_MS` after the last ends), or both — a `trigger` (R1088) gives a voice for a
non-empty list of lines, one of which plays when the runner starts the `summoned` entry the card
caused, any other hook's line may be a pool, a list one line of which plays each time (keyed
`<id>-<hook>`, `<id>-<hook>2` and on), and an `emotes` section gives each portrait's voice (R644). The words the
lines speak are not in it: they are each card's `voice` and the portraits' `emotes` in
`crates/cards/card-text.yaml` (#2498), which `cargo test -p jackioh-tools --test export_card_text`
writes into `src/audio/voice-text.json`. The build turns the file into plain data (#9418,
`json5-tables.ts`, the effects tables' too), so a syntax error or a key written twice fails the build,
the dev server and the tests; `soundTables.ts` joins the two (`withVoiceText`) and checks them against
the catalog at load, naming the path of any mistake. The voice files are generated from its lines and
committed, so CI never runs a synthesizer. Each voice names its backend (R501, R5526000). Every
voice in the bank is `backend: "kokoro"`: Kokoro-82M (Apache-2.0, `assets/voice/SOURCES.md`), a
`blend` of at least two of its English voice packs by whole weights summing to 100 (never one pack
alone, never `af_sky`), an `accent` (`us` or `uk`), a `speed`, a pitch shift in `semitones` and an
ffmpeg `filter` chain. `scripts/kokoro-speak.py` speaks each line; `gen-voice.mjs` trims, pitches and
filters it, levels it to -20 LUFS (its peak at most -2 dBFS), speeds a line past 3.85 s up to fit, and
encodes it to mono AAC at 22050 Hz and about 32 kbps. A sound word the phonemizer would spell out
("Bzzt") is spoken as `scripts/kokoro-spoken.json5`'s phonemes. The renderer keeps its first two
backends, macOS `say` (the default when a voice names none) and Windows SAPI (`backend: "sapi"`,
`System.Speech` shaped by `ffmpeg`), which no shipped voice uses. After editing a line or a voice, run
`pnpm --filter @jackioh/web gen:voice` on any OS with ffmpeg and a Python 3.10 to 3.12 that has
`scripts/kokoro-requirements.txt` (`JACKIOH_KOKORO_PYTHON` names one off the `PATH`); with no
synthesizer at all it exits 2. A whole re-render takes about 45 minutes on a laptop's CPU. It
renders only the keys whose input hash changed and whose backend this machine has, reports a stale
key of another backend as needing it, deletes orphan files, rewrites `src/audio/voice-manifest.json`
(each file's hash, its bytes and its length in `ms`, read from its MP4 header), and fails if the set
passes `VOICE_BUDGET_BYTES` (37 MiB since R5222002, 32 MiB since R5188001, 24 MiB since R3596000, 16 MiB since R1884000, 12 MiB since R1448; 6 MiB from R501) or a line runs past 4 s. `--only <defId>` limits it to one card,
`--force` renders everything this machine can again, and `--masters <dir>` also writes each Kokoro line
it renders as a 16-bit 24 kHz WAV in that directory, which is never committed. Commit the manifest
together with `public/audio/voice/`. With no synthesizer at hand, push a commit whose message holds
`[gen:voice]` with the lines' changed files (a push that changes none of the workflow's `paths:` starts
nothing, #7262), or run the `voice` workflow by hand: GitHub's macOS runner renders any `say` lines,
its Windows runner any SAPI ones and a Linux runner the Kokoro ones, each committing what it rendered
back to the branch, and a Linux job runs `--check` on the result (`.github/workflows/voice.yml`,
R1448, R5526000).
`node apps/web/scripts/gen-voice.mjs --check` needs no synthesizer, runs on any OS and is what the
asset test calls; it also holds each voice's recipe to the rules above and each entry's `ms` to its
file's header; `--catalog <file>` checks the lines against another catalog. A line must stay
flavour text: `voice-lines.test.ts` enforces the word limits (four words for every line added since
`census-baseline.json`, R5188001) and bans rules words, and no line added since then repeats another
word for word (#5192). At runtime a file
missing from the manifest falls back to the browser's `speechSynthesis`, with the voice's `web`
pitch and rate. The sound tables load with the first sound, not with the page. The client fetches ahead
every line of the cards a view has named, then unseen cards' `play` and `cast` lines up to
`VOICE_PREFETCH_MAX_BYTES` (R9521000), and any other line as it is spoken. Each voice line is
fetched under its manifest hash (`/audio/voice/<key>.m4a?v=<hash>`), so Cloudflare caches it for a
year (`/audio/*`, #4393) and a returning player's browser keeps it without conditional requests.

## The engine as WebAssembly

Since v0.3.0 the engine, the card scripts, the AI and the validator are Rust (`crates/`), and the
client runs them as one WebAssembly module (`crates/wasm`, its README the binding list). JSON
strings go in and out; the state is an opaque JSON object the client hands back on every call.

- `scripts/build-wasm.sh` builds the module into `src/wasm/pkg/` (gitignored). It adds the
  `wasm32-unknown-unknown` target and downloads the pinned `wasm-bindgen` CLI only when they are
  missing, and cargo rebuilds only what changed. The package's `pre` scripts run it, so `dev`,
  `build`, `build:e2e` and `test` always load a fresh module.
- `src/wasm/index.ts` is the module's only caller. `main.tsx` starts `loadWasm()` at boot (on `/` a little later,
  When `/` loads it, below), and its
  `EngineGate` holds every screen that calls the engine until it resolves (#778; a puzzle's board waits
  in `puzzles/LazyPuzzleBoard.tsx` instead, R9337000; the deck builder
  calls the validator synchronously), the practice worker awaits it before its first message, and
  `test/setup.ts` loads it synchronously for jsdom, on a test file's first call (#9033). A card's face is worked out by the module (#3106),
  so a screen that does not wait for it (the landing, the shop, `/replays`) draws a face only through
  `useEngineReady` or `WhenEngineReady` (`src/wasm/`), the way the landing's fan, "Your table" showcase and
  the shop's pack reveal do; `routes/engine-gate.test.tsx` holds the landing to it with a played game's stats.
  A failed load shows `EngineFailedNotice` in the face's place, whose Try again asks again in every reader
  (`useEngineLoad`, #7429); a reader with a plain stand-in (`useEngineReady`) keeps it.
  A failed load at `EngineGate` keeps a public page's own words (R10434000): `main.tsx` takes the static page's text out of
  `#root` before the first render (`net/staticPage.ts`), the gate draws it around the notice (`shell/StaticPageText.tsx`),
  and lets it go once the engine is in. Google's renderer depends on it: Googlebot documents a 2 MB limit on each file it
  fetches, far under the module, so never put a public page's title or text behind the engine alone.
  The scene kits and both recipe tables load in a chunk beside the module (#4222:
  `src/cards/art/sceneLoader.ts`), and with them the painters of the Stinkyscape, Stinkyscape+ and Training Grounds
  pictures and of the Starships (#9112: `svg.ts` reads them through `scene.ts`'s `scenePainters`) and the Mythics' dioramas
  (#3499, `cards/art/dioramas/table.ts`; `net/first-load.test.ts` keeps both out of the entry's graph): `EngineGate` and `useEngineReady` wait for both before a face draws,
  and a unit test that imports `cards/art/scene.ts` has the tables installed (`src/test/`, above). The cosmetic offers (`COSMETIC_OFFERS`, each
  version's offered cards, `wire/generated/cosmeticOffers.ts`) load in the same step from a chunk of their
  own (#4714, `loadCosmeticOffers` in `cards/versions.ts`, whose offer queries throw before they are in): the
  shop's route chunk and the ownership read (`cards/ownedFullArt.ts`) await them too, and a unit test that
  imports `cards/versions.ts` has them installed. `main.tsx` starts the module's download at boot on every route but `/` with a low Fetch Priority
  (`startWasmLoad`), so the route's own chunks come first; a screen that awaits the engine shares that one
  download and never fetches it again. The download fails with no headers in `ENGINE_DOWNLOAD_TIMEOUT_MS`,
  or if body and compile are not done `ENGINE_LOAD_TIMEOUT_MS` after its start (R9520000): no idle wait here,
  since reading a `clone()` of the response to watch it slowed the load. A sound file's wait is an idle one
  (`net/fetchWithTimeout.ts`, `readArriving`). The full-screen art view imports the music player when it opens, never
  with the faces that open it (`cards/FullScreenArt.tsx`). The sound-effect recipes load the same way
  (#4428: `src/audio/sfxLoader.ts`): `main.tsx` starts them off the first paint beside the page-wide
  sound, and the engine's `unlock()` is the backstop, never behind the module; a sound asked for
  before they land is skipped silently, and a unit test that imports `sfxLoader.ts` has them installed. The
  flavour sidecar loads in a chunk beside the module too (#4435, `src/cards/flavour.ts`): no screen
  waits for it, and an inspect view opened before it arrives gains its line when it does.
- When `/` loads it (R9647000, `src/wasm/engineStart.ts`; `/zh-cn` is the same screen). The boot turns on two holds
  (`src/wasm/bootHold.ts`), which are off on every other route, in unit tests and in the practice worker:

  | File | Starts on `/` at the first of |
  |---|---|
  | The engine's module and the scene tables | painted and idle (the `load` event, two frames, then `requestIdleCallback` within `ENGINE_IDLE_TIMEOUT_MS`, or `ENGINE_IDLE_FALLBACK_MS` where a browser has none); a press or key anywhere, or a pointer or focus on a link or button; leaving `/`; anything that calls `loadWasm()` |
  | The sound tables | the first gesture (the audio engine's `unlock()`); intent toward a screen that plays (`prefetchRoute`); leaving `/` |
  | The Chinese card tables | the reader's language being Chinese; leaving `/` |
  | The flavour lines | a card opened; leaving `/` |

  `loadWasm()` never waits on a hold: it starts the one download and releases it, so Play pressed early loads the
  engine at once and the fan joins that download. Until its cards are in, the fan is its one card back.
- `src/routes/chunks.tsx` is the one map `main.tsx` draws its screens from (#2116, R2116000):
  `watchRouteIntent` listens for pointer, focus and touch intent on links and `data-route`
  buttons and prefetches each route's code once per page load, and the Practice, Play and match
  screens also call `loadWasm()`; engine routes also start `loadSceneData()` beside it (#4222).
  Save-Data turns it all off, a production build has no dev
  chunk, and a screen whose code is already in shows no fallback.
- `src/game/currentCatalog.ts` is the current catalog every screen with no game of its own reads (SPEC
  §9.4, R163, #1378): `currentCatalog()`, the module's registered definitions and compiled-in version,
  and `currentCatalogLookup()`, the board's names over them, each built once. The landing fan, the
  command menu, the lost card, the Almanac, the stats page, the hero portraits, the sound tables and
  the art helpers read it too (#4180: the entry chunk carries no catalog of its own). No screen asks
  `GET /api/catalog`; `game/currentCatalog.test.ts` fails a client file that names it.
- `src/wire/` keeps every import the client had when these packages were TypeScript working
  unchanged: `@jackioh/shared` is the generated wire types plus hand-kept helpers, `@jackioh/engine`
  and `@jackioh/ai` are typed functions over the module, `@jackioh/engine/config` and
  `@jackioh/server-config` are the generated Rust constants, `@jackioh/validator` the validator,
  `@jackioh/cards` the catalog and its version (read from `crates/cards/patches/patches.json`), and
  `@jackioh/cards/catalog.json`, `flavour.json`, `chinese.json` and `chinese-terms.json` the files in
  `crates/cards` (the second and third generated from its `card-text.yaml`, #2498, each with a `"//"`
  entry that `flavour.ts` and `chinese.ts` drop).
- The generated files (`src/wire/generated/`, `engineConfig.ts`, `serverConfig.ts`; among the first,
  `generated/cosmetics.ts` is the server's cosmetics registry, the card slots, the deck slots and the full arts, R1295000, R1297000, R1313000, `generated/cosmeticNames.ts` their names, which `cards/cosmeticNames.ts` alone reads into a sentence and the first load leaves out, #3499, and `generated/cosmeticOffers.ts` beside it each version's offered cards, R2725001, #4714) are written by
  `cargo test --workspace --features jackioh-engine/testkit,jackioh-engine/ts`; CI fails when they
  differ from what is committed, so a Rust change that moves the wire commits them in the same change.
- Three files hold a game's state, and nothing else imports the engine's game functions: `game/engine.ts`
  (hotseat's port), `practice/driver.ts` (the practice worker's game, and the only caller of the AI's
  `decide`) and `duos/DevDuosRoute.tsx` (the Duos dev hotseat's `DuosState`, opaque, through the WASM
  Duos bindings, which only the normal module carries), with `tutorial/harness.ts` for tests.

## Player-facing words

Every word the client shows a player follows [`WRITING.md`](WRITING.md), the client's voice guide.
`src/writing.test.ts` holds what a machine can check of it: no word from its list in a sentence the
client shows (a string or JSX text in a source that `src/i18n/zh-CN.json` translates), no curly
apostrophe there or in a dictionary key, and no straight double quote there. Its glossary sets
sentence case, one name per page, one verb per action, and bans arrow characters in translations,
held by guards against Title Case labels outside their allowlist. The site and its images carry
no tagline (#4653): where a sentence is needed, write a plain description of the game, and do
not add one back. The one exception (#9229, R9229000) is the `<title>` of `/`, `JackiOh: 1v1 card
game in your browser`, which the owner allows for search engines only: it is in `index.html` and
`documentTitleFor("/")` (with its `zh-CN.json` entry), and nowhere else, not `og:title`, the manifest,
`og.png`, the wordmark, a heading or any copy a player reads on the page.

## Internationalisation

The client supports multiple reader languages (`src/i18n/`). English and Simplified Chinese are compiled in; every other one is data alone (R9596000). `LOCALES` (`src/i18n/i18n.ts`) lists them: `es` (R9602000), `pt-BR`, `id`, `zh-TW`, `ja`, `ko`, `th`, `vi`, `tr` and `fr` are on, and `de`, `it` and `ru` are `hidden`. The words each language uses are in the [translation guide](../../docs/i18n.md). To add one of them:

1. Write its sentences in `src/i18n/<tag>.json`: a key of `zh-CN.json` to the words, or to `{ "one": …, "other": … }` where they agree with a number, with the plural forms `Intl.PluralRules` names for the language.
2. Write its card words in `crates/cards/languages/<tag>.yaml`: `terms` (the frame's words and templates, and under `spellings` the other ways the card texts write a glossary term, which is how a keyword is found and printed bold, R10101000), `sentences` (what a face or the game log says around a card: the keys of `crates/shared/data/zh-CN.json`, the glossary's rules, the short forms and the long texts) and `cards` (each id's `name`, `base`, `radiant` and `previews`). `crates/tools/tests/fixtures/language.yaml` is a small one to copy from.
3. Run `cargo test -p jackioh-tools --test export_card_text`. It checks the file, stamps each entry with the English it translates (`from`) and writes `<tag>.json` beside it; run it again and commit both. After a card's English changes, the same command leaves that entry's faces out (its whole entry, when the name changed) until someone translates it and deletes the old `from`. `cargo jackioh translations` lists what each language lacks or has out of date (R9599000).
4. Run `pnpm --dir apps/web test src/i18n`, which holds the sentences to their keys. A language that is on also needs every sentence of `crates/shared/data/zh-CN.json`, which `cargo test -p jackioh-scans r10100000` checks (R10100000).
5. When it is ready for players, delete its `hidden: true` and add its tag, the starts of the browser's tags that mean it, and its sentence to `public/old-browser.js` (R9591000), whose test fails on a switched-on language with no line there. The language button, the settings, the browser's match, the stored choice and the offer to its countries (below) all follow from deleting `hidden`. Then check it on a phone and a desktop: `e2e/cypress/component/languages.cy.tsx` measures a sample of it (Room for a language, below).

A file may be short: what is missing reads in English. A language not listed also needs its countries and the offer's words in `src/i18n/offerTable.ts` (it does not compile without them), a line in `LOCALES` (its name, short name, day format and the starts of the browser's tags that mean it) and a variant of `Locale` in `crates/shared/src/face/types.rs`, whose generated type `cargo test -p jackioh-shared --features ts,jackioh-engine/testkit` writes. Only a language's own reader downloads its files (`src/i18n/languages.ts`), which hands the card words to the lists (`cards/chinese.ts`) and to the module (`load_language`).

What a card face prints is `jackioh-shared`'s (#3106), in the reader's words (`crates/shared/src/face/`), and `cards/model.ts` passes the reader's tag with every call. The client draws the spans the face model returns (`cards/RulesText.tsx`) and words none of them. The game log's lines are `jackioh-shared`'s too (#3108, `crates/shared/src/log/`): `game/logLines.ts` asks the module for a line for each event of a view, and `game/Log.tsx` draws them and keeps the history of the lines it was shown (R745). The English strings remain inline wrapped in `t()`, and missing translations fall back cleanly to English. A finished sentence with no exact entry here is asked of the module (`{ call: "sentence" }`, handed to `t()` by `cards/model.ts`), whose table every engine and script sentence is in (R10100000); only then is it matched to a `{name}` key of `src/i18n/`. That fallback is for the engine's and the server's sentences: every literal sentence the client wraps in `t()` (a string, a template with no substitutions, either branch of `t(cond ? "a" : "b")`, or either operand of `??`/`||`) has an entry in `src/i18n/zh-CN.json`, an identity entry when it reads as written, and `src/i18n/i18n.test.ts` (R711000) fails on one that has none, naming its file and line. Words that reach `t()` through a variable instead — the option labels and details in `game/modeText.ts` on both faces, the `ANOMALIES` names, the mark words, `DrawOffer`'s texts, the card settings' fields and the board-names options, `CardList`'s default order — are walked the same way by a second R711000 test that fails naming the table and the value; a new table feeding `t()` joins that walk in `i18n.test.ts`.

The language button (`src/i18n/LanguageButton.tsx`) stays only until the device has settled on its language (R1916000): `localStorage["jackioh.locale.settledVisits"]` counts the boots, every language change and the settings' reset set it back to 0, and from the third unchanged boot the button leaves the top bar while settings' Language row stays. The board draws none at all (R7329000): its language is the settings' Language row. The button opens a menu of `SHOWN_LOCALES` (R9598000), each name with its own `lang` and in `--font-system`, so none fetches a web font.

Room for a language (R9598000). `src/fonts.css` gives each `[lang]` its font stacks and its line rules: `--line-floor`, the least line height its marks need, and `--word-break` and `--line-break`. A new `line-height` under 1.5 on words the client prints is written `max(<number>, var(--line-floor, 0))` (`src/typescale.test.ts` fails on one that is not), and a part of the page in another language than the page's carries its `lang`; a card's comes from `flaggedLang` (`cards/model.ts`), or from `FlaggedName` (`cards/FlaggedName.tsx`) for its name inside a sentence. `src/test/stretched.ts` is a made-up language about 35% longer than English, and `e2e/support/room.ts` `expectRoomInStretched` draws a screen in English and then in it and fails on any words that are newly cut, spilled or over others, and on any left in English. A screen whose labels change belongs in one of its specs (`languages`, `deckbuilder-layout` and `shop-screen`).

A first-time English reader is offered their country's language (R9600000). `net/languageOffer.ts` decides when (nothing chosen, the browser's best match English, English shown and no other language owed, on Home alone), asks the Worker's `GET /api/country` once after the first paint (`net/countryPath.ts`; the dev server and `vite preview` have no such route, so nothing is offered there), and loads the row (`src/i18n/LanguageOffer.tsx`) with its countries and words (`offerTable.ts`) only when there is something to offer. `MenuShell`'s status row draws it, after the live game and the queue search. The words are not `t()`'s: their language is not loaded yet. Yes or the ✕ is kept in `localStorage["jackioh.locale.offerAnswered"]`, which settings' reset leaves.

A language can also come with the address (R9232000): `/zh-cn/…` opens in Chinese whatever the device chose and saves nothing. `net/navigate.ts` reads the path without the prefix, so no screen learns of it (`currentPath`, `plainPathOf`), and `net/addressLanguage.ts`, which `main.tsx` calls at boot, drops the prefix in place when the language becomes another one. `net/head.ts` `alternatesFor` names each pair in `hreflang`, for `static-pages.ts` and for `writeHead`.

A browser's own page translation swaps text nodes for elements, and React then fails beside one that is gone, so the live screens refuse it (R9586000): `net/navigate.ts` `isLivePath` names them, their `main` carries `translate="no"`, `game/Game.tsx` puts it on every board, and `shell/NoTranslate.tsx` puts it on `body` for what is portalled out. A new screen that updates while it is read goes in `isLivePath`, and `shell/MenuShell.test.tsx` lists it. Every other screen stays translatable. Where text that changes sits beside a part that comes and goes, give it an element of its own holding one string (one template, separator included): React then writes it whole, past a translator's swap. `test/translatedPage.ts` imitates the swap for a test.

A language's card tables load with its language: `LOCALES["zh-CN"].load` awaits `loadCardTables()` (`src/cards/chinese.ts`) beside the dictionary, and `EngineGate` and `useEngineReady` load them best-effort beside the module, so a Chinese reader's first paint and a flagged view's first face are already Chinese (R711000, R1301, #4180). Until they arrive every lookup falls back to English, as `t()` does for a missing entry, and a tables-chunk failure never bricks a gated screen: readiness is the module alone. `src/net/first-load.test.ts` holds the entry chunk to it: no Chinese card name inside, and a gzip budget the tables never enter. A language that does not load as the page opens is tried again behind the English page (R9564000): `net/addressLanguage.ts` `bootLocale` owns the waits and the wake, `i18n.ts` what is still owed. The dictionary and the two card tables load through `src/i18n/importOrFetch.ts`, which fetches a file's own address once its `import()` has failed, since some browsers remember the failure, and keeps the first such fetch to succeed, so later switches download nothing.
