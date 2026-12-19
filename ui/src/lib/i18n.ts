// Tiny i18n: the English text is the key; a missing translation shows the English.
// shortcut: changing the language reloads the page; make `lang` reactive if live switching is wanted.
// Only the chosen language is fetched.
const loaders = import.meta.glob<{ default: Record<string, string> }>(["./locales/*.ts", "!./locales/*.test.ts"]);
const has = (l: string) => `./locales/${l}.ts` in loaders;

/** Each language named in itself, in the order the picker shows them. */
export const languages: [string, string][] = [
  ["en", "English"], ["de", "Deutsch"], ["es", "Español"], ["fr", "Français"], ["id", "Bahasa Indonesia"],
  ["it", "Italiano"], ["pt", "Português"], ["tr", "Türkçe"], ["ru", "Русский"], ["ar", "العربية"],
  ["hi", "हिन्दी"], ["zh", "简体中文"], ["ja", "日本語"], ["ko", "한국어"],
];

export const lang: string = (() => {
  const saved = localStorage.getItem("openmule.lang");
  if (saved && (saved === "en" || has(saved))) return saved;
  const nav = navigator.language.slice(0, 2);
  return has(nav) ? nav : "en";
})();
document.documentElement.lang = lang;
document.documentElement.dir = lang === "ar" ? "rtl" : "ltr";
const dict: Record<string, string> = lang === "en" ? {} : (await loaders[`./locales/${lang}.ts`]()).default;

/** Translate `text`, filling `{name}` placeholders from `vars`. Text that is not a key
 *  (such as a message from the engine, "Downloading x.iso") is matched against the keys
 *  that have placeholders, and their values are translated too. */
export function t(text: string, vars: Record<string, string | number> = {}): string {
  const s = dict[text] ?? (lang === "en" || Object.keys(vars).length ? text : matched(text));
  return s.replace(/\{(\w+)\}/g, (m, k) => (k in vars ? String(vars[k]) : m));
}

let templates: [RegExp, string[], string][] | null = null;
const seen = new Map<string, string>();

function matched(text: string): string {
  if (seen.has(text)) return seen.get(text)!;
  templates ??= Object.entries(dict).filter(([k]) => /\{\w+\}/.test(k)).map(([k, v]) => {
    const names: string[] = [];
    const re = k.split(/(\{\w+\})/).map((p) => {
      const m = /^\{(\w+)\}$/.exec(p);
      if (!m) return p.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
      names.push(m[1]);
      return "(.*?)";
    }).join("");
    return [new RegExp(`^${re}$`, "s"), names, v];
  });
  let out = text;
  for (const [re, names, v] of templates) {
    const m = re.exec(text);
    if (!m) continue;
    out = v.replace(/\{(\w+)\}/g, (all, k) => {
      const i = names.indexOf(k);
      return i < 0 ? all : t(m[i + 1]);
    });
    break;
  }
  if (seen.size > 500) seen.clear();
  seen.set(text, out);
  return out;
}

export function setLanguage(l: string) {
  localStorage.setItem("openmule.lang", l);
  location.reload();
}
