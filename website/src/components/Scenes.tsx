"use client";
import { useLayoutEffect } from "react";
import { gsap } from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";

/** Scroll scenes for the home page. The markup is complete without them; the matching layout is in globals.css under the same media query. */
export function Scenes() {
  useLayoutEffect(() => {
    gsap.registerPlugin(ScrollTrigger);
    const mm = gsap.matchMedia();
    mm.add("(prefers-reduced-motion: no-preference)", () => {
      gsap.timeline({ scrollTrigger: { trigger: ".hero-stage", start: "top 60%", end: "bottom 45%", scrub: 0.4 } })
        .to(".hero-window", { scale: 1.12, ease: "none" }, 0).to(".hero-slab", { xPercent: -26, ease: "none" }, 0);
      gsap.utils.toArray<HTMLElement>(".cards-get [data-card]").forEach((el, i) => gsap.fromTo(el, { x: () => innerWidth * (i === 1 ? 0.7 : -0.7) }, { x: 0, ease: "power3.out", scrollTrigger: { trigger: ".cards-get", start: "top 95%", end: "top 35%", scrub: 0.5, invalidateOnRefresh: true } }));
    });
    // The window comes together from its five panes.
    mm.add("(prefers-reduced-motion: no-preference) and (min-width: 768px)", () => {
      const tl = gsap.timeline({ scrollTrigger: { trigger: ".apart", start: "top 80%", end: "center 48%", scrub: 0.5 } });
      tl.from(".apart-body", { rotationX: 48, rotationZ: -22, scale: 0.78, ease: "power1.inOut" }, 0).from(".apart-card", { xPercent: -45, ease: "power2.out" }, 0);
      gsap.utils.toArray<HTMLElement>(".apart-body > *").forEach((el, i) => tl.from(el, { z: [170, 70, 0, 150, 330][i], ease: "power1.inOut" }, 0));
      // The hero window leans a little towards the pointer.
      if (!matchMedia("(hover: hover)").matches) return;
      const stage = document.querySelector<HTMLElement>(".hero-stage")!, win = stage.querySelector(".hero-window")!;
      gsap.set(win, { transformPerspective: 1600 });
      const rx = gsap.quickTo(win, "rotationX", { duration: 0.7, ease: "power3" }), ry = gsap.quickTo(win, "rotationY", { duration: 0.7, ease: "power3" });
      const move = (e: PointerEvent) => { rx((0.5 - e.clientY / innerHeight) * 3); ry((e.clientX / innerWidth - 0.5) * 4.5); };
      const rest = () => { rx(0); ry(0); };
      stage.parentElement!.addEventListener("pointermove", move); stage.parentElement!.addEventListener("pointerleave", rest);
      return () => { stage.parentElement!.removeEventListener("pointermove", move); stage.parentElement!.removeEventListener("pointerleave", rest); };
    });
    mm.add("(prefers-reduced-motion: no-preference) and (min-width: 1024px) and (min-height: 600px)", () => {
      const root = document.querySelector<HTMLElement>(".moves")!, panels = gsap.utils.toArray<HTMLElement>(".move");
      const tl = gsap.timeline({ scrollTrigger: { trigger: root, start: "top top", end: "bottom bottom", scrub: 0.35, invalidateOnRefresh: true } });
      // Each screen is uncovered by a 60 degree edge crossing the window.
      panels.slice(1).forEach((el, i) => {
        const w = { x: 1 };
        const cut = () => { const lean = innerHeight * 0.577, x = -lean + w.x * (innerWidth + lean); el.style.clipPath = w.x <= 0 ? "none" : `polygon(${x + lean}px 0, 200vw 0, 200vw 100%, ${x}px 100%)`; el.style.visibility = w.x >= 1 ? "hidden" : "visible"; };
        cut();
        tl.to(w, { x: 0, duration: 1, ease: "power1.inOut", onUpdate: cut }, i * 1.9 + 0.7);
        tl.fromTo(el.querySelectorAll(".move-text > *"), { x: 90 }, { x: 0, stagger: 0.06, duration: 0.6, ease: "power2.out" }, i * 1.9 + 1.05);
      });
      tl.to({}, { duration: 0.7 });
      gsap.timeline({ scrollTrigger: { trigger: ".split", start: "top 85%", end: "top 15%", scrub: 0.4 } })
        .from(".split figure:first-child", { xPercent: 52, ease: "none" }, 0).from(".split figure:last-child", { xPercent: -52, yPercent: -14, ease: "none" }, 0);
      return () => panels.forEach((el) => { el.style.clipPath = ""; el.style.visibility = ""; });
    });
    return () => mm.revert();
  }, []);
  return null;
}
