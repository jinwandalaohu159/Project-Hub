/** Shortcuts the web view would answer as a browser: reload, print, find, save page, view source… */
const BROWSER_KEYS = new Set(["f3", "f5", "f7", "f12"]);
const BROWSER_CTRL_KEYS = new Set(["f", "g", "j", "o", "p", "r", "s", "u"]);
const DEVTOOLS_KEYS = new Set(["c", "i", "j"]);
/** Needed while developing the app itself. */
const DEV_KEYS = new Set(["f5", "f12"]);

function isBrowserShortcut(event: KeyboardEvent): boolean {
  const key = event.key.toLowerCase();
  const ctrl = event.ctrlKey || event.metaKey;
  if (import.meta.env.DEV && (DEV_KEYS.has(key) || (ctrl && event.shiftKey))) return false;
  if (BROWSER_KEYS.has(key)) return true;
  if (!ctrl || event.altKey) return false;
  return BROWSER_CTRL_KEYS.has(key) || (event.shiftKey && DEVTOOLS_KEYS.has(key));
}

/**
 * The app runs in a web view but is no web page: no browser menu on right-click, no reloading,
 * printing or searching the page. Listens last (on the window), so the app's own menus and the
 * editor's shortcuts work as before.
 */
export function suppressBrowserChrome() {
  window.addEventListener("contextmenu", (event) => event.preventDefault());
  window.addEventListener("keydown", (event) => {
    if (isBrowserShortcut(event)) event.preventDefault();
  });
}
