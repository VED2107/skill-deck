"use client";
import { useEffect, useId, useMemo, useRef, useState } from "react";
import { CATEGORIES, FAVORITES, FILTERS, PRESETS, SKILLS, SOURCES, results, short, type Skill } from "@/lib/deck";
import { Mark } from "./Mark";

type Stage = "Selected" | "Queued" | "Delivered" | "Loaded";
type Session = { model: string; effort: string; name: string; status: "idle" | "busy"; picked: string[]; stage: Record<string, Stage> };
const START: Session[] = [
  { model: "Opus", effort: "High", name: "atlas-portfolio", status: "idle", picked: [], stage: {} },
  { model: "Sonnet", effort: "Medium", name: "harbor-api", status: "busy", picked: [], stage: {} },
];
const OPTIONS = { model: ["Opus", "Sonnet", "Haiku", "Fable"], effort: ["Low", "Medium", "High", "Extra high", "Max"] };
const byId = new Map(SKILLS.map((s) => [s.id, s]));
const VIEWS = ["For this project", "Selected", "Favorites", "All skills", "Presets"] as const;
export const GOAL = "Build a cinematic portfolio with advanced interactions.";

/** What the app's bridge adds to the session, word for word. */
function message(ids: string[]) {
  return `The user picked these skills in Skill Deck for this session. Load each one before continuing, then apply it where it fits:\n${ids.map((i) => `- ${byId.get(i)!.name}: call the Skill tool with skill "${byId.get(i)!.name}"`).join("\n")}`;
}

export function Deck({ quick = false, initial = "", autoFocus = false }: { quick?: boolean; initial?: string; autoFocus?: boolean }) {
  const [view, setView] = useState<string>("For this project");
  const [text, setText] = useState(initial);
  const [tags, setTags] = useState<string[]>([]);
  const [showSources, setShowSources] = useState(false);
  const [cursor, setCursor] = useState(0);
  const [sessions, setSessions] = useState(START);
  const [at, setAt] = useState(0);
  const [favorites, setFavorites] = useState(FAVORITES);
  const [menu, setMenu] = useState<"" | "model" | "effort">("");
  const [note, setNote] = useState("");
  const [sent, setSent] = useState<string[] | null>(null);
  const timers = useRef<ReturnType<typeof setTimeout>[]>([]);
  const list = useRef<HTMLUListElement>(null);
  const uid = useId();
  const session = sessions[at];
  useEffect(() => () => timers.current.forEach(clearTimeout), []);

  const { rows, advice } = useMemo(() => {
    const r = results(text, at === 0 ? ["Next.js", "React", "Tailwind", "Motion", "TypeScript"] : ["Postgres", "Docker"]);
    const typed = text.trim() !== "";
    let v: Skill[] = view === "For this project" ? (typed || !tags.length ? r.rows : SKILLS) : typed ? r.rows.filter((s) => !r.advice.has(s.id) || s.words.some((w) => text.toLowerCase().includes(w))) : SKILLS;
    if (view === "Selected") v = v.filter((s) => session.picked.includes(s.id));
    if (view === "Favorites") v = v.filter((s) => favorites.includes(s.id));
    if ((CATEGORIES as readonly string[]).includes(view)) v = v.filter((s) => s.category === view);
    const kinds = tags.filter((t) => FILTERS.some((f) => f[0] === t)).flatMap((t) => FILTERS.find((f) => f[0] === t)![1]);
    const from = tags.filter((t) => SOURCES.includes(t));
    return { advice: r.advice, rows: v.filter((s) => (!kinds.length || kinds.includes(s.category)) && (!from.length || from.includes(s.source))) };
  }, [text, view, tags, at, favorites, session.picked]);
  const here = Math.min(cursor, Math.max(rows.length - 1, 0));
  const current = rows[here];
  const tokens = session.picked.reduce((t, i) => t + byId.get(i)!.tokens, 0);

  const patch = (i: number, f: (s: Session) => Session) => setSessions((v) => v.map((s, k) => (k === i ? f(s) : s)));
  const toggle = (id: string) => { setNote(""); patch(at, (s) => ({ ...s, picked: s.picked.includes(id) ? s.picked.filter((x) => x !== id) : [...s.picked, id], stage: { ...s.stage, [id]: "Selected" } })); };
  const go = (v: string) => { setView(v); setCursor(0); setNote(""); };
  const usePreset = (ids: string[]) => { patch(at, (s) => ({ ...s, picked: ids, stage: Object.fromEntries(ids.map((i) => [i, "Selected" as Stage])) })); setText(""); setTags([]); go("Selected"); };
  function apply() {
    const ids = session.picked, i = at;
    if (!ids.length) return setNote("Nothing selected. Tick a skill first.");
    const all = (g: Stage) => (s: Session): Session => ({ ...s, stage: { ...s.stage, ...Object.fromEntries(ids.map((x) => [x, g])) } });
    patch(i, all("Queued"));
    setNote(`${ids.length} ${ids.length === 1 ? "skill" : "skills"} applied to ${session.name}. ${session.status === "busy" ? "Claude gets it at its next step." : "Claude gets it with your next prompt."}`);
    setSent(ids);
    timers.current.forEach(clearTimeout);
    timers.current = [setTimeout(() => patch(i, all("Delivered")), 1400), ...ids.map((x, k) => setTimeout(() => patch(i, (s) => ({ ...s, stage: { ...s.stage, [x]: "Loaded" } })), 2300 + k * 450))];
  }
  function key(e: React.KeyboardEvent) {
    const move = (d: number) => { e.preventDefault(); const n = Math.max(0, Math.min(rows.length - 1, here + d)); setCursor(n); list.current?.children[n]?.scrollIntoView({ block: "nearest" }); };
    if (e.key === "ArrowDown") move(1); else if (e.key === "ArrowUp") move(-1);
    else if (e.key === "Enter" && e.ctrlKey) { e.preventDefault(); apply(); }
    else if (e.key === "Enter" && current && view !== "Presets") { e.preventDefault(); toggle(current.id); }
    else if (e.key === "Escape" && text) { e.preventDefault(); e.stopPropagation(); setText(""); }
  }
  const count = (v: string) => (v === "Selected" ? session.picked.length : v === "Favorites" ? favorites.length : v === "All skills" ? SKILLS.length : v === "Presets" ? PRESETS.length : null);
  const chip = (t: string, label = t) => <button key={t} type="button" className="d-chip" aria-pressed={tags.includes(t)} onClick={() => { setTags((v) => (v.includes(t) ? v.filter((x) => x !== t) : [...v, t])); setCursor(0); }}>{label}</button>;

  return (
    <div className="deck" data-quick={quick || undefined} role="group" aria-label="Interactive demo of Skill Deck with sample skills">
      <div className="d-title"><Mark className="h-3.5" /><b>Skill Deck</b><span className="d-demo">Interactive demo, sample skills</span></div>
      <div className="d-body">
        {!quick && (
          <nav className="d-side" aria-label="Demo views">
            {VIEWS.map((v) => <button key={v} type="button" aria-current={view === v || undefined} onClick={() => go(v)}><span>{v}</span><i>{count(v)}</i></button>)}
            <hr />
            {CATEGORIES.map((c) => <button key={c} type="button" aria-current={view === c || undefined} onClick={() => go(c)}><span>{c}</span><i>{SKILLS.filter((s) => s.category === c).length}</i></button>)}
          </nav>
        )}
        <div className="d-main">
          <div className="d-search">
            <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.6" /><path d="m10.5 10.5 3.6 3.6" /></svg>
            <input value={text} autoFocus={autoFocus} onChange={(e) => { setText(e.target.value); setCursor(0); if (view === "Selected") setView("For this project"); }} onKeyDown={key} placeholder="Search skills, or describe what you are building" aria-label="Search sample skills, or describe what you are building"
              role="combobox" aria-expanded="true" aria-controls={`${uid}-list`} aria-activedescendant={current && view !== "Presets" ? `${uid}-${here}` : undefined} />
            {text && <button type="button" className="d-quiet" onClick={() => setText("")}>Clear</button>}
          </div>
          <div className="d-chips">
            {FILTERS.map(([f]) => chip(f))}
            <button type="button" className="d-chip" aria-expanded={showSources} onClick={() => setShowSources(!showSources)}>Source {showSources ? "−" : "+"}</button>
            {showSources && <div className="d-sources">{SOURCES.map((s) => chip(s, s.replace("Plugin: ", "")))}</div>}
          </div>
          {view === "Presets" ? (
            <ul className="d-list">{PRESETS.map(([n, ids]) => (
              <li key={n}><button type="button" className="d-preset" onClick={() => usePreset(ids)}><b>{n}</b><span>{ids.map((i) => short(byId.get(i)!.name)).join(", ")}</span></button></li>
            ))}</ul>
          ) : rows.length ? (
            <ul className="d-list" ref={list} id={`${uid}-list`} role="listbox" aria-label="Sample skills" aria-multiselectable="true">
              {rows.map((s, i) => {
                const on = session.picked.includes(s.id), a = advice.get(s.id), stage = session.stage[s.id] ?? "Selected";
                return (
                  <li key={s.id} id={`${uid}-${i}`} role="option" aria-selected={on} data-here={i === here || undefined} onClick={() => { setCursor(i); toggle(s.id); }}>
                    <span className="d-check" data-on={on || undefined} aria-hidden="true">{on && <svg viewBox="0 0 12 12"><path d="m2.5 6.2 2.4 2.4 4.6-5" /></svg>}</span>
                    <span className="d-text"><b>{s.name}</b><span>{view === "For this project" && !text && a ? a.why : s.description}</span></span>
                    <span className="d-state" data-k={on ? stage : a?.label}>{on ? stage : a?.label ?? s.source.replace("Plugin: ", "")}</span>
                  </li>
                );
              })}
            </ul>
          ) : (
            <p className="d-empty"><b>{view === "Selected" && !text ? "No skills selected" : "Nothing matches"}</b>{view === "Selected" && !text ? "Tick a skill, or start from a preset." : "Try fewer words, or clear a filter."}</p>
          )}
        </div>
        {!quick && (
          <aside className="d-info" aria-label="Skill details">
            {current && <>
              <h4>{current.name.replace(":", ": ")}</h4>
              {advice.has(current.id) && <p className="d-why">{advice.get(current.id)!.label}. {advice.get(current.id)!.why}</p>}
              <p>{current.description}</p>
              <dl><dt>Source</dt><dd>{current.source}</dd><dt>Category</dt><dd>{current.category}</dd></dl>
              <div className="d-acts">
                <button type="button" onClick={() => toggle(current.id)}>{session.picked.includes(current.id) ? "Remove" : "Select"}</button>
                <button type="button" aria-pressed={favorites.includes(current.id)} aria-label="Favorite" onClick={() => setFavorites((v) => (v.includes(current.id) ? v.filter((x) => x !== current.id) : [...v, current.id]))}><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 13.4 2.9 8.5a3.2 3.2 0 0 1 4.6-4.5l.5.6.5-.6a3.2 3.2 0 0 1 4.6 4.5Z" /></svg></button>
              </div>
            </>}
          </aside>
        )}
      </div>
      <div className="d-picks" role="status">
        {menu ? <><span className="d-hint">{menu === "model" ? "Also the default for new sessions" : "How hard Claude thinks, for this session"}</span>{OPTIONS[menu].map((o) => <button type="button" key={o} className="d-opt" aria-pressed={session[menu] === o} onClick={() => { setSessions((all) => all.map((x, i) => (i === at ? { ...x, [menu]: o } : x))); setNote(menu === "model" ? `Switching ${session.name} to ${o}.` : `Setting ${session.name} to ${o.toLowerCase()} effort.`); setMenu(""); }}>{o}</button>)}</> : note ? <span className="d-note">{note}</span> : session.picked.length ? <>{session.picked.map((i) => <button type="button" key={i} onClick={() => toggle(i)} aria-label={`Remove ${byId.get(i)!.name}`} data-k={session.stage[i]}>{short(byId.get(i)!.name)}</button>)}</> : <span>Nothing selected. Press Enter to select the highlighted skill.</span>}
      </div>
      <div className="d-dock">
        <button type="button" className="d-session" onClick={() => { setAt((at + 1) % sessions.length); setNote(""); setCursor(0); setSent(null); }} aria-label={`Session ${session.name}. Press to switch.`}><i />{session.name}<small>{at + 1}/{sessions.length}</small></button>
        {(["model", "effort"] as const).map((k) => <button type="button" key={k} className="d-chip d-pick" aria-expanded={menu === k} aria-label={`${k === "model" ? "Model" : "Effort"} ${session[k]}. Press to change.`} onClick={() => { setMenu(menu === k ? "" : k); setNote(""); }}>{session[k]}<svg viewBox="0 0 8 5" aria-hidden="true"><path d="M1 1l3 3 3-3" /></svg></button>)}
        <span className="d-cost">{tokens ? `${tokens.toLocaleString("en")} tokens` : ""}</span>
        <button type="button" className="d-apply" onClick={apply}>Apply<kbd>Ctrl Enter</kbd></button>
      </div>
      {sent && <div className="d-sent"><p>Simulated. In the app, this is the text Claude receives in <b>{session.name}</b>:</p><pre>{message(sent)}</pre></div>}
    </div>
  );
}
