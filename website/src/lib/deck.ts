// The app's own rules for search, categories and ranking, ported from its Rust source. deck.test.ts holds results printed by the app's code.
import library from "../data/library.json" with { type: "json" };

export type Skill = { id: string; name: string; description: string; source: string; category: string; words: string[]; tokens: number };
export type Label = "Essential" | "Recommended" | "Optional" | "Redundant";
export type Advice = { label: Label; why: string; score: number; hits: [string, number][] };

export const CATEGORIES = ["Design", "Motion", "Frontend", "Mobile", "Backend & data", "Security", "Testing & review", "DevOps", "Planning & workflow", "Writing & docs", "Media", "AI & agents"] as const;
export const FILTERS: [string, string[]][] = [
  ["UI", ["Design", "Motion", "Frontend", "Mobile"]], ["Design", ["Design"]], ["Motion", ["Motion"]], ["Frontend", ["Frontend"]],
  ["Backend", ["Backend & data"]], ["Security", ["Security"]], ["Testing", ["Testing & review"]], ["DevOps", ["DevOps"]], ["Planning", ["Planning & workflow"]], ["Writing", ["Writing & docs"]],
];
const RULES: [string, string[]][] = [
  ["Security", ["security", "codeguard", "auditor", "vulnerab"]],
  ["Motion", ["animat", "motion", "keyframe", "transitions", "interaction"]],
  ["Media", ["video", "imagegen", "image-", "audio", "hyperframes", "media", "gif", "brag"]],
  ["Mobile", ["mobile", "kotlin", "swift", "react-native", "expo", "android"]],
  ["Backend & data", ["database", "postgres", "mysql", "vitess", "neki", "api-", "backend", "python", "migration"]],
  ["DevOps", ["terraform", "deploy", "ci-cd", "vercel-cli", "ops-", "langsmith", "optimize"]],
  ["Testing & review", ["test", "review", "debug", "verification", "qa", "audit", "diagnos"]],
  ["Design", ["design", "taste", "brand", "logo", "impeccable", "-ui", "ui-", "minimalist", "brutalist", "theme", "banner", "canvas", "slides", "figma", "typograph", "typeface"]],
  ["Frontend", ["react", "shadcn", "frontend", "next", "web-", "webapp", "artifact"]],
  ["AI & agents", ["mcp", "agent", "skill", "claude", "ctx-", "context-mode", "graphify", "mentor"]],
  ["Writing & docs", ["writ", "docx", "pdf", "pptx", "xlsx", "doc", "content", "changelog", "comms", "resume", "contract", "article"]],
  ["Planning & workflow", ["gsd-", "plan", "brainstorm", "branch", "worktree", "ponytail", "caveman", "commit", "superpowers"]],
];
const starts = (hay: string, k: string) => { for (let i = hay.indexOf(k); i >= 0; i = hay.indexOf(k, i + 1)) if (k[0] === "-" || !/[\p{L}\p{N}]$/u.test(hay.slice(0, i))) return true; return false; };
const hit = (hay: string) => RULES.find(([, keys]) => keys.some((k) => starts(hay, k)))?.[0];
export const categorize = (name: string, text: string) => hit(name.toLowerCase()) ?? hit(text.toLowerCase()) ?? "Planning & workflow";

const STOP = new Set("the and for with use when user this that from any your you skill skills asks into not are its all has have how what will can should make build create using used want need add new app project code file files work".split(" "));
export function words(s: string): string[] {
  const all = s.toLowerCase().split(/[^\p{L}\p{N}]+/u).filter((w) => w.length > 2)
    .map((w) => (w.length > 4 ? (w.endsWith("ing") ? w.slice(0, -3) : w.endsWith("s") ? w.slice(0, -1) : w) : w))
    .filter((w) => !STOP.has(w));
  return [...new Set(all)].sort();
}
export const short = (n: string) => n.split(":").pop()!;

export const SKILLS: Skill[] = library.skills.map((s) => {
  const n = short(s.name);
  return { id: `${s.source}/${n}`, name: s.name, description: s.description, source: s.source, category: categorize(n, s.description), words: words(`${n} ${s.description}`), tokens: 150 + ((s.description.length * 37) % 900) };
});
const named = (n: string) => SKILLS.find((s) => s.name === n)!.id;
export const FAVORITES = library.favorites.map(named);
export const PRESETS: [string, string[]][] = Object.entries(library.presets).map(([k, v]) => [k, v.map(named)]);
export const SOURCES = [...new Set(SKILLS.map((s) => s.source))];

export function search(q: string): Skill[] {
  const text = q.toLowerCase().trim(), ws = text.split(/\s+/).filter(Boolean);
  return SKILLS.map((s, i) => {
    const n = s.name.toLowerCase(), rest = `${s.source}\n${s.category}\n${s.description}`.toLowerCase();
    const rank = !ws.every((w) => n.includes(w) || rest.includes(w)) ? 9 : short(n).startsWith(text) ? 0 : ws.every((w) => n.includes(w)) ? 1 : 2;
    return { s, i, rank };
  }).filter((x) => x.rank < 9).sort((a, b) => a.rank - b.rank || a.i - b.i).map((x) => x.s);
}

/** Rank skills for a goal and a project. Words that few skills use count most. */
export function recommend(goal: string, stack: string[] = []): Map<string, Advice> {
  const df = new Map<string, number>();
  for (const s of SKILLS) for (const w of s.words) df.set(w, (df.get(w) ?? 0) + 1);
  const goalWords = words(goal), stackWords = words(stack.join(" "));
  const score = (s: Skill, ws: string[]) => {
    const name = s.name.toLowerCase();
    const hits = ws.filter((w) => s.words.includes(w)).map((w): [string, number] => [w, Math.max(Math.log(SKILLS.length / df.get(w)!), 0.1) * (name.includes(w) ? 2.5 : 1)]).sort((a, b) => b[1] - a[1]);
    return { sum: hits.reduce((t, h) => t + h[1], 0), hits };
  };
  const ranked = SKILLS.map((s) => {
    const g = score(s, goalWords), p = score(s, stackWords);
    const total = g.sum + p.sum * (goalWords.length ? 0.35 : 1);
    const use = g.hits.length ? g : p;
    return { s, total, hits: use.hits, why: `${g.hits.length ? "Matches your goal" : "Fits this project"}: ${use.hits.slice(0, 3).map((h) => h[0]).join(", ")}` };
  }).filter((r) => r.hits.length && r.total > 2).sort((a, b) => b.total - a.total || (a.s.name < b.s.name ? -1 : 1));
  const best = ranked[0]?.total ?? 0, out = new Map<string, Advice>(), families = new Map<string, string>();
  let essential = 0;
  for (const { s, total, hits, why } of ranked.slice(0, 40)) {
    const family = short(s.name).replace(/-v\d+$/, ""), other = families.get(family);
    if (other && other !== s.name) { out.set(s.id, { label: "Redundant", why: `Covers the same ground as ${other}`, score: total, hits }); continue; }
    const label: Label = total >= best * 0.75 && essential < 3 ? (essential++, "Essential") : total >= best * 0.42 ? "Recommended" : "Optional";
    families.set(family, s.name);
    out.set(s.id, { label, why, score: total, hits });
  }
  return out;
}
const ORDER: Label[] = ["Essential", "Recommended", "Optional", "Redundant"];
/** What the app lists for typed text: suggestions first for a sentence, exact matches first for a word or two. */
export function results(q: string, stack: string[] = []) {
  const advice = recommend(q, stack);
  const extra = SKILLS.filter((s) => advice.has(s.id)).sort((a, b) => ORDER.indexOf(advice.get(a.id)!.label) - ORDER.indexOf(advice.get(b.id)!.label) || (a.name < b.name ? -1 : 1));
  if (!q.trim()) return { advice, rows: extra };
  const found = search(q);
  return { advice, rows: q.trim().split(/\s+/).length > 2 ? [...extra, ...found.filter((s) => !extra.includes(s))] : [...found, ...extra.filter((s) => !found.includes(s))] };
}
