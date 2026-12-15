// The registry touchTitles.test.ts holds every hover `title=` of the board and the card faces to: one entry
// per tooltip, naming how a player on a touch screen, who has no hover, reads the same words. Plain data, no imports,
// so a reviewer reads it as a table.
//
// To add a tooltip, add one line to TITLES (the test's failure message prints it, ready to fill in).
// A `file` is relative to this folder's parent (`src/`), an `expr` is the `title=` attribute's expression with its
// whitespace collapsed (touchTitles.test.ts's `normalise`), and `count` says how many times the file repeats it.
// `className` tells two sites with one expression apart (the element's literal `className`).
//
// `path` is one of:
// - "bubble": a tap opens the words in a bubble (useBubble, BadgeBubble, bubblePlacement). A `BadgeBubble` element
//   is a bubble by what it is, so its `title=` needs no line here, only its `note`, which the test checks.
// - "press": a press on the greyed control reports its reason on the board and sends nothing.
// - "printed": the words (or the number they name) are on screen in text, with no hover needed.
// - "sheet": a long press opens the inspect sheet, which spells the same words out.
// - "desktop-only": a hover is the only reader, by design or by a gap not yet closed; `why` says which.
// `why` is required, and names the concrete symbol or file a reviewer can check.

export type TouchPath = "bubble" | "press" | "printed" | "sheet" | "desktop-only";

export type TitleEntry = {
  file: string;
  expr: string;
  count?: number;
  className?: string;
  path: TouchPath;
  why: string;
};

export const TITLES: readonly TitleEntry[] = [
  { file: "game/ActivateControl.tsx", expr: "why === null || cooling !== undefined ? t(\"Activate: {ability} ({uses})\", {ability: props.label, uses}) : t(\"Activate: {ability} — {why}\", {ability: props.label, why})", path: "press", why: "a greyed press is reported: the card's click handler turns it into the engine's reason on the board and sends nothing; the aria-label carries the same words" },
  { file: "game/AttackOutcome.tsx", expr: "note", count: 2, path: "desktop-only", why: "the forecast marker shows only while a target is hovered, a state a finger never makes; its aria-label carries the words for a reader" },
  { file: "game/Board.tsx", expr: "infinite === true ? t(\"Mana: infinite\") : t(\"Mana {current}/{max}\", {current: formatNumber(mana.current), max: formatNumber(mana.max)})", path: "printed", why: "the mana text prints current/max, or the infinity sign, beside the crystals" },
  { file: "game/Board.tsx", expr: "browsable && hoverPreviews ? undefined : named", path: "sheet", why: "a browsable pile's tap opens its list in the inspect sheet under its title; a pile no tap can open (the opponent's deck, an empty pile: Board.tsx passes browse only for your own deck, listsAny) renders through BadgeBubble, whose note carries the same name, count and Fatigue words, while .pile-label stays hidden on phone layouts (board.css) by design" },
  { file: "game/Board.tsx", expr: "title", path: "printed", why: "ControlButton's pass-through to its button; each caller's title= is registered at its own call site (a forwarding tag in COMPONENT_TITLES)" },
  { file: "game/Board.tsx", expr: "offerDrawText.title", path: "printed", why: "the Offer draw control while a declined offer blocks it: the label prints the short form 'Draw blocked (n)', the title spells out the turns" },
  { file: "game/Board.tsx", expr: "t(\"Game log\")", path: "desktop-only", why: "an icon-only phone toggle whose aria-label names the action and whose tap shows or hides the log" },
  { file: "game/Card.tsx", expr: "settings.hoverPreviews && panelHover ? undefined : label", path: "sheet", why: "a face-down card's label; dropped when hover previews are on, and a long press opens the inspect sheet either way" },
  { file: "game/Card.tsx", expr: "settings.hoverPreviews && panelHover ? undefined : cardTitle(face.name, unit, card)", path: "sheet", why: "the card's name line; dropped when hover previews are on, and a long press opens the inspect sheet either way" },
  { file: "game/Card.tsx", expr: "t(UNREVEALED_NOTE)", path: "sheet", why: "on a phone's backrow the tag's word is visually hidden and only the eye shows (facedown.css, @container max-width 88px); a long press opens the inspect sheet, whose subject carries the same note (UNREVEALED_NOTE)" },
  { file: "game/Card.tsx", expr: "t(REVEAL_AT_NOTE)", path: "sheet", why: "the badge is a placed plate on the card's top edge (facedown.css .reveal-at-badge) that ellipsizes on a narrow card; a long press on your own unrevealed card opens the sheet, whose note carries the timing as a second line (noteDetail, REVEAL_AT_SHEET with REVEAL_AT_LABEL), from the owner's own revealAt only" },
  { file: "game/Card.tsx", expr: "label", path: "press", why: "a greyed switch is no disabled button: its press reaches onClick, which reports the engine's reason on the board and sends nothing" },
  { file: "game/ChoiceCard.tsx", expr: "mark.label", path: "bubble", why: "a tap on the glyph opens the set's name in a bubble beside it (useBubble) and stops there, so the option is not picked" },
  { file: "game/FieldBadges.tsx", expr: "wordsOf(keyword)", path: "sheet", why: "a keyword mark stacked beside a phone's field card; a long press on the card opens the inspect sheet, whose face prints the keywords" },
  { file: "game/FoldedKeywords.tsx", expr: "list", path: "bubble", why: "the +n chip is a button whose tap opens the full list in a bubble (useBubble)" },
  { file: "game/FormatPicker.tsx", expr: "formatLabel()", path: "printed", why: "the badge prints the format's own name; the title adds only the word for what it is" },
  { file: "game/Hero.tsx", expr: "side === \"you\" ? t(\"{name}: click for emotes, hold to inspect\", {name: portraitName}) : t(\"{name}: click for the mute, hold to inspect\", {name: portraitName})", path: "desktop-only", why: "names the click and the hold this button already takes, which a tap and a long press are; the aria-label carries the words" },
  { file: "game/Hero.tsx", expr: "power.usedThisTurn ? usedTitle(power) : undefined", path: "sheet", why: "the opponent's power tag: a tap or a hold opens the power's rules in the inspect sheet; its used mark is drawn" },
  { file: "game/Hero.tsx", expr: "live ? undefined : title", path: "sheet", why: "a power that cannot fire takes the tap on its wrapper, which opens the power's rules in the inspect sheet" },
  { file: "game/Hero.tsx", expr: "title", path: "sheet", why: "the power's name and cost are printed on the button; a power that cannot fire opens its rules in the inspect sheet on a tap" },
  { file: "game/HeroTray.tsx", expr: "t(\"{count} more effects\", {count: formatNumber(hidden)})", path: "bubble", why: "the +n chip is a button whose tap opens the hidden effects in a list opened with useBubble" },
  { file: "game/Marketplace.tsx", expr: "listed === undefined && offer.reason !== undefined ? t(offer.reason) : undefined", path: "press", why: "a greyed Buy still receives its press: it opens the offer's reason in a status line under the row" },
  { file: "game/Marketplace.tsx", expr: "t(\"Marketplace\")", path: "desktop-only", why: "a control named by its icon; the title says what the tap opens, and the tap opens it" },
  { file: "game/MatchMenu.tsx", expr: "t(\"Match menu\")", path: "desktop-only", why: "a control named by its icon; the title says what the tap opens, and the tap opens it" },
  { file: "game/ModifierBadge.tsx", expr: "label", path: "bubble", why: "the badge is a button whose tap opens its whole label in a bubble (useBubble)" },
  { file: "game/ModifierList.tsx", expr: "t(\"Active modifiers\")", path: "desktop-only", why: "the chip prints a count beside its icon and its tap opens the panel of every active modifier" },
  { file: "game/Prompt.tsx", expr: "props.over === true ? t(OVER_BUDGET) : undefined", path: "printed", why: "a card the budget cannot take is greyed, its pick is ignored, and the '(spent) of (limit) spent' line above the cards is printed" },
  { file: "game/StarscapeMap.tsx", expr: "label", path: "desktop-only", why: "the map's own summary of where the seat stands; each node inside it opens its reward in a bubble" },
  { file: "game/TradeControl.tsx", expr: "live || reason === undefined ? undefined : t(reason)", path: "press", why: "a greyed Trade still receives its press: it reports the reason to onRefused, which the board shows, and sends nothing" },
  { file: "game/craft/CraftEditor.tsx", expr: "hint(takes ? keywordPriceText(row.kind) : t(\"A {type} cannot take {keyword}\", {type: typeName(recipe.type), keyword: keywordName(row.kind)}))", path: "press", why: "a greyed keyword block still receives its press: it shows the reason in a status line under the row and changes nothing" },
  { file: "game/craft/CraftEditor.tsx", expr: "hint(hatPriceText(row.hat))", path: "printed", why: "the block prints its price after its name" },
  { file: "game/craft/CraftEditor.tsx", expr: "hint(verbPriceText(row.verb))", path: "printed", why: "the block prints its price after its name" },
  { file: "game/deckbuilder/DeckCosmeticsPicker.tsx", expr: "t(\"Deck cosmetics\")", path: "desktop-only", why: "a control named by its icon; the title says what the tap opens, and the tap opens it" },
  { file: "game/deckbuilder/DeckHistory.tsx", expr: "t(\"Deck history\")", path: "desktop-only", why: "a control named by its icon; the title says what the tap opens, and the tap opens it" },
  { file: "game/deckbuilder/DeckSidebar.tsx", expr: "title", path: "desktop-only", why: "the tile's problem or conflict is styled on the tile (a flag and a border); the words are in the hover title and the aria-label" },
  { file: "game/deckbuilder/DeckWorkshop.tsx", expr: "label", count: 2, path: "desktop-only", why: "the row's name is cut at the rail's width; the title gives it whole" },
  { file: "game/deckbuilder/DeckWorkshop.tsx", expr: "t(\"Duplicate {deck}\", {deck: label})", path: "desktop-only", why: "an icon-only button named by its aria-label; the tap duplicates the deck" },
  { file: "game/deckbuilder/DeckWorkshop.tsx", expr: "shortcutTitle(t(\"Undo\"), SHORTCUTS.undo, hints)", path: "desktop-only", why: "an icon-only button whose action is its glyph; the title's keyboard shortcut hint is for a keyboard" },
  { file: "game/deckbuilder/DeckWorkshop.tsx", expr: "shortcutTitle(t(\"Redo\"), SHORTCUTS.redo, hints)", path: "desktop-only", why: "an icon-only button whose action is its glyph; the title's keyboard shortcut hint is for a keyboard" },
  { file: "game/deckbuilder/FilterBar.tsx", expr: "excluded ? excluding : title", path: "printed", why: "Chip's pass-through to its button; an excluded chip prints a minus and the struck label, and each caller's title= is registered at its own call site (a forwarding tag in COMPONENT_TITLES)" },
  { file: "game/deckbuilder/FilterBar.tsx", expr: "t(\"({cost}) Cost\", {cost: bucket})", path: "printed", why: "the cost chip prints its bucket number inside a group whose 'Cost' label is printed; the title only spells the pair out" },
  { file: "game/deckbuilder/FilterBar.tsx", expr: "sort.dir === \"asc\" ? t(\"Ascending\") : t(\"Descending\")", path: "desktop-only", why: "an icon-only toggle: the arrow glyph shows the direction and the title spells the word" },
  { file: "game/deckbuilder/FilterBar.tsx", expr: "ownedUnavailable ? ownedReason : undefined", className: "db-owned", path: "printed", why: "the ws-cap-note paragraph beside the filter (DB_FILTER_OWNED_REASON) prints the same reason, so a touch player reads it without hover" },
  { file: "game/deckbuilder/PoolGrid.tsx", expr: "t(\"Add to {deck}\", {deck: deck.deckName})", path: "desktop-only", why: "an icon-only plus button named by its aria-label; the tap adds the card" },
  { file: "game/showcase/CardShowcase.tsx", expr: "t(costPhrase(showing.play.cost))", path: "printed", why: "the face-down cost is printed on the card back; the title names what the number is" },
  { file: "cards/CardFace.tsx", expr: "chip.title", path: "sheet", why: "the tuned-keyword chip prints its sign and word; the inspect sheet lists each tuning change in words (StateNotes)" },
  { file: "cards/CardFace.tsx", expr: "mark.label", path: "sheet", why: "a set glyph; a long press opens the inspect sheet, whose face-identity lines spell the set's name (StateNotes' set line, from the same setMarkOf label)" },
  { file: "cards/CardFace.tsx", expr: "label", path: "printed", why: "the Embiggened cost is printed beside the gem, and the card's text labels that version by its premium" },
  { file: "cards/CardFace.tsx", expr: "t(\"Element {element}\", {element: t(face.element)})", path: "printed", why: "the element's word is printed on the face" },
  { file: "cards/CardFace.tsx", expr: "tooltip", path: "sheet", why: "the whole rules text, shown only while the box may be clipped and hover previews are off; the inspect sheet prints it whole" },
  { file: "cards/CardFace.tsx", expr: "chip.text === chip.full ? undefined : chip.full", path: "sheet", why: "a crowded tag row prints each tag short; a long press opens the inspect sheet, whose face-identity lines spell the row's full words (StateNotes' tags line, gated on a shortened chip)" },
  { file: "cards/CardMarks.tsx", expr: "t(words.text)", path: "sheet", why: "on a face-down back Card.tsx draws CardMarks with its text span visually hidden (marks.css); the long press opens FaceDownSheet, which lists each view-passed mark in words (MarkState, the line StateNotes prints on a face-up card, R437)" },
  { file: "cards/CardStates.tsx", expr: "badge.words", path: "sheet", why: "a state badge is a glyph; the inspect sheet spells each state in words (StateNotes)" },
  { file: "cards/CardStates.tsx", expr: "folded.map((badge) => badge.words).join(listSeparator())", path: "sheet", why: "the +n of folded state badges; the inspect sheet spells every badge in words (StateNotes)" },
  { file: "cards/CardStates.tsx", expr: "t(PILE_WORDS)", path: "desktop-only", why: "a pile-depth button named by its aria-label; its tap opens the pile sheet" },
  { file: "cards/MinionFace.tsx", expr: "wordsOf(keyword)", path: "sheet", why: "a keyword mark on the unit's face; the inspect sheet's face prints the keywords" },
  { file: "cards/MinionFace.tsx", expr: "folded.map(wordsOf).join(join)", path: "sheet", why: "the +n of a face that is not the board's own card (a preview or the inspect sheet), which prints the keywords in its rules text; the board's card opens FoldedKeywords instead" },
  { file: "cards/MinionFace.tsx", expr: "t(\"Element {element}\", {element: t(face.element)})", path: "printed", why: "the element's word is printed on the face" },
  { file: "cards/MinionFace.tsx", expr: "t(\"Vanilla: its text is gone\")", path: "sheet", why: "on a phone's minion the stamp's word is hidden and only a \"V\" shows (cards.css, @container cardface max-width 72px); the inspect sheet's larger face prints the word and the in-play text, which reads these same words" },
  { file: "cards/MinionFace.tsx", expr: "t(SICK_WORDS)", path: "sheet", why: "a long press opens the sheet, which spells why a unit cannot attack (StateNotes prints face.attackReason); the engine sends that only for your own unit on your turn (view_for.rs attack_reason_of), so Card.tsx's sheetFace falls back to SICK_WORDS for any sick unit (UnitView.sick is public, R849000) and never copies another unit's reason" },
  { file: "cards/ProficiencyStamp.tsx", expr: "label", path: "bubble", why: "a drawn stamp whose level is told by its shape; a tap on it opens its name in a bubble beside it (useBubble)" },
  { file: "cards/RulesText.tsx", expr: "span.title", className: "cf-tuned", path: "sheet", why: "a number a buff or nerf changed; the inspect sheet lists each tuning change in words (StateNotes)" },
  { file: "cards/RulesText.tsx", expr: "span.title", className: "cf-value", path: "bubble", why: "the value is printed in braces after its formula; a tap on it opens what it counts in a bubble beside it (useBubble)" },
  { file: "cards/Tallies.tsx", expr: "tallyWords(tally)", path: "sheet", why: "the pill prints a short count; the inspect sheet spells each tally in words (StateNotes)" },
  { file: "cards/inspect/CardDetail.tsx", expr: "t(\"From the card's current script\")", path: "desktop-only", why: "a caveat on the complexity words printed beside it; it has no tap path" },
  { file: "cards/inspect/StateNotes.tsx", expr: "t(\"From the card's current script\")", path: "desktop-only", why: "a caveat on the complexity words printed beside it; it has no tap path" },
];

// A capitalised tag's `title` is that component's prop: `where` says where the words go. A tag with `forwards: true`
// passes it to a hover `title` on its own element, so each call site's `title=` is held to TITLES like a lowercase
// element's (the component's pass-through is registered there too). Each tag must still carry a `title` somewhere,
// or the test calls the line stale.
export const COMPONENT_TITLES: readonly { tag: string; where: string; forwards?: boolean }[] = [
  { tag: "BackLink", where: "the top bar's printed page title" },
  { tag: "CardListPreview", where: "the hover list's heading" },
  { tag: "CardListSheet", where: "the list sheet's heading and aria-label" },
  { tag: "Chip", forwards: true, where: "the deckbuilder chip passes it to its own button's hover title; FilterBar.tsx registers each call site" },
  { tag: "ControlButton", forwards: true, where: "the board's control passes it to its button's hover title; Board.tsx registers each call site" },
  { tag: "Dialog", where: "the dialog's h2 heading" },
  { tag: "PickerTitle", where: "the picker's printed heading" },
  { tag: "StackSheet", where: "the pile sheet's heading and aria-label" },
  { tag: "Toast", where: "the toast card's printed title (R7325000)" },
];
