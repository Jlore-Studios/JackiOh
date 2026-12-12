// #6844: a reader whose browser writes other digits. `LOCALES` holds only languages that write Latin digits, so a
// test cannot reach such a reader through `setLocale`; this stubs `Intl.NumberFormat` to write Arabic-Indic digits
// whenever the caller names no locale, which is what `formatNumber` hands over for English (`formatTag`).

/** The ten Arabic-Indic digits, zero to nine. */
const ARABIC_INDIC = "٠١٢٣٤٥٦٧٨٩";

/** `value` as written in Arabic-Indic digits, as a reader's `formatNumber` would draw a small integer. */
export function arabicDigits(value: number | string): string {
  return String(value).replace(/\d/gu, (digit) => ARABIC_INDIC.charAt(Number(digit)));
}

/** Make every `Intl.NumberFormat` without a locale write Arabic-Indic digits; returns the call that puts it back. */
export function writeArabicDigits(): () => void {
  const RealNumberFormat = Intl.NumberFormat;
  class ArabicNumberFormat extends RealNumberFormat {
    constructor(locales?: Intl.LocalesArgument, options?: Intl.NumberFormatOptions) {
      super(locales ?? "en-u-nu-arab", options);
    }
  }
  Object.defineProperty(Intl, "NumberFormat", { value: ArabicNumberFormat, configurable: true, writable: true });
  return () => {
    Object.defineProperty(Intl, "NumberFormat", { value: RealNumberFormat, configurable: true, writable: true });
  };
}
