// The registry touchTitles.test.ts holds every hover `title=` on every screen to: one entry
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
  { file: "game/Board.tsx", expr: "offerDrawText.title", path: "bubble", why: "the Offer draw control while a declined offer blocks it is a dead button, so its wrapper (BadgeBubble, class control-tap) takes the tap and opens the title's turns-left words in a bubble; board.css lets the press through the disabled button on a touch screen" },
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
  { file: "cards/inspect/ComplexityRating.tsx", expr: "t(\"From the card's current script\")", path: "bubble", why: "a caveat on the complexity words of the detail view and the inspect sheet; a tap on the words opens it in a bubble beside them (useBubble)" },
  { file: "assault/fight/UpgradeTray.tsx", expr: "label", className: "assault-boost-tray__open button-secondary", path: "printed", why: "the button prints its label, and the tap opens or closes the tray it names; the aria-label carries the same words" },
  { file: "audio/AudioToggle.tsx", expr: "label", path: "desktop-only", why: "an icon-only mute toggle named by its aria-label; the tap switches the sound on or off" },
  { file: "auth/Username.tsx", expr: "name", className: "username", path: "desktop-only", why: "a gap not yet closed: the bdi prints the name, but a long name is cut with an ellipsis (username.css, max-width with text-overflow), so the full name is hover-only" },
  { file: "dungeon/fight/ArtifactTray.tsx", expr: "label", className: "artifact-tray__open", path: "desktop-only", why: "an icon-only tray toggle named by its aria-label; the tap opens the artifact list" },
  { file: "dungeon/map/MapGraph.tsx", expr: "label", className: "dungeon-run-map__node", path: "desktop-only", why: "a map node whose tap walks there when live, or opens its tile; the printed name, enemy and tier name what it is" },
  { file: "dungeon/map/RunDisplay.tsx", expr: "name", className: "dungeon-run-card", path: "printed", why: "the face prints the card's name; the title names it for hover" },
  { file: "duos/CardActions.tsx", expr: "t(PING_LABEL[kind])", className: "duos-ping-wheel__ping", path: "printed", why: "on a touch screen (pointer: coarse) each wheel button prints its ping's words under its glyph (the label in duos.css), so a touch sender reads it before the tap sends it; a mouse reads them on the title" },
  { file: "duos/DuosRoute.tsx", expr: "t(\"Time left in this round\")", className: "clock turn-mechanism-clock duos-clock", path: "printed", why: "the clock digits print the seconds; the title says what the round clock counts" },
  { file: "economy/JlorePill.tsx", expr: "t(\"Jlore shop\")", className: "jlore-pill", path: "desktop-only", why: "a link whose tap opens the shop it is named for; the count prints beside the coin" },
  { file: "emotes/Portrait.tsx", expr: "t(\"Health\")", className: "hero-health", path: "printed", why: "the number prints on the portrait's badge; the title names what it counts" },
  { file: "emotes/Portrait.tsx", expr: "t(\"Hero armor\")", className: "hero-armor", path: "printed", why: "the number prints on the portrait's badge; the title names what it counts" },
  { file: "emotes/PortraitPicker.tsx", expr: "t(\"{name} — {flavour}\", {name, flavour: t(PORTRAITS[portrait].flavour)})", className: "portrait-pick", path: "desktop-only", why: "the tile prints the portrait's name and the tap picks it; the flavour line rides on hover only" },
  { file: "emotes/PortraitPicker.tsx", expr: "t(\"Hero portrait: {name}\", {name: readerName(def)})", className: "portrait-current", path: "desktop-only", why: "the toggle prints Portrait and the tap opens the picker, whose tiles print every portrait's name" },
  { file: "emotes/PortraitPicker.tsx", expr: "t(EMOJI_LABEL[emote])", className: "emote-item emote-emoji-pick", path: "desktop-only", why: "a glyph-only emoji button named by its aria-label; the tap previews it before it is picked" },
  { file: "emotes/ui.tsx", expr: "t(EMOJI_LABEL[emote])", className: "emote-item emote-emoji-pick", path: "desktop-only", why: "a glyph-only emoji button named by its aria-label; the tap picks the emote it names" },
  { file: "i18n/LanguageButton.tsx", expr: "t(\"Language\")", path: "desktop-only", why: "the button shows the current locale's short name and the tap switches to the next; the aria-label spells the switch out" },
  { file: "inbox/InboxBell.tsx", expr: "t(\"Inbox\")", className: "inbox-bell top-bar-button top-bar-button--round", path: "desktop-only", why: "a bell whose tap opens the inbox; the waiting count prints beside it and the aria-label names the state" },
  { file: "lobby/LobbyScreen.tsx", expr: "t(\"Host\")", className: "lobby-seat__crown", path: "desktop-only", why: "a crown glyph beside the host's name; the hover title and the aria-label name the seat it marks" },
  { file: "practice/FightStages.tsx", expr: "t(\"Main menu\")", className: "control control-practice-menu", path: "desktop-only", why: "the control prints Menu and the tap opens it" },
  { file: "rank/RankCrest.tsx", expr: "words", className: "rank-crest", path: "desktop-only", why: "a tier emblem whose art shows the tier and whose studs and frame lines show the division; the words name both, in the title and the aria-label" },
  { file: "rank/StreakFlame.tsx", expr: "words", className: "streak-flame", path: "printed", why: "the count prints beside the flame; the title names the ranked streak it counts" },
  { file: "replay/ReplayToolbar.tsx", expr: "shortcutTitle(t(\"Back a turn\"), SHORTCUTS.replayBackTurn, hints)", path: "desktop-only", why: "an icon-only replay step named by its aria-label; the tap steps and the shortcut hint is for a keyboard" },
  { file: "replay/ReplayToolbar.tsx", expr: "shortcutTitle(t(\"Back a step\"), SHORTCUTS.replayBackStep, hints)", path: "desktop-only", why: "an icon-only replay step named by its aria-label; the tap steps and the shortcut hint is for a keyboard" },
  { file: "replay/ReplayToolbar.tsx", expr: "shortcutTitle(t(\"Forward a step\"), SHORTCUTS.replayForwardStep, hints)", path: "desktop-only", why: "an icon-only replay step named by its aria-label; the tap steps and the shortcut hint is for a keyboard" },
  { file: "replay/ReplayToolbar.tsx", expr: "shortcutTitle(t(\"Forward a turn\"), SHORTCUTS.replayForwardTurn, hints)", path: "desktop-only", why: "an icon-only replay step named by its aria-label; the tap steps and the shortcut hint is for a keyboard" },
  { file: "replay/ReplayToolbar.tsx", expr: "t(\"To the start\")", path: "desktop-only", why: "an icon-only replay transport button named by its aria-label; the tap does it, and the title only repeats the label" },
  { file: "replay/ReplayToolbar.tsx", expr: "playing ? t(\"Pause\") : t(\"Play\")", path: "desktop-only", why: "an icon-only replay transport button named by its aria-label; the tap does it, and the title only repeats the label" },
  { file: "replay/ReplayToolbar.tsx", expr: "t(\"To the end\")", path: "desktop-only", why: "an icon-only replay transport button named by its aria-label; the tap does it, and the title only repeats the label" },
  { file: "routes/Rematch.tsx", expr: "ranked ? undefined : t(\"Ranked games only\")", path: "printed", why: "the note under the buttons prints the same reason when the match is not ranked" },
  { file: "routes/series.tsx", expr: "deckStanding(deck)", className: "play-trio-deck series-deck", path: "bubble", why: "the picked row prints your pick in place of its standing: a tap on it opens the title's standing words in a bubble beside it (useBubble in routes/series.tsx) and a tap elsewhere closes it" },
  { file: "routes/cardText.tsx", expr: "t(\"Every card prints its text on its face, with no full art\")", path: "desktop-only", why: "the toggle prints Show card text and the tap switches every card between face and text; the title spells out what the mode does" },
  { file: "routes/landing.tsx", expr: "t(\"Quests\")", className: "landing-quests-bookmark", path: "desktop-only", why: "a bookmark whose tap opens the quest list; the held count prints beside it and the aria-label names the state" },
  { file: "routes/landing.tsx", expr: "t(\"News\")", className: "landing-news-bookmark", path: "desktop-only", why: "a bookmark whose tap opens the news list; the unclaimed count prints beside it and the aria-label names the state" },
  { file: "routes/practice.tsx", expr: "t(\"Main menu\")", className: "control control-practice-menu", path: "desktop-only", why: "the control prints Menu and the tap opens it" },
  { file: "routes/stats.tsx", expr: "sortDir === \"asc\" ? t(\"Ascending\") : t(\"Descending\")", className: "stats-sort-dir", path: "desktop-only", why: "an icon-only toggle whose arrow shows the direction; the tap switches it" },
  { file: "routes/stats.tsx", expr: "nextWindow ? t(\"Newer patch ({patch})\", {patch: patchName(nextWindow)}) : t(\"Newer patch\")", className: "stats-patch-step", path: "desktop-only", why: "an icon-only patch step named by its aria-label; the tap steps to the named patch and does nothing at the ends" },
  { file: "routes/stats.tsx", expr: "previousWindow ? t(\"Older patch ({patch})\", {patch: patchName(previousWindow)}) : t(\"Older patch\")", className: "stats-patch-step", path: "desktop-only", why: "an icon-only patch step named by its aria-label; the tap steps to the named patch and does nothing at the ends" },
  { file: "routes/stats.tsx", expr: "t(\"Find a patch\")", className: "stats-patch-step stats-patch-search", path: "desktop-only", why: "an icon-only button named by its aria-label; the tap opens the patch search" },
  { file: "routes/stats.tsx", expr: "competenceTitle(competenceOf(card.id))", path: "printed", why: "the cell prints the grade; a tap on the row or card opens the drill-down, which prints the same AI competence words (DrillDownCompetence in routes/stats.tsx prints competenceTitle)" },
  { file: "routes/stats.tsx", expr: "t(\"S needs a nerf and F a buff: S is above the band and sure of it, F below it and sure of it, and A to D are the band's quarters\")", className: "stats-th stats-th--sortable", path: "desktop-only", why: "a gap not yet closed: the header's tap sorts the tier column, but the band's meaning is hover-only" },
  { file: "routes/stats.tsx", expr: "t(\"50% plus how far drawing the card moves its deck's win rate beyond the average card's, counted only as far as its games bear out\")", className: "stats-th stats-th--sortable", path: "desktop-only", why: "a gap not yet closed: the header's tap sorts its column, but the figure's meaning is hover-only" },
  { file: "routes/stats.tsx", expr: "t(\"Decisiveness: how far playing a card typically moves your chance of winning, one way or the other; ± is the swing itself, not a margin of error. A typical card: {typical}.\", {typical: decisivenessText(tiers?.decisiveness)})", className: "stats-th stats-th--sortable", path: "desktop-only", why: "a gap not yet closed: the header's tap sorts the decisiveness column, but what the ± swing means is hover-only" },
  { file: "routes/stats.tsx", expr: "competenceTitle(null)", className: "stats-th stats-th--sortable", path: "printed", why: "the header's tap sorts the column; its explanation is the first sentence of the words the drill-down prints for any card (DrillDownCompetence prints competenceTitle)" },
  { file: "routes/stats.tsx", expr: "competenceTitle(competenceOf(card.id))", className: "stats-td", path: "printed", why: "the cell prints the grade; a tap on the row or card opens the drill-down, which prints the same AI competence words (DrillDownCompetence in routes/stats.tsx prints competenceTitle)" },
  { file: "settings/SettingsButton.tsx", expr: "t(\"Settings\")", path: "desktop-only", why: "a gear whose tap opens the settings; the aria-label names it" },
  { file: "shell/MenuShell.tsx", expr: "label", className: "menu-shell__item", path: "desktop-only", why: "an icon link whose tap navigates, named by its aria-label; the rail prints the label under the icon only below 601px and above 1024px, and from 601 to 1024px the label is visually hidden (menu-shell.css), so the title is its only visible form" },
  { file: "stats/CardStatsBlock.tsx", expr: "competenceTitle(competence)", className: "inspect-stats-metric-label", path: "desktop-only", why: "a gap not yet closed: the metric prints AI competence and its value, but what lowered it is hover-only" },
  { file: "stats/CardStatsBlock.tsx", expr: "t(\"Decisiveness: playing this card typically moves your chance of winning by {value}, one way or the other; ± is the swing itself, not a margin of error. A typical card: {typical}.\", {value: decisivenessText(stat.decisiveness), typical: decisivenessText(typical)})", className: "inspect-stats-metric-label", path: "desktop-only", why: "a gap not yet closed: the metric prints Decisiveness and its value, but what the ± swing means is hover-only" },
  { file: "stats/CreatedPanel.tsx", expr: "title", className: "stats-th stats-th--sortable", path: "desktop-only", why: "SortHeader's pass-through to its th; the header prints its column label and the tap sorts it, and each caller's title= is registered at its own call site (a forwarding tag in COMPONENT_TITLES)" },
  { file: "stats/CreatedPanel.tsx", expr: "competenceTitle(competenceOf(card.id))", path: "printed", why: "the cell prints the grade; a tap on the row (onOpen is openDrillDown) opens the drill-down, which prints the same AI competence words (DrillDownCompetence in routes/stats.tsx prints competenceTitle)" },
  { file: "stats/CreatedPanel.tsx", expr: "t(\"Decisiveness: how far playing a card typically moves your chance of winning, one way or the other; ± is the swing itself, not a margin of error. A typical card: {typical}.\", {typical: decisivenessText(tiers?.created?.decisiveness)})", path: "desktop-only", why: "a gap not yet closed: the header's tap sorts the decisiveness column, but what the ± swing means is hover-only" },
  { file: "stats/CreatedPanel.tsx", expr: "competenceTitle(null)", path: "printed", why: "the header's tap sorts the column; its explanation is the first sentence of the words the drill-down prints for any card (DrillDownCompetence prints competenceTitle)" },
  { file: "stats/CreatedPanel.tsx", expr: "competenceTitle(competenceOf(card.id))", className: "stats-td", path: "printed", why: "the cell prints the grade; a tap on the row (onOpen is openDrillDown) opens the drill-down, which prints the same AI competence words (DrillDownCompetence in routes/stats.tsx prints competenceTitle)" },
  { file: "stats/PlainText.tsx", expr: "t(\"Every card prints as plain text, with no face\")", path: "desktop-only", why: "the switch prints Plain text and the tap toggles it; the title spells out what the mode does" },
  { file: "stats/RunningPanel.tsx", expr: "iterationTitle()", count: 2, path: "desktop-only", why: "a gap not yet closed: the row prints the version and the header sorts the column, but what a new number or letter means is hover-only" },
  { file: "stats/RunningPanel.tsx", expr: "t(\"Decisiveness: how far playing a card typically moves your chance of winning, one way or the other; ± is the swing itself, not a margin of error. A typical card: {typical}. Versions played before games recorded their turns have none.\", {typical: decisivenessText(typical)})", path: "desktop-only", why: "a gap not yet closed: the header's tap sorts the decisiveness column, but what the ± swing means is hover-only" },
  { file: "stats/StatsSwitch.tsx", expr: "title", className: "stats-switch", path: "desktop-only", why: "the switch prints its label and the tap toggles it; the plain-text toggle registers its call site (a forwarding tag in COMPONENT_TITLES)" },
  { file: "tabs/Segmented.tsx", expr: "option.title", path: "desktop-only", why: "the buttons print their labels and the tap picks the view; the challenge dialog prints the live refusal under the control, but the stats running-view explanation rides on hover only" },
  { file: "together/FriendMenu.tsx", expr: "t(\"More for {name}\", {name})", className: "friend-menu__button", path: "desktop-only", why: "an ellipsis button named by its aria-label; the tap opens the member's menu" },
  { file: "together/FriendsButton.tsx", expr: "t(\"Friends\")", path: "desktop-only", why: "a button whose tap opens the friends drawer; the waiting count prints as a badge when there is one and the aria-label names the state" },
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
  { tag: "ConfirmLeaveMatch", where: "the dialog's h2 heading (passed to Dialog's printed title)" },
  { tag: "ControlButton", forwards: true, where: "the board's control passes it to its button's hover title; Board.tsx registers each call site" },
  { tag: "Board", where: "the dungeon leaderboard's printed h2 heading and aria-label" },
  { tag: "DeckPreview", where: "the practice deck preview's printed h3 title" },
  { tag: "Dialog", where: "the dialog's h2 heading" },
  { tag: "GameBanner", where: "the banner's printed h2 title" },
  { tag: "Group", where: "the audio settings group's printed h3 heading (aria-labelledby)" },
  { tag: "PassiveList", where: "the dungeon run panel's printed h3 heading" },
  { tag: "PickerTitle", where: "the picker's printed heading" },
  { tag: "Section", where: "the printed section heading (the patch notes', the collection's and the dev tools' own)" },
  { tag: "SortHeader", forwards: true, where: "the stats table passes it to its own th hover title; the stats panels register each call site" },
  { tag: "StackSheet", where: "the pile sheet's heading and aria-label" },
  { tag: "StatsSwitch", forwards: true, where: "the stats switch passes it to its own button's hover title; the plain-text toggle registers its call site" },
  { tag: "TileSection", where: "the dungeon tile's printed h3 heading" },
  { tag: "Toast", where: "the toast card's printed title (R7325000)" },
  { tag: "VersionDrillDown", where: "the drill-down's dialog heading (passed to Dialog's printed title)" },
];
