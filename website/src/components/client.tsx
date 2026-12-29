"use client";
import { useEffect, useMemo, useRef, useState } from "react";
import { SKILLS, recommend, short } from "@/lib/deck";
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

const TRY = [GOAL, "Fix a slow Postgres query", "Review my code for security problems"];
/** Live ranking with its arithmetic shown. */
export function Ranking() {
  const [goal, setGoal] = useState(GOAL);
  const advice = useMemo(() => [...recommend(goal)].slice(0, 7), [goal]);
  const top = advice[0]?.[1].score ?? 1;
  return (
    <div className="rank">
      <label htmlFor="goal">What are you building?</label>
      <input id="goal" value={goal} onChange={(e) => setGoal(e.target.value)} autoComplete="off" spellCheck={false} className="font-display" />
      <div className="rank-try">{TRY.map((t) => <button key={t} type="button" onClick={() => setGoal(t)} aria-pressed={goal === t} className="link">{t}</button>)}</div>
      <ol aria-live="polite">
        {advice.length ? advice.slice(0, 6).map(([id, a]) => {
          const s = SKILLS.find((x) => x.id === id)!;
          return <li key={id} data-k={a.label} style={{ "--w": a.score / top } as React.CSSProperties}><i aria-hidden="true" /><b className="font-display">{short(s.name)}</b><span>{a.label}: {a.hits.map(([w, v]) => `${w} ${v.toFixed(1)}`).join(", ")}</span></li>;
        }) : <li className="none">No skill in the sample library matches. Try naming the thing you are making.</li>}
      </ol>
    </div>
  );
}
