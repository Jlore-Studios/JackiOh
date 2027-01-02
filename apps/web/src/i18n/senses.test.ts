// R9596000: a translated line says what its Chinese line says. An English word with two senses (a "draw" is a tie or a
// card taken) is settled by the Chinese beside it, so each row below names the Chinese words of one sense and the
// Korean ones that sense is written with. A language that wants the same check adds its own rows.

import { CATALOG } from "@jackioh/cards";
import type { CardDef } from "@jackioh/shared";
import { describe, expect, it } from "vitest";

import chineseTerms from "../../../../crates/cards/chinese-terms.json";
import koCards from "../../../../crates/cards/languages/ko.json";
import glossary from "../../../../crates/shared/data/glossary.json";
import shortForms from "../../../../crates/shared/data/short-forms.json";
import sharedChinese from "../../../../crates/shared/data/zh-CN.json";
import esInterface from "./es.json";
import type { Dictionary, Entry } from "./i18n.ts";
import koInterface from "./ko.json";
import ruInterface from "./ru.json";
import zhInterface from "./zh-CN.json";

const KO = koInterface as Dictionary;
const KO_SENTENCES = koCards.sentences as Readonly<Record<string, string>>;
const KO_GLOSSARY = koCards.terms.glossary as Readonly<Record<string, string>>;

const words = (entry: Entry): string => (typeof entry === "string" ? entry : Object.values(entry).join(" "));

/** A sentence without its placeholders, whose names (`{deck}`, `{keyword}`) are no words of it. */
const bare = (text: string): string => text.replace(/\{[^{}]*\}/g, "{}");

const RULES: ReadonlyMap<string, string> = new Map(
  glossary.entries.map(({ id, rule }) => [rule, (chineseTerms.glossary as Record<string, { rule?: string }>)[id]?.rule ?? ""]),
);

/** What a sentence says in Chinese: the interface's words, the shared ones or a glossary rule's. */
function chinese(english: string): string {
  const found = (zhInterface as Dictionary)[english] ?? (sharedChinese as Dictionary)[english];
  return found === undefined ? (RULES.get(english) ?? "") : words(found);
}

interface Line {
  readonly english: string;
  readonly chinese: string;
  readonly korean: string;
}

const LINES: readonly Line[] = [...Object.entries(KO_SENTENCES), ...Object.entries(KO), ...Object.entries(KO_GLOSSARY)].map(
  ([english, korean]) => ({
    english,
    chinese:
      chinese(english) || (chineseTerms.glossary as Readonly<Record<string, { label?: string }>>)[english]?.label || "",
    korean: words(korean),
  }),
);

interface Row {
  /** The English word, read outside placeholders. */
  readonly english: RegExp;
  /** The Chinese words of this sense; a row without them has one sense. */
  readonly chinese?: RegExp;
  readonly says: RegExp;
  readonly never?: RegExp;
  /** The lines that say it another way, each with its reason. */
  readonly except?: Readonly<Record<string, string>>;
}

/** The English words with more than one sense. */
const SENSES: readonly Row[] = [
  { english: /\bdraws?\b/i, chinese: /平局|和局/, says: /무승부|무\b|무$|^무/, never: /뽑/ },
  {
    english: /\bdr(?:aws?|awn|ew|awing)\b/i,
    chinese: /抽/,
    says: /뽑/,
    never: /무승부/,
    except: { "targets are drawn at random while a Mayor acts": "a target is chosen, not a card taken" },
  },
  { english: /\bposition/i, chinese: /表示/, says: /표시/, never: /위치/ },
  { english: /each of your turns/, says: /내 턴/, never: /매 턴/ },
  {
    english: /\bactivate/i,
    chinese: /激活|发动/,
    says: /발동/,
    except: { "finish signing up to activate this account": "an account is switched on, not a card's ability used" },
  },
  { english: /\btriggers?\b/i, chinese: /触发/, says: /실행|작동/ },
  { english: /\bruns?\b/i, chinese: /探险/, says: /원정/, never: /탐험/ },
  { english: /expedition/i, says: /탐험/, never: /원정/ },
  { english: /\bboards?\b/i, chinese: /场|棋盘/, says: /보드/, never: /전장/ },
  { english: /Battlegrounds/, says: /전장/ },
  {
    english: /\btokens?\b/i,
    chinese: /代币/,
    says: /교환권/,
    never: /토큰/,
    except: { "Warhero Tokens are worth {value} Credits": "a Token card, though its Chinese line has the voucher's word" },
  },
  { english: /\btokens?\b/i, chinese: /衍生/, says: /토큰/, never: /교환권/ },
  { english: /\btokens?\b/i, chinese: /令牌/, says: /토큰/, never: /교환권/ },
  { english: /\btiers?\b/i, chinese: /阶/, says: /단계/, never: /티어|등급/ },
  { english: /\btier\b/i, chinese: /稀有度/, says: /희귀도/, never: /티어|등급|단계/ },
  { english: /\branks?\b/i, chinese: /段位/, says: /등급/, never: /티어|단계/ },
  { english: /\brarit/i, says: /희귀도/, never: /등급/ },
  { english: /\bcounter(?:ed|s)?\b/i, chinese: /反制/, says: /무효/, never: /카운터/ },
  { english: /\bcounters?\b/i, chinese: /指示物/, says: /카운터/, never: /무효/ },
  { english: /\bRush\b/, chinese: /突袭/, says: /속공/, never: /러시/ },
  { english: /\bRush\b/, chinese: /冲刺/, says: /러시/, never: /속공/ },
  { english: /\bcredits?\b/i, chinese: /信用点/, says: /크레딧/, never: /외상/ },
  { english: /\bconced/i, says: /항복/ },
  // The one just before, not the final one.
  { english: /\blast\b/i, chinese: /上一|最近/, says: /지난|이전|방금|최근/, never: /마지막|최후/ },
  { english: /\btiers? (?:above|higher)\b/, says: /한 단계 높은|한 단계 높습/ },
  // A Roll Lock's six Units are of it too (R7779003).
  { english: /\bof another Roll Lock\b/, says: /다른 롤 고정에 속한/ },
  { english: /^Ate\b/, says: /^먹은 유닛: / },
  { english: /\bclaim\b/i, chinese: /未领取/, says: /받지 않은/, never: /끝내지/ },
  { english: /^How to play\b/, says: /플레이 방법/ },
  // These two say how many matches and a card's Attack and Health; their Chinese does not settle it.
  { english: /^Played$/, says: /대전/, never: /시간/ },
  {
    english: /\bstats\b/i,
    says: /능력치/,
    never: /통계/,
    except: { "player stats exceeds maximum payload size of {n} bytes": "a player's record, which a program sends" },
  },
  // The defender is attacked; the attacker does the attacking.
  { english: /can attack (?:it|this)\b(?! turn)|may attack that\b|\ban attack on it\b/i, says: /공격받/ },
];

/** The words that have one sense, each with the one Korean word of the glossary. */
const TERMS: readonly Row[] = [
  { english: /\bUnits?\b/, says: /유닛/ },
  { english: /\bSpells?\b/, says: /주문/ },
  { english: /\bField Spells?\b/, says: /필드 주문/ },
  { english: /\bField Traps?\b/, says: /필드 함정/ },
  { english: /\bTraps?\b/, says: /함정/, except: { "Explosive Trap": "Hearthstone's name for it is 폭발의 덫" } },
  {
    english: /\bRadiant\b/,
    says: /광휘/,
    except: { "Radiant Crystals": "crystals that shine: no Radiant card" },
  },
  { english: /\bCry\b/, says: /전투의 함성/ },
  { english: /\bDeath\b/, says: /죽음의 메아리/ },
  { english: /\bTaunt\b/, says: /도발/ },
  { english: /\bCharge\b/, says: /돌진/, except: { "First Charge": "a deck's name, for its opening attack" } },
  { english: /\bFirst Strike\b/, says: /선제공격/ },
  { english: /\bDivine Shield\b/, says: /천상의 보호막/ },
  { english: /\bReborn\b/, says: /환생/ },
  { english: /\bPierce\b/, says: /관통/ },
  { english: /\bCleave\b/, says: /휩쓸기/ },
  { english: /\bWindfury\b/, says: /질풍/ },
  { english: /\bIndestructible\b/, says: /파괴불가/ },
  { english: /\bArmor\b/, says: /방어도/ },
  { english: /\bHealth\b/, says: /생명력/ },
  { english: /\bAttack\b/, says: /공격/ },
  { english: /\bDormant\b/, says: /휴면/ },
  { english: /\bStarships?\b/, says: /우주선/ },
  { english: /\bTribute/, says: /릴리스/ },
  { english: /\bDiscover\b/, says: /발견/ },
  { english: /\bRecruit\b/, says: /소집/ },
  { english: /\bTransform/, says: /변신/ },
  { english: /\bBounce\b/, says: /되돌/ },
  { english: /\bNerf/, says: /너프/ },
  { english: /\bsteals?\b/i, says: /강탈/ },
  { english: /\bsummon(?:s|ed|ing)?\b/i, says: /소환/ },
  { english: /\bdestroy/i, says: /파괴/ },
  { english: /\bexiled?\b/i, says: /추방/ },
  { english: /\bgraveyards?\b/i, says: /묘지/ },
  { english: /\bbackrow/i, says: /후열/ },
  {
    english: /\blanes?\b/i,
    says: /라인/,
    except: { '"{field}" must be { row, lane }': "the name of a field a program sends" },
  },
  { english: /\bpermanents\b|\ba permanent\b/i, says: /지속물/ },
  { english: /\bmana\b/i, says: /마나/ },
  { english: /\bgold\b/, says: /골드/, except: { "Molten gold": "a finish that looks like the metal" } },
  { english: /\bheroe?s?\b/i, says: /영웅/ },
  { english: /\bdecks?\b/i, says: /덱/ },
  { english: /\bopponent/i, says: /상대/ },
  { english: /\bquests?\b/i, says: /퀘스트/ },
  { english: /\bpuzzles?\b/i, says: /퍼즐/ },
  { english: /\bratings?\b/i, says: /레이팅/ },
  { english: /\branked\b/i, chinese: /排位/, says: /등급전/ },
  { english: /\bcosmetics?\b/i, says: /꾸미기/ },
  { english: /\blobb(?:y|ies)\b/i, says: /로비/ },
  { english: /\breplays?\b/i, chinese: /回放/, says: /리플레이/ },
  { english: /\bpatch(?:es)?\b/i, says: /패치/ },
  { english: /\btavern/i, says: /선술집/ },
  { english: /\baugments?\b/i, says: /증강/ },
  { english: /\bseasons?\b/i, says: /시즌/ },
  { english: /\bfatigue/i, says: /탈진/ },
];

/** The words that change how many or whose, which a line must not drop. */
const QUALIFIERS: readonly Row[] = [
  {
    english: /\brandom/i,
    says: /무작위/,
    except: { '"mode" must be "bo1", "bo3" or "random"': "a value a program sends" },
  },
  { english: /\benem(?:y|ies)\b/i, says: /적/ },
  { english: /\bfriendly\b/i, says: /아군|내 /, except: { "Friendly Drone: summon a Drone Interceptor": "a drone that is kind, on no side" } },
  { english: /(?<!one after )\banother\b/i, says: /다른|다시|더|또/ },
  { english: /\bor (?:less|lower)\b/i, says: /이하/ },
  { english: /\bor (?:more|higher|better)\b/i, says: /이상/ },
  {
    english: /(?<!signing )\bup to\b/i,
    says: /최대|까지|이하/,
    except: { "The number of abelian groups of order 72, up to isomorphism, is?": "isomorphic groups count as one, and nothing is a limit" },
  },
  { english: /\bat most\b/i, says: /최대|까지/ },
];

/** A Korean word kept for one sense, and the English a line with it must have. */
const KEPT: readonly { readonly korean: RegExp; readonly english: RegExp }[] = [
  { korean: /발동/, english: /activate/i },
  { korean: /전장/, english: /Battlegrounds/ },
  { korean: /원정/, english: /\bruns?\b/i },
  { korean: /무승부/, english: /\bdr(?:aws?|awn|ew)\b|\btied?\b/i },
  { korean: /표시 형식/, english: /position/i },
  { korean: /(?<!멀)티어/, english: /tier/i },
  { korean: /등급/, english: /\b(?:un)?ranked\b|\branks?\b|ladder|rated/i },
  { korean: /교환권/, english: /token/i },
];

/** What a row finds wrong with a line it speaks of; undefined for a line it does not. */
function reads(row: Row, line: Line): boolean | undefined {
  if (!row.english.test(bare(line.english))) return undefined;
  if (row.chinese !== undefined && !row.chinese.test(line.chinese)) return undefined;
  if (row.except !== undefined && line.english in row.except) return undefined;
  const korean = bare(line.korean);
  return row.says.test(korean) && row.never?.test(korean) !== true;
}

/** A placeholder with one form of a particle after it, which is wrong for half of what fills it: 을(를) gives both. */
const ONE_PARTICLE = /\{\w+\}[”"]?(?:이에요|예요|은|는|이|가|을|를|과|와|으로|로)(?![가-힣(])/;

const wrongIn = (row: Row, lines: readonly Line[]): string[] =>
  lines.filter((line) => reads(row, line) === false).map(({ english, korean }) => `${english} => ${korean}`);

function holdsRows(rows: readonly Row[]): void {
  for (const row of rows) {
    const name = `${String(row.english)} ${String(row.chinese ?? "")}`;
    expect(LINES.filter((line) => reads(row, line) !== undefined).length, `${name} matches a line`).toBeGreaterThan(0);
    for (const key of Object.keys(row.except ?? {})) expect(LINES.some(({ english }) => english === key), key).toBe(true);
  }
  expect(rows.flatMap((row) => wrongIn(row, LINES).map((line) => `${String(row.english)}: ${line}`))).toEqual([]);
}

/** The terms the interface has as another word, each with its reason. */
const OTHER_WORDS: Readonly<Record<string, string>> = {
  Animated: "a cosmetic's is art that moves; the keyword gives life to a card",
  "Choose one": "a prompt's is a request to the player; the glossary's names the choice",
  Exile: "a pile's name is the zone; the keyword is what an effect does",
};

/** The English beside a number word Korean writes as a digit: "a minute" is 1분. */
const counted = (english: string): string =>
  english
    .replace(/\bbest-of-3\b/gi, "3 2")
    .replace(/\btwo(?=-(?:step|man)\b)/gi, "2")
    .replace(/\bIteration Two\b/g, "Iteration 2")
    .replace(/\b(?:an?|last) (?=(?:minute|hour)\b)/g, "1 ");

/** The lines whose digits differ from the English, each with its reason. */
const OTHER_NUMBERS: Readonly<Record<string, string>> = {
  "Powers of Two": "a power of two is 2의 거듭제곱",
  '"{field}" must be a non-negative integer': "non-negative is 0 이상",
  "That password is too long. Use a shorter one: the limit is {n} bytes, and a letter outside A–Z takes two or more.":
    "a count of bytes is a digit",
  "No daily games yet. Start one, and play a move whenever you have a minute.": "a minute here is a moment",
};

const digits = (text: string): string[] => [...new Set(bare(text).match(/\d+/g) ?? [])].sort();

describe("R9596000 Korean", () => {
  it("R9596000 a Korean line has the sense its Chinese line has", () => {
    holdsRows(SENSES);
  });

  it("R9596000 a Korean word kept for one sense is used for no other", () => {
    const wrong = KEPT.flatMap(({ korean, english }) => {
      const lines = LINES.filter((line) => korean.test(bare(line.korean)));
      expect(lines.length, String(korean)).toBeGreaterThan(0);
      return lines.filter((line) => !english.test(line.english));
    });
    expect(wrong).toEqual([]);
  });

  it("R9596000 the senses check catches the lines the reviews sent back", () => {
    const caught = (english: string, korean: string): boolean => {
      const line = {
        english,
        chinese:
          chinese(english) || (chineseTerms.glossary as Readonly<Record<string, { label?: string }>>)[english]?.label || "",
        korean,
      };
      expect(line.chinese, english).not.toBe("");
      return SENSES.some((row) => reads(row, line) === false);
    };
    for (const [english, korean] of [
      ["Draw", "뽑기"],
      ["Switch position", "위치 변경"],
      ["Restocks at the start of each of your turns", "매 턴이 시작될 때 새 제안"],
      ["Last one solved.", "마지막 퍼즐을 풀었어요."],
      ["Gain “Activate: Spend your last 3 Notes on the song their mix plays.”", "“발동: 내 마지막 음표 3개를 소모합니다.”를 얻습니다."],
      ["Stats", "통계"],
      ["Played", "플레이한 시간"],
      ["How to play", "어떻게 할까요?"],
      ["Ate {name}.", "{name}: 먹었습니다."],
      ["Claim one of your open practice games before starting another.", "끝내지 않은 연습 게임의 보상을 받으세요."],
      [
        "Play the Radiant copy to pick 1 of {options} Units from the tier above yours.",
        "광휘 복사본을 내면 내 단계보다 높은 단계의 유닛 {options}개 중 1개를 골라요.",
      ],
      [
        "Add a Radiant Roll Lock: Top to your hand, then exile every card in your hand and deck of another Roll Lock.",
        "광휘 롤 고정: 탑을 내 손패에 넣고, 내 손패와 덱에서 다른 롤 고정 카드를 모두 추방합니다.",
      ],
      ["only a unit in its lane may attack that unit", "그 유닛은 같은 라인의 유닛만 공격할 수 있어요"],
      ["only a Flying or Ranged unit may attack that unit", "그 유닛은 비행이나 원거리 유닛만 공격할 수 있어요"],
      [
        "Only Units with Flying or Ranged can attack it, until nothing else is left to attack. It can also stand in your backrow",
        "다른 공격 대상이 남지 않을 때까지, 비행이나 원거리를 가진 유닛만 공격할 수 있습니다. 내 후열에 설 수도 있습니다",
      ],
      [
        "Only Units with Flying or Ranged can attack it, until nothing else is left to attack",
        "다른 공격 대상이 남지 않을 때까지, 비행이나 원거리를 가진 유닛만 공격할 수 있습니다",
      ],
      ["Only Units in this lane can attack this", "이 라인의 유닛만 공격 가능"],
      [
        "Only Units with Flying or Ranged can attack it, unless it is in Defense Position. It may be played into your backrow as well as into a unit zone",
        "수비 표시가 아니라면 비행이나 원거리를 가진 유닛만 공격할 수 있습니다. 유닛 구역뿐 아니라 내 후열에도 낼 수 있습니다",
      ],
      [
        "An attack on it is legal only from the enemy unit zone of its own lane",
        "같은 라인에 있는 적 유닛 구역에서만 공격할 수 있습니다",
      ],
    ] as const) {
      expect(caught(english, korean), korean).toBe(true);
      expect(caught(english, words(KO[english] ?? KO_SENTENCES[english] ?? KO_GLOSSARY[english] ?? "")), english).toBe(false);
    }
  });

  it("R9596000 a Korean line uses the glossary's word for each term", () => {
    holdsRows(TERMS);
    const interfaceWord = KO as Readonly<Record<string, Entry | undefined>>;
    const wrong = (["types", "tags", "rarities", "keywords", "glossary"] as const).flatMap((group) =>
      Object.entries(koCards.terms[group]).filter(([english, korean]) => {
        const said = interfaceWord[english];
        return said !== undefined && !(english in OTHER_WORDS) && said !== korean;
      }),
    );
    expect(wrong).toEqual([]);
  });

  it("R9596000 a Korean line keeps each number and qualifier", () => {
    holdsRows(QUALIFIERS);
    const wrong = LINES.filter(
      ({ english, korean }) => !(english in OTHER_NUMBERS) && digits(counted(english)).join() !== digits(korean).join(),
    );
    expect(wrong).toEqual([]);
    for (const key of Object.keys(OTHER_NUMBERS)) expect(digits(counted(key)), key).not.toEqual(digits(words(KO[key] ?? "")));
  });

  it("R9596000 a Korean particle after a filled-in word gives both forms", () => {
    expect(ONE_PARTICLE.test("비용은 {price}예요.")).toBe(true);
    expect(ONE_PARTICLE.test("{name}을(를) 얻습니다.")).toBe(false);
    expect(LINES.filter(({ korean }) => ONE_PARTICLE.test(korean))).toEqual([]);
  });

  it("R9596000 a sentence in both Korean files reads the same", () => {
    const both = Object.keys(KO_SENTENCES).filter((english) => english in KO && english !== "Animated");
    expect(both.length).toBeGreaterThan(0);
    for (const english of both) expect(KO[english], english).toBe(KO_SENTENCES[english]);
  });
});

// #9610: a card's line says what its English line says. Its English is the catalog's, and the names it links are taken
// out of both first: a "Rush Token" is no Rush. A card whose English changed has no Korean face until it is translated
// again, and none of these tests asks for one (R9599000).

interface CardLine extends Line {
  readonly id: string;
}

type CardWords = Readonly<Record<string, { readonly name: string; readonly base?: string; readonly radiant?: string } | undefined>>;

const KO_CARDS = koCards.cards as CardWords;
const DEFS: readonly CardDef[] = Object.values(CATALOG);

/** The lines of a card's faces that `cards` has in Korean. */
function cardLines(def: CardDef, cards: CardWords = KO_CARDS): CardLine[] {
  const named = [...new Set([def.id, ...(def.refs ?? [])])];
  const without = (text: string, names: readonly (string | undefined)[]): string =>
    names
      .filter((name): name is string => name !== undefined && name !== "")
      .sort((a, b) => b.length - a.length)
      .reduce((rest, name) => rest.replaceAll(name, "◇"), text);
  return (["base", "radiant"] as const).flatMap((face) => {
    const said = cards[def.id]?.[face];
    if (said === undefined) return [];
    const korean = said.split("\n");
    return def[face].text.split("\n").map((english, at) => ({
      id: def.id,
      english: without(english, named.map((id) => CATALOG[id]?.name)),
      chinese: "",
      korean: without(korean[at] ?? "", named.map((id) => cards[id]?.name)),
    }));
  });
}

const CARD_LINES: readonly CardLine[] = DEFS.flatMap((def) => cardLines(def));

/** The cards that say a row's word another way, each with its reason: the row's English, then the card's id. */
const CARD_EXCEPT: Readonly<Record<string, Readonly<Record<string, string>>>> = {
  "\\bexiled?\\b": { "classic-010": "the card is named Exile, so its verb is taken out of the Korean as the name" },
  "\\bgold\\b": { "vainglorious-148": "gold dug from a mine, not the currency" },
};

/** The rows only a card asks for: a cost that is set is said after the card, or it reads as a search for that cost. */
const CARD_ROWS: readonly Row[] = [{ english: /\bwhich costs? \(0\)/, says: /비용은 \(0\)/, never: /비용이 \(0\)인/ }];

const cardRowsWrong = (rows: readonly Row[], lines: readonly CardLine[]): string[] =>
  rows
    .filter((row) => row.chinese === undefined)
    .flatMap((row) =>
      lines
        .filter((line) => reads(row, line) === false && CARD_EXCEPT[row.english.source]?.[line.id] === undefined)
        .map(({ id, english, korean }) => `${id} ${row.english.source}: ${english} => ${korean}`),
    );

/** The cards whose digits differ from the English, each with its reason. */
const CARD_NUMBERS: Readonly<Record<string, string>> = {
  "stinkyscapeplus-086": "\"a Plague Counter\" and \"a stat point\" are counted: 1",
  "stinkyscapeplus-087": "\"each Plague Counter\" is \"1개마다\"",
  "stinkyscapeplus-163": "\"each mana\" is \"마나 1마다\"",
  "stinkyscapeplusplus-042": "\"one year\" is \"1년\"",
  "vainglorious-117": "\"per Spell Damage\" is \"1마다\"",
  "vainglorious-190": "\"a max mana\" is \"1개\"",
};

/** A line's digits, those of a counted noun's two forms with them: "{cards|(1) Cost Unit|(1) Cost Units}" says 1. */
const cardDigits = (text: string): string => digits(text.replace(/\{\w+\|([^{}]*)\}/g, "$1")).join();

const cardNumbersWrong = (lines: readonly CardLine[]): string[] =>
  lines
    .filter(({ english, korean }) => cardDigits(english) !== cardDigits(korean))
    .map(({ id, english, korean }) => `${id}: ${english} => ${korean}`);

/** The interface's words that are also a card's name and mean something else there, each with its reason. */
const NOT_THE_CARD: Readonly<Record<string, string>> = {
  Exile: "the zone exiled cards lie in",
  Copper: "the metal, on a border; the card is a coin",
  Silver: "the metal, on a tier; the card is a coin",
  Gold: "the metal, on a tier; the card is a coin",
};

/** The cards the interface names, of those `cards` has a name for. */
const namedInBoth = (cards: CardWords): readonly CardDef[] =>
  DEFS.filter(({ id, name }) => name in KO && !(name in NOT_THE_CARD) && cards[id] !== undefined);

const misnamed = (cards: CardWords): string[] =>
  namedInBoth(cards)
    .filter(({ id, name }) => KO[name] !== cards[id]?.name)
    .map(({ id, name }) => `${id} ${name}: ${words(KO[name] ?? "")}, ${String(cards[id]?.name)}`);

describe("#9610 Korean cards", () => {
  it("#9610 a Korean card uses the glossary's word for each term", () => {
    expect(CARD_LINES.length).toBeGreaterThan(1000);
    expect(cardRowsWrong(TERMS, CARD_LINES)).toEqual([]);
    const activates = CARD_LINES.filter(({ english, korean }) => /발동/.test(korean) && !/activat/i.test(english));
    expect(activates).toEqual([]);
  });

  it("#9610 a Korean card keeps each number and qualifier", () => {
    expect(cardRowsWrong([...QUALIFIERS, ...CARD_ROWS], CARD_LINES)).toEqual([]);
    expect(cardNumbersWrong(CARD_LINES.filter(({ id }) => CARD_NUMBERS[id] === undefined))).toEqual([]);
    expect(CARD_LINES.filter(({ korean }) => ONE_PARTICLE.test(korean))).toEqual([]);
  });

  it("#9610 every card row's exception is still needed", () => {
    const rows = [...TERMS, ...QUALIFIERS];
    const translated = (id: string): boolean => CARD_LINES.some((line) => line.id === id);
    for (const [source, cards] of Object.entries(CARD_EXCEPT)) {
      const row = rows.find(({ english }) => english.source === source);
      if (row === undefined) throw new Error(`no row reads ${source}`);
      for (const id of Object.keys(cards).filter(translated)) {
        expect(CARD_LINES.some((line) => line.id === id && reads(row, line) === false), `${id} ${source}`).toBe(true);
      }
    }
    for (const id of Object.keys(CARD_NUMBERS).filter(translated)) expect(cardNumbersWrong(CARD_LINES.filter((line) => line.id === id)), id).not.toEqual([]);
  });

  it("#9610 the card checks catch a dropped number and a dropped qualifier", () => {
    const line = (english: string, korean: string): CardLine[] => [{ id: "made-up", english, chinese: "", korean }];
    const english = "Deal 3 damage to a random enemy Unit.";
    expect(cardNumbersWrong(line(english, "무작위 적 유닛 하나에게 피해를 2 줍니다."))).toHaveLength(1);
    expect(cardRowsWrong(QUALIFIERS, line(english, "적 유닛 하나에게 피해를 3 줍니다."))).toHaveLength(1);
    expect(cardRowsWrong(QUALIFIERS, line(english, "무작위 유닛 하나에게 피해를 3 줍니다."))).toHaveLength(1);
    expect(cardRowsWrong(TERMS, line(english, "무작위 적 하수인 하나에게 피해를 3 줍니다."))).toHaveLength(1);
    const free = "Add a random card to your hand, which costs (0).";
    expect(cardRowsWrong(CARD_ROWS, line(free, "비용이 (0)인 무작위 카드 한 장을 내 손패에 넣습니다."))).toHaveLength(1);
    expect(cardRowsWrong(CARD_ROWS, line(free, "무작위 카드 한 장을 내 손패에 넣습니다. 비용은 (0)입니다."))).toEqual([]);
    const right = line(english, "무작위 적 유닛 하나에게 피해를 3 줍니다.");
    expect([...cardNumbersWrong(right), ...cardRowsWrong([...TERMS, ...QUALIFIERS], right)]).toEqual([]);
  });

  it("#9610 a card named in the Korean interface has its card's name", () => {
    expect(namedInBoth(KO_CARDS).length).toBeGreaterThan(50);
    expect(misnamed(KO_CARDS)).toEqual([]);
  });

  it("#9610 a card whose Korean face or name is dropped is no fault, and a wrong one is", () => {
    const def = DEFS.find(({ id }) => id === "traininggrounds-007");
    if (def === undefined) throw new Error("no card traininggrounds-007");
    expect(cardLines(def, {})).toEqual([]);
    expect(cardLines(def, { [def.id]: { name: "달" } })).toEqual([]);
    const wrong = cardLines(def, { [def.id]: { name: "달", base: "도발", radiant: "도발" } });
    expect(cardNumbersWrong(wrong)).toHaveLength(2);
    expect(cardRowsWrong(TERMS, wrong)).toHaveLength(2);
    const [named] = namedInBoth(KO_CARDS);
    if (named === undefined) throw new Error("the interface names no card");
    expect(misnamed({})).toEqual([]);
    expect(misnamed({ [named.id]: { name: "다른 이름" } })).toHaveLength(1);
  });

  it("#9610 a written short face in Korean has its English's lines", () => {
    const written = Object.values(shortForms.forms as Readonly<Record<string, Readonly<Record<string, unknown>>>>).flatMap((faces) =>
      Object.values(faces).flatMap((form) => (typeof form === "object" && form !== null && "en" in form ? [String(form.en)] : [])),
    );
    // One without Korean words prints its card's whole text, and none is asked for (R9599000).
    const translated = written.filter((english) => KO_SENTENCES[english] !== undefined);
    expect(translated.length).toBeGreaterThan(0);
    const lines = (text: string | undefined): number => (text ?? "").split("\n").filter((line) => line !== "").length;
    expect(translated.filter((english) => lines(english) !== lines(KO_SENTENCES[english]))).toEqual([]);
  });
});

/** What a Spanish line must not say: `chinese` narrows a row to one sense of its English. */
const SPANISH_FAULTS: readonly { readonly english: RegExp; readonly chinese?: RegExp; readonly never: RegExp }[] = [
  // "con bloqueo" is Locked mana's; a cosmetic not unlocked yet is another sense.
  { english: /\blocked\b/i, chinese: /未解锁/, never: /con bloqueo/ },
  // A button is in the infinitive (docs/i18n.md).
  { english: /^Look at \{name\}$/, never: /^Mira\b/ },
  // A title takes its article: "del Sr. Vainilla".
  { english: /'s? /, never: /\bde (?:Sr\.|Rey|Gran|Trituradora|Felinores)(?=[\s-])/ },
];

describe("R9596000 Spanish", () => {
  const spanishFault = (english: string, spanish: string): boolean =>
    SPANISH_FAULTS.some(
      (row) => row.english.test(english) && row.chinese?.test(chinese(english)) !== false && row.never.test(spanish),
    );

  it("R9596000 a Spanish line has none of the faults the reviews sent back", () => {
    for (const [english, spanish] of [
      ["{name}, locked", "{name} con bloqueo"],
      ["Look at {name}", "Mira {name}"],
      ["Mr. Vanilla's nod", "El asentimiento de Sr. Vainilla"],
      ["D-fender's block", "El bloqueo de Gran D-fensor"],
      ["Shredder's beep", "El bip de Trituradora-10 de Jlockeed"],
      ["Felinors' purr", "El ronroneo de Felinores duplicadores"],
      ["Wagtoggle's roar", "El rugido de Rey Vaivén"],
      ["Big Max's boom", "El bum de Gran Max"],
    ] as const) {
      expect(spanishFault(english, spanish), spanish).toBe(true);
      expect(esInterface, english).toHaveProperty([english]);
    }
    const wrong = Object.entries(esInterface as Dictionary).filter(([english, spanish]) => spanishFault(english, words(spanish)));
    expect(wrong).toEqual([]);
  });
});

/** The Russian words of each sense: `chinese` names the sense, as in `SENSES`. */
const RUSSIAN_SENSES: readonly Row[] = [
  { english: /\bdraws?\b/i, chinese: /平局|和局/, says: /ничь/iu, never: /(?<!\p{L})(?:взять|возьм|взят)/iu },
  {
    english: /\bdr(?:aws?|awn|ew|awing)\b/i,
    chinese: /抽/,
    says: /взя|бер|возьм|тян|добор|раздач/iu,
    never: /нич(?:ья|ью|ьей)/iu,
    except: {
      "targets are drawn at random while a Mayor acts": "a target is chosen, not a card taken",
      "At least {floor} of the cards in your deck come from {set}, if the format drawn holds it.": "a format is picked, not a card taken",
      "Next draw first": "the card that comes next, named as a card",
    },
  },
  { english: /\btokens?\b/i, says: /жетон|талон|токен/iu },
  { english: /\bdiscard/i, chinese: /弃/, says: /сбр|сброс/iu },
  // A card's Attack and Health in the patch notes, not statistics.
  { english: /^Stats$/, says: /характеристик/iu },
  // The state of a worn cosmetic, not the noun "equipment".
  { english: /^Equipped$/, says: /экипирован/iu },
  // A seat of unknown gender.
  { english: /^Not ready$/, says: /^не готово$/iu },
];

describe("#10602 Russian senses", () => {
  const RUSSIAN = ruInterface as Dictionary;
  const faults = (dictionary: Dictionary): string[] =>
    RUSSIAN_SENSES.flatMap((row) =>
      Object.entries(dictionary).flatMap(([english, entry]) => {
        const russian = bare(words(entry));
        if (!row.english.test(bare(english)) || row.chinese?.test(chinese(english)) === false) return [];
        if (row.except?.[english] !== undefined) return [];
        return row.says.test(russian) && row.never?.test(russian) !== true ? [] : [`${english}: ${russian}`];
      }),
    );

  it("#10602 a Russian line has the sense its Chinese has", () => {
    expect(faults({ Draw: "Взять" })).toEqual(["Draw: Взять"]);
    expect(faults({ "Draw a card": "Ничья" })).toHaveLength(1);
    expect(faults({ Stats: "Статистика" })).toHaveLength(1);
    expect(faults(RUSSIAN)).toEqual([]);
  });

  it("#10602 every Russian row's exception is still needed", () => {
    const stale = RUSSIAN_SENSES.flatMap((row) =>
      Object.keys(row.except ?? {}).filter((english) => {
        const entry = RUSSIAN[english];
        return entry === undefined || row.says.test(words(entry));
      }),
    );
    expect(stale).toEqual([]);
  });
});
