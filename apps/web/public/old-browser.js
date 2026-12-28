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
  // Both sentences live here: zh-CN.json reaches only a browser that runs the client.
  var ENGLISH = "Your browser is too old for JackiOh. Update it, or try another one.";
  var CHINESE = "你的浏览器版本太旧，无法运行 JackiOh。请更新浏览器，或换一个试试。";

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

  function chinese() {
    if (doc.documentElement.getAttribute("lang") === "zh-CN") return true;
    var saved = null;
    try {
      saved = window.localStorage.getItem(LOCALE_KEY);
    } catch (error) {
      void error;
    }
    if (saved) return saved === "zh-CN";
    return String(window.navigator.language || "").indexOf("zh") === 0;
  }

  function show() {
    if (started()) return;
    var zh = chinese();
    var line = doc.createElement("div");
    line.setAttribute("role", "alert");
    line.setAttribute("data-testid", "old-browser");
    line.setAttribute("lang", zh ? "zh-CN" : "en");
    // Styled here in plain values: an old browser may drop the stylesheet's newer ones.
    line.style.cssText =
      "position:fixed;top:0;left:0;right:0;z-index:2147483647;padding:16px;" +
      "background:#120b07;color:#ffffff;border-bottom:2px solid #d9a441;" +
      "font:18px/1.4 sans-serif;text-align:center";
    line.textContent = zh ? CHINESE : ENGLISH;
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
