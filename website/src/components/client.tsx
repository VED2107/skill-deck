"use client";
import { useEffect, useMemo, useRef, useState } from "react";
import { SKILLS, recommend, short, type Label } from "@/lib/deck";
import { Deck, GOAL } from "./Deck";

/** Adds entrances to anything marked data-rise, once, when it comes into view. */
export function Rise() {
  useEffect(() => {
    const io = new IntersectionObserver((es) => es.forEach((e) => { if (e.isIntersecting) { e.target.classList.add("in"); io.unobserve(e.target); } }), { rootMargin: "0px 0px -8% 0px" });
    document.querySelectorAll("[data-rise]").forEach((e) => io.observe(e));
    return () => io.disconnect();
  }, []);
  return null;
}

/** The site answers to the app's own shortcut: Ctrl+Shift+K opens the quick deck over the page. */
export function Shortcut() {
  const box = useRef<HTMLDialogElement>(null);
  const [open, setOpen] = useState(false);
  const show = () => { setOpen(true); box.current?.showModal(); };
  useEffect(() => {
    const down = (e: KeyboardEvent) => { if (e.ctrlKey && e.shiftKey && e.code === "KeyK") { e.preventDefault(); if (box.current?.open) box.current.close(); else show(); } };
    addEventListener("keydown", down);
    return () => removeEventListener("keydown", down);
  }, []);
  return (
    <>
      <button type="button" onClick={show} className="group flex cursor-pointer items-center gap-3 text-left" aria-label="Open the quick deck demo. Shortcut: Control Shift K">
        <span className="flex gap-1.5" aria-hidden="true">{["Ctrl", "Shift", "K"].map((k) => <kbd key={k} className="grid h-11 min-w-11 place-items-center rounded-lg bg-ivory px-3 text-[0.9375rem] font-semibold text-ink transition-transform duration-150 group-hover:translate-y-0.5 group-active:translate-y-1">{k}</kbd>)}</span>
        <span className="max-w-40 text-[0.9375rem] leading-snug text-soft">Works on this page too. Press it.</span>
      </button>
      <dialog ref={box} className="over" aria-label="Quick deck demo" onClose={() => setOpen(false)} onClick={(e) => { if (e.target === box.current) box.current.close(); }}>
        {open && <><Deck quick autoFocus /><button type="button" onClick={() => box.current?.close()} className="mx-auto mt-3 block min-h-11 cursor-pointer px-4 text-soft">Close</button></>}
      </dialog>
    </>
  );
}

const TONE: Record<Label, string> = { Essential: "bg-orange", Recommended: "bg-ink", Optional: "bg-ink-soft/60", Redundant: "bg-ink-soft/40" };
const TRY = [GOAL, "Fix a slow Postgres query", "Review my code for security problems"];
/** Live ranking with its arithmetic shown. */
export function Ranking() {
  const [goal, setGoal] = useState(GOAL);
  const advice = useMemo(() => [...recommend(goal)].slice(0, 7), [goal]);
  const top = advice[0]?.[1].score ?? 1;
  return (
    <div>
      <label className="block text-ink-soft" htmlFor="goal">What are you building?</label>
      <input id="goal" value={goal} onChange={(e) => setGoal(e.target.value)} autoComplete="off" className="mt-2 w-full rounded-lg bg-stone px-4 py-4 font-display text-[clamp(1.05rem,1.9vw,1.6rem)] font-semibold tracking-tight outline-offset-2" />
      <div className="mt-3 flex flex-wrap gap-x-5 gap-y-1">{TRY.map((t) => <button key={t} type="button" onClick={() => setGoal(t)} aria-pressed={goal === t} className="link min-h-9 cursor-pointer text-left text-[0.9375rem] text-ink-soft aria-pressed:text-ink aria-pressed:no-underline">{t}</button>)}</div>
      <ol className="mt-8 grid gap-1" aria-live="polite">
        {advice.length ? advice.map(([id, a]) => {
          const s = SKILLS.find((x) => x.id === id)!;
          return (
            <li key={id} className="relative grid grid-cols-[minmax(0,1fr)_auto] items-baseline gap-x-4 py-3">
              <span className="truncate text-lg font-semibold">{short(s.name)}</span><span className="text-[0.9375rem] text-ink-soft">{a.label}</span>
              <span className="col-span-2 mt-1.5 flex h-2 w-full origin-left gap-0.5" aria-hidden="true">{a.hits.map(([w, v]) => <i key={w} className={`h-full rounded-[2px] ${TONE[a.label]}`} style={{ width: `${(v / top) * 100}%`, transform: "skewX(-30deg)", transition: "width 420ms var(--out)" }} />)}</span>
              <span className="col-span-2 mt-1.5 text-[0.9375rem] text-ink-soft">{a.hits.map(([w, v]) => `${w} ${v.toFixed(1)}`).join(", ")}</span>
            </li>
          );
        }) : <li className="py-6 text-ink-soft">No skill in the sample library matches. Try naming the thing you are making.</li>}
      </ol>
    </div>
  );
}
