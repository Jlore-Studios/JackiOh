/* global window -- a plain script the page loads: the one global it reads */
// #9591, R9591000: the one line a player reads when this browser is too old to run the client, instead of a home page
// whose buttons do nothing. index.html loads it as a file of the site's own (the CSP refuses inline scripts), before the
// entry module, so it is listening when that module fails.
//
// ES5 ON PURPOSE: every browser it speaks to must be able to read it (net/old-browser.test.ts holds it to that). No
// `const`, `let`, arrows, template strings or `globalThis`.
//
// Never on a timer alone, or a slow connection would read as an old browser: something must fail first, and the message
// shows only if the app still has not started WAIT_MS later.
(function () {
  "use strict";

  /** How long after a failure the app still has to start before the message shows. */
  var WAIT_MS = 3000;
  /** `LOCALE_STORAGE_KEY` (i18n/i18n.ts). */
  var LOCALE_KEY = "jackioh.locale";
  // The English and both Chinese sentences, and the Spanish, Portuguese, Indonesian, Japanese, Korean, Thai, Vietnamese, Turkish, French and German ones
  // (R9591000): zh-CN.json reaches only a browser that runs the client, so every language the game has on (`SHOWN_LOCALES` in i18n/i18n.ts)
  // keeps its line here, with its tag and the starts of the browser's tags that mean it. Whoever switches the
  // next one on adds its line; net/old-browser.test.ts fails on one with none. English is first: it is the fallback.
  var ENGLISH = "Your browser is too old for JackiOh. Update it, or try another one.";
  var CHINESE = "你的浏览器版本太旧，无法运行 JackiOh。请更新浏览器，或换一个试试。";
  var TRADITIONAL = "你的瀏覽器版本太舊，無法執行 JackiOh。請更新瀏覽器，或換一個試試。";
  var SPANISH = "Tu navegador es demasiado antiguo para JackiOh. Actualízalo o prueba con otro.";
  var PORTUGUESE = "Seu navegador é antigo demais para o JackiOh. Atualize-o ou tente outro.";
  var INDONESIAN = "Perambanmu terlalu lawas untuk JackiOh. Perbarui, atau coba peramban lain.";
  var JAPANESE = "お使いのブラウザは古いため、JackiOhを実行できません。更新するか、別のブラウザをお試しください。";
  var KOREAN = "브라우저가 너무 오래되어 JackiOh를 실행할 수 없어요. 업데이트하거나 다른 브라우저를 써 보세요.";
  var THAI = "เบราว์เซอร์ของคุณเก่าเกินไปสำหรับ JackiOh อัปเดตเบราว์เซอร์ หรือลองใช้ตัวอื่น";
  var VIETNAMESE = "Trình duyệt của bạn quá cũ để chạy JackiOh. Hãy cập nhật hoặc thử trình duyệt khác.";
  var TURKISH = "Tarayıcın JackiOh için çok eski. Onu güncelle veya başka bir tarayıcı dene.";
  var FRENCH = "Ton navigateur est trop ancien pour JackiOh. Mets-le à jour ou essaies-en un autre.";
  var GERMAN = "Dein Browser ist zu alt für JackiOh. Aktualisiere ihn oder probiere einen anderen.";
  var LANGUAGES = [
    { tag: "en", starts: ["en"], text: ENGLISH },
    { tag: "zh-CN", starts: ["zh"], text: CHINESE },
    { tag: "zh-TW", starts: ["zh-tw", "zh-hk", "zh-mo", "zh-hant"], text: TRADITIONAL },
    { tag: "es", starts: ["es"], text: SPANISH },
    { tag: "pt-BR", starts: ["pt"], text: PORTUGUESE },
    { tag: "id", starts: ["id", "in"], text: INDONESIAN },
    { tag: "ja", starts: ["ja"], text: JAPANESE },
    { tag: "ko", starts: ["ko"], text: KOREAN },
    { tag: "th", starts: ["th"], text: THAI },
    { tag: "vi", starts: ["vi"], text: VIETNAMESE },
    { tag: "tr", starts: ["tr"], text: TURKISH },
    { tag: "fr", starts: ["fr"], text: FRENCH },
    { tag: "de", starts: ["de"], text: GERMAN }
  ];

  var doc = window.document;
  var root = doc.getElementById("root");
  // The static frame the page arrived with; React's first commit replaces it.
  var frame = root && root.firstElementChild;
  var waiting = false;

  function started() {
    var first = root && root.firstElementChild;
    return !!first && first !== frame;
  }

  /** Whether this browser is missing something the client needs: regex lookbehind, or a newer built-in. */
  function lacks() {
    try {
      new window.RegExp("(?<=a)b");
    } catch (error) {
      void error;
      return true;
    }
    return !window.Array.prototype.findLast;
  }

  /** Whether `url` is a script file of this site: an inline script (an extension's) reports the page's own address. */
  function siteFile(url) {
    var here = window.location;
    var origin = here.protocol + "//" + here.host + "/";
    return typeof url === "string" && url.indexOf(origin) === 0 && url.split("#")[0] !== here.href.split("#")[0];
  }

  /** Whether `event` is a failure that an old browser causes. A dropped download or our own bug in a current one is not. */
  function counts(event) {
    var target = event.target;
    if (target && target !== window && target.tagName) {
      // An element's own error: only the entry module's, in case a browser reports its parse error there.
      return target.tagName === "SCRIPT" && target.getAttribute("type") === "module" && lacks();
    }
    if (event.error && event.error.name === "SyntaxError" && siteFile(event.filename)) return true;
    return lacks();
  }

  /** Whether the browser's `language` means the start `start`, as `bestLocale` (i18n/i18n.ts) reads it. */
  function startsWith(language, start) {
    var lower = String(language || "").toLowerCase();
    return lower === start || lower.indexOf(start + "-") === 0;
  }

  /** The first of the browser's `languages` a language in the table reads, the longest start winning. */
  function bestMatch(languages) {
    for (var i = 0; i < languages.length; i++) {
      var best = null;
      var longest = 0;
      for (var j = 0; j < LANGUAGES.length; j++) {
        for (var k = 0; k < LANGUAGES[j].starts.length; k++) {
          var start = LANGUAGES[j].starts[k];
          if (start.length > longest && startsWith(languages[i], start)) {
            best = LANGUAGES[j];
            longest = start.length;
          }
        }
      }
      if (best !== null) return best;
    }
    return null;
  }

  /** The language the line reads in: the page's own, else the saved choice, else the browser's, else English. */
  function language() {
    var i;
    // The page's own language, when it names one the game has switched on. Every ordinary page says "en",
    // so "en" here decides nothing. This keeps /zh-cn/ in Chinese (R9232000).
    var page = String(doc.documentElement.getAttribute("lang") || "").toLowerCase();
    for (i = 0; i < LANGUAGES.length; i++) {
      if (LANGUAGES[i].tag !== "en" && page === LANGUAGES[i].tag.toLowerCase()) return LANGUAGES[i];
    }
    // The saved choice, when it names English or one the game has switched on. Any other value (a language
    // hidden since it was kept, or written by hand) is ignored, as the client ignores it. A saved "en"
    // still beats a Spanish browser.
    var saved = null;
    try {
      saved = window.localStorage.getItem(LOCALE_KEY);
    } catch (error) {
      void error;
    }
    if (saved === "en") return LANGUAGES[0];
    for (i = 0; i < LANGUAGES.length; i++) {
      if (saved === LANGUAGES[i].tag) return LANGUAGES[i];
    }
    // The browser's list, first language that one switched on reads. English can win a match.
    // `navigator.languages` is missing in the oldest of these browsers, or empty: then the one language.
    var kept = window.navigator.languages;
    var asked = kept && kept.length > 0 ? kept : [window.navigator.language];
    return bestMatch(asked) || LANGUAGES[0];
  }

  function show() {
    if (started()) return;
    var shown = language();
    var line = doc.createElement("div");
    line.setAttribute("role", "alert");
    line.setAttribute("data-testid", "old-browser");
    line.setAttribute("lang", shown.tag);
    // Styled here in plain values: an old browser may drop the stylesheet's newer ones.
    line.style.cssText =
      "position:fixed;top:0;left:0;right:0;z-index:2147483647;padding:16px;" +
      "background:#120b07;color:#ffffff;border-bottom:2px solid #d9a441;" +
      "font:18px/1.4 sans-serif;text-align:center";
    line.textContent = shown.text;
    // Outside #root: static-pages.ts finds the root's end by the page's last closing div, and React owns what is inside.
    doc.body.appendChild(line);
    // The client may still start (the failure was not its own): the line goes when it does.
    if (window.MutationObserver && root) {
      var observer = new window.MutationObserver(function () {
        if (!started()) return;
        observer.disconnect();
        doc.body.removeChild(line);
      });
      observer.observe(root, { childList: true });
    }
  }

  function fail() {
    if (waiting) return;
    waiting = true;
    window.setTimeout(show, WAIT_MS);
  }

  // Capture, because an element's error does not bubble to the window.
  function heard(event) {
    if (counts(event)) fail();
  }
  window.addEventListener("error", heard, true);

  // No module support: the entry never runs, and no event says so.
  if (!("noModule" in window.HTMLScriptElement.prototype)) fail();
})();
