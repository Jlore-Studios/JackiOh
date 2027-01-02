// R9600000: the countries whose connection suggests a language, and the offer's words in it (docs/i18n.md's register).
// Its language is not loaded when the offer is drawn, so `t()` cannot word it. Loaded on demand, with LanguageOffer.tsx.
// A country with no one clear language among the game's (Belgium, Canada, Switzerland, Singapore) is in no list.

import type { Locale } from "./i18n.ts";

/** A language that can be offered: any but English, which the page is already in. */
export type OfferedLocale = Exclude<Locale, "en">;

export type Offer = {
  /** ISO 3166-1 alpha-2, as Cloudflare names them. */
  countries: readonly string[];
  line: string;
  yes: string;
};

/** Keyed by every such language, so that a new one with no words fails to compile. A hidden one is offered by nothing. */
export const OFFERS: Readonly<Record<OfferedLocale, Offer>> = {
  "zh-CN": { countries: ["CN"], line: "用简体中文玩 JackiOh 吗？", yes: "好的" },
  "zh-TW": { countries: ["TW", "HK", "MO"], line: "要用繁體中文玩 JackiOh 嗎？", yes: "好" },
  es: {
    countries: ["ES", "MX", "GT", "HN", "SV", "NI", "CR", "PA", "CU", "DO", "CO", "VE", "EC", "PE", "BO", "CL", "AR", "UY", "PY"],
    line: "¿Quieres jugar a JackiOh en español?",
    yes: "Sí",
  },
  "pt-BR": { countries: ["BR", "PT"], line: "Quer jogar JackiOh em português?", yes: "Sim" },
  id: { countries: ["ID"], line: "Mau main JackiOh dalam bahasa Indonesia?", yes: "Ya" },
  ja: { countries: ["JP"], line: "JackiOhを日本語でプレイしますか？", yes: "はい" },
  ko: { countries: ["KR"], line: "JackiOh를 한국어로 플레이할까요?", yes: "네" },
  th: { countries: ["TH"], line: "เล่น JackiOh เป็นภาษาไทยไหม", yes: "เล่น" },
  vi: { countries: ["VN"], line: "Bạn muốn chơi JackiOh bằng tiếng Việt không?", yes: "Có" },
  tr: { countries: ["TR"], line: "JackiOh'u Türkçe oynamak ister misin?", yes: "Evet" },
  fr: { countries: ["FR", "MC"], line: "Tu veux jouer à JackiOh en français ?", yes: "Oui" },
  de: { countries: ["DE", "AT"], line: "Möchtest du JackiOh auf Deutsch spielen?", yes: "Ja" },
  it: { countries: ["IT", "SM"], line: "Vuoi giocare a JackiOh in italiano?", yes: "Sì" },
  ru: { countries: ["RU", "BY", "KZ", "KG"], line: "Хотите играть в JackiOh на русском?", yes: "Да" },
};

/** The first of `offered` that `country` suggests, or null. */
export function languageOfCountry(country: string, offered: readonly Locale[]): OfferedLocale | null {
  return offered.find((tag): tag is OfferedLocale => tag !== "en" && OFFERS[tag].countries.includes(country)) ?? null;
}
