"use client";
import { useLayoutEffect, useRef } from "react";
import { gsap } from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";
import { CATEGORIES, SKILLS, short } from "@/lib/deck";

const GROUPS = CATEGORIES.map((c) => [c, SKILLS.filter((s) => s.category === c)] as const).filter((g) => g[1].length > 1);
const ROWS = 9;
const WALL = Array.from({ length: ROWS }, (_, r) => SKILLS.filter((_, i) => (i * 7) % ROWS === r).map((s) => `/${short(s.name)}`));
const Wall = ({ lit = false }) => <div className={lit ? "wall lit" : "wall"}>{WALL.map((r, i) => <p key={i} data-row={i}>{r.map((n) => <span key={n}>{n}</span>)}</p>)}</div>;

/** A wall of names in the dark: only those the light falls on can be read. Then the card with the claim grows over everything and holds them all, in order. */
export function Sort() {
  const root = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    gsap.registerPlugin(ScrollTrigger);
    const mm = gsap.matchMedia(root);
    mm.add("(prefers-reduced-motion: no-preference)", () => {
      const q = <T extends HTMLElement>(s: string) => root.current!.querySelector<T>(s)!;
      const stage = q(".stage"), lit = q(".lit"), slab = q(".slab"), claim = q(".claim"), known = q(".known");
      const s = { beam: 0, aim: 0, grow: 0 }, T = 0.577;
      const draw = () => {
        const w = stage.clientWidth, h = stage.clientHeight, half = Math.max(90, w * 0.13), x = w * (0.12 + s.beam * 0.86) + s.aim * w * 0.3, l = (h / 2) * T;
        lit.style.clipPath = `polygon(${x - half + l}px 0, ${x + half + l}px 0, ${x + half - l}px 100%, ${x - half - l}px 100%)`;
        // The known list is seen through the shape of the claim's own card, which grows past the screen.
        const g = s.grow, far = w + h, top = claim.offsetTop, low = top + claim.offsetHeight, cy = (top + low) / 2, L = claim.offsetLeft + slab.offsetLeft, R = L + slab.offsetWidth;
        const t = top * (1 - g), b = low + (h - low) * g, xl = L - far * g, xr = R + far * g, at = (e: number, y: number) => `${e + (cy - y) * T}px ${y}px`;
        known.style.clipPath = g >= 1 ? "none" : `polygon(${at(xl, t)}, ${at(xr, t)}, ${at(xr, b)}, ${at(xl, b)})`;
        known.style.visibility = g > 0 ? "visible" : "hidden";
      };
      const tl = gsap.timeline({ defaults: { ease: "none" }, onUpdate: draw, scrollTrigger: { trigger: root.current, start: "top bottom", end: "bottom bottom", scrub: 0.4, invalidateOnRefresh: true, onRefresh: draw } });
      tl.to(s, { beam: 1, duration: 0.62 }, 0);
      gsap.utils.toArray<HTMLElement>("[data-row]").forEach((el) => { const i = +el.dataset.row!; tl.fromTo(el, { xPercent: i % 2 ? -34 : -4 }, { xPercent: i % 2 ? -10 : -30, duration: 0.75 }, 0); });
      tl.to(".claim-text", { opacity: 0, duration: 0.05 }, 0.58).to(s, { grow: 1, duration: 0.17, ease: "power2.in" }, 0.6)
        .fromTo(".answer", { x: -120, opacity: 0 }, { x: 0, opacity: 1, duration: 0.1, ease: "power2.out" }, 0.74)
        .fromTo(".groups section", { y: 46, opacity: 0 }, { y: 0, opacity: 1, duration: 0.08, stagger: 0.008, ease: "power2.out" }, 0.76).to({}, { duration: 0.08 });
      const aim = gsap.quickTo(s, "aim", { duration: 0.8, ease: "power3", onUpdate: draw });
      const move = (e: PointerEvent) => { if (e.pointerType === "mouse") aim(e.clientX / innerWidth - 0.5); };
      stage.addEventListener("pointermove", move); draw();
      return () => { stage.removeEventListener("pointermove", move); for (const el of [lit, known]) { el.style.clipPath = ""; el.style.visibility = ""; } };
    });
    return () => mm.revert();
  }, []);
  return (
    <div ref={root} className="sort">
      <div className="stage">
        <div className="walls" aria-hidden="true"><Wall /><Wall lit /></div>
        <div className="claim"><i className="slab" aria-hidden="true" /><div className="claim-text"><h2>Installed is not the same as remembered.</h2><p className="lede">You have dozens of skills. To use one, you have to recall its name.</p></div></div>
        <div className="known">
          <p className="answer font-display">Skill Deck knows them for you.</p>
          <div className="groups">{GROUPS.map(([c, list]) => <section key={c}><h3>{c}</h3><ul>{list.map((s) => <li key={s.id}>{short(s.name)}</li>)}</ul></section>)}</div>
        </div>
      </div>
    </div>
  );
}
