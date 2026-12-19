// Tiny i18n: the English text is the key; a missing translation shows the English.
// shortcut: changing the language reloads the page; make `lang` reactive if live switching is wanted.
import es from "./locales/es";

const dicts: Record<string, Record<string, string>> = { es };
export const languages: [string, string][] = [["en", "English"], ["es", "Español"]];

export const lang: string = (() => {
  const saved = localStorage.getItem("openmule.lang");
  if (saved && (saved === "en" || saved in dicts)) return saved;
  const nav = navigator.language.slice(0, 2);
  return nav in dicts ? nav : "en";
})();
document.documentElement.lang = lang;

/** Translate `text`, filling `{name}` placeholders from `vars`. */
export function t(text: string, vars: Record<string, string | number> = {}): string {
  const s = dicts[lang]?.[text] ?? text;
  return s.replace(/\{(\w+)\}/g, (m, k) => (k in vars ? String(vars[k]) : m));
}

export function setLanguage(l: string) {
  localStorage.setItem("openmule.lang", l);
  location.reload();
}
