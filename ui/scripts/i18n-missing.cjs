// Lists t("…") texts with no Spanish translation (run from ui/: node scripts/i18n-missing.cjs).
// shortcut: plain regex, so values compared in a ternary (e.g. "pause") show up too.
const fs=require("fs"),path=require("path");
const es=fs.readFileSync("src/lib/locales/es.ts","utf8");
const keys=new Set([...es.matchAll(/^\s*(?:"((?:[^"\\]|\\.)*)"|(\w+)):/gm)].map(m=>(m[1]??m[2]).replace(/\\(.)/g,"$1")));
const walk=d=>fs.readdirSync(d,{withFileTypes:true}).flatMap(e=>e.isDirectory()?walk(path.join(d,e.name)):[path.join(d,e.name)]);
const miss=new Set();
for(const f of walk("src").filter(f=>/\.(svelte|ts)$/.test(f))){const s=fs.readFileSync(f,"utf8");
 for(const m of s.matchAll(/\bt\(\s*([^()]*?)(?:,\s*\{|\))/g)) for(const q of m[1].matchAll(/"((?:[^"\\]|\\.)*)"/g)){const k=q[1].replace(/\\(.)/g,"$1"); if(!keys.has(k)) miss.add(k)}}
console.log([...miss].map(k=>JSON.stringify(k)).join("\n"));
