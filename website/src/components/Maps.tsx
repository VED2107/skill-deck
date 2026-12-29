"use client";
import { useEffect, useRef, useState } from "react";
import { CATEGORIES, PRESETS, SKILLS, short } from "@/lib/deck";

/** A canvas that draws only when asked and only while it is on screen. */
function useCanvas(draw: (c: CanvasRenderingContext2D, w: number, h: number) => void) {
  const ref = useRef<HTMLCanvasElement>(null), last = useRef(draw), ask = useRef(() => {});
  useEffect(() => { last.current = draw; ask.current(); });
  useEffect(() => {
    const el = ref.current!, c = el.getContext("2d")!;
    let id = 0;
    const paint = () => { id = 0; const d = Math.min(devicePixelRatio, 2), w = el.clientWidth, h = el.clientHeight; if (el.width !== Math.round(w * d) || el.height !== Math.round(h * d)) { el.width = Math.round(w * d); el.height = Math.round(h * d); } c.setTransform(d, 0, 0, d, 0, 0); c.clearRect(0, 0, w, h); last.current(c, w, h); };
    ask.current = () => { id ||= requestAnimationFrame(paint); };
    const ro = new ResizeObserver(() => ask.current()); ro.observe(el);
    return () => { ro.disconnect(); cancelAnimationFrame(id); ask.current = () => {}; };
  }, []);
  return { ref, redraw: () => ask.current() };
}
const FONT = '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif';

// The app's own arrangement: interface skills on the left, engineering on the right.
const AT = [[-0.44, -0.4], [-0.1, -0.66], [-0.78, -0.14], [-0.28, 0.06], [0.26, -0.64], [0.62, -0.46], [0.4, -0.2], [0.8, -0.02], [0.38, 0.36], [-0.05, 0.6], [-0.38, 0.54], [-0.6, 0.2]];
const seen: Record<string, number> = {};
const STARS = SKILLS.map((s) => { const c = (CATEGORIES as readonly string[]).indexOf(s.category), k = (seen[s.category] = (seen[s.category] ?? -1) + 1), a = k * 2.399963, d = 13 * Math.sqrt(k); return { s, c, x: AT[c][0], y: AT[c][1], dx: d * Math.cos(a), dy: d * Math.sin(a) }; });

/** The app's constellation: the session in the middle, a line to each skill picked for it. */
export function Constellation() {
  const [on, setOn] = useState(() => SKILLS.findIndex((s) => s.name === "scroll-choreography"));
  const [picked, setPicked] = useState<number[]>(() => PRESETS[0][1].map((id) => SKILLS.findIndex((s) => s.id === id)));
  const size = useRef([0, 0]);
  const scale = (w: number) => Math.min(1.25, Math.max(0.62, w / 1000));
  const pos = (i: number) => { const [w, h] = size.current, s = STARS[i], k = scale(w); return [w / 2 + s.x * w * 0.46 + s.dx * k, h / 2 + s.y * h * 0.5 + s.dy * k]; };
  const { ref } = useCanvas((c, w, h) => {
    size.current = [w, h];
    c.lineWidth = 1.2; c.strokeStyle = "rgba(217,102,43,.75)";
    for (const j of picked) { const [x, y] = pos(j); c.beginPath(); c.moveTo(w / 2, h / 2); c.lineTo(x, y); c.stroke(); }
    const dot = (x: number, y: number, r: number, f: string) => { c.fillStyle = f; c.beginPath(); c.arc(x, y, r, 0, 7); c.fill(); };
    const [ax, ay] = pos(on); dot(ax, ay, 11, "#e8a548"); dot(ax, ay, 9, "#161412");
    STARS.forEach((_, i) => { const [x, y] = pos(i); dot(x, y, picked.includes(i) ? 6 : 3.4, picked.includes(i) ? "#d9662b" : "#c9c0b1"); });
    dot(w / 2, h / 2, 9, "#d9662b");
    c.textAlign = "center"; c.fillStyle = "#a0978a"; c.font = `${w < 700 ? 12 : 14}px ${FONT}`;
    CATEGORIES.forEach((t, i) => { const n = STARS.filter((s) => s.c === i).length; if (n) c.fillText(t, w / 2 + AT[i][0] * w * 0.46, h / 2 + AT[i][1] * h * 0.5 + 13 * Math.sqrt(n) * scale(w) + 20); });
  });
  const at = (e: React.PointerEvent) => { const r = ref.current!.getBoundingClientRect(); let best = -1, d = 40; STARS.forEach((_, i) => { const [x, y] = pos(i), v = Math.hypot(x - e.clientX + r.left, y - e.clientY + r.top); if (v < d) { d = v; best = i; } }); return best; };
  const toggle = (i: number) => setPicked((v) => (v.includes(i) ? v.filter((x) => x !== i) : [...v, i]));
  const s = SKILLS[on], has = picked.includes(on);
  return (
    <div>
      <canvas ref={ref} role="img" aria-label={`Map of ${SKILLS.length} sample skills grouped by kind, with lines from the session to the ${picked.length} selected ones`} className="block h-[80svh] min-h-96 w-full cursor-pointer touch-pan-y"
        onPointerMove={(e) => { const i = at(e); if (e.pointerType === "mouse" && i >= 0 && i !== on) setOn(i); }} onClick={(e) => { const i = at(e as unknown as React.PointerEvent); if (i >= 0) { setOn(i); toggle(i); } }} />
      <div className="wrap grid items-start gap-x-10 gap-y-3 md:grid-cols-[1fr_1.4fr_auto]">
        <p className="font-display text-2xl font-bold tracking-tight">{short(s.name)}</p>
        <p className="min-h-14 text-soft">{s.description}</p>
        <div className="flex gap-2">{([["Previous", -1], ["Next", 1]] as const).map(([t, d]) => <button key={t} type="button" onClick={() => setOn((on + d + SKILLS.length) % SKILLS.length)} className="min-h-11 cursor-pointer rounded-lg bg-raised px-4">{t}</button>)}<button type="button" onClick={() => toggle(on)} aria-pressed={has} className="min-h-11 w-24 cursor-pointer rounded-lg bg-ivory px-4 font-semibold text-ink">{has ? "Remove" : "Select"}</button></div>
      </div>
    </div>
  );
}

type MapData = { files: [string, number, number, number][]; groups: [string, number, number, number, number][]; links: number[] };
export function CodeMap() {
  const [data, setData] = useState<MapData | null>(null), [failed, setFailed] = useState(false);
  const [on, setOn] = useState(-1);
  const v = useRef({ yaw: 0.6, pitch: -0.35, vy: 0, drag: false, px: 0, py: 0, pts: new Float32Array(0) });
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => { // the file list is loaded only when the map comes near
    const io = new IntersectionObserver(([e]) => { if (!e.isIntersecting) return; io.disconnect(); fetch("/data/base-ui-map.json").then((r) => { if (!r.ok) throw r.status; return r.json(); }).then(setData).catch(() => setFailed(true)); }, { rootMargin: "600px" });
    io.observe(box.current!); return () => io.disconnect();
  }, []);
  const { ref, redraw } = useCanvas((c, w, h) => {
    if (!data) return;
    const { yaw, pitch } = v.current, R = Math.min(w * 0.46, h * 0.56), [sy, cy, sp, cp] = [Math.sin(yaw), Math.cos(yaw), Math.sin(pitch), Math.cos(pitch)];
    const at = (x: number, y: number, z: number) => { const a = x * cy + z * sy, b = -x * sy + z * cy, u = y * cp - b * sp, d = y * sp + b * cp, k = 2.6 / (2.6 + d); return [w / 2 + a * R * k, h / 2 + u * R * k, d]; };
    const n = data.files.length; if (v.current.pts.length !== n * 3) v.current.pts = new Float32Array(n * 3);
    const P = v.current.pts; data.files.forEach((f, i) => { const p = at(f[1] / 1000, f[2] / 1000, f[3] / 1000); P[i * 3] = p[0]; P[i * 3 + 1] = p[1]; P[i * 3 + 2] = p[2]; });
    const near = new Set<number>(); c.strokeStyle = "rgba(201,192,177,.07)"; c.lineWidth = 0.6; c.beginPath();
    for (let i = 0; i < data.links.length; i += 2) { const a = data.links[i], b = data.links[i + 1]; if (a === on) near.add(b); if (b === on) near.add(a); if (i % 6 === 0) { c.moveTo(P[a * 3], P[a * 3 + 1]); c.lineTo(P[b * 3], P[b * 3 + 1]); } } c.stroke();
    if (on >= 0) { c.strokeStyle = "rgba(232,165,72,.6)"; c.lineWidth = 1; c.beginPath(); near.forEach((b) => { c.moveTo(P[on * 3], P[on * 3 + 1]); c.lineTo(P[b * 3], P[b * 3 + 1]); }); c.stroke(); }
    for (let i = 0; i < n; i++) { const d = P[i * 3 + 2], r = 1.7 - d * 0.7; c.fillStyle = near.has(i) ? "#e8a548" : `rgba(243,236,223,${Math.max(0.18, 0.62 - d * 0.42)})`; c.fillRect(P[i * 3] - r, P[i * 3 + 1] - r, r * 2, r * 2); }
    if (on >= 0) { c.fillStyle = "#d9662b"; c.beginPath(); c.arc(P[on * 3], P[on * 3 + 1], 6, 0, 7); c.fill(); }
    c.font = `600 ${w < 700 ? 11 : 13}px ${FONT}`; c.textAlign = "center"; const used: number[][] = [];
    [...data.groups].sort((a, b) => b[4] - a[4]).forEach(([name, x, y, z, r]) => { const p = at(x / 1000, y / 1000, z / 1000), t = name.split("/").slice(-1)[0] || "root", m = c.measureText(t).width / 2 + 6, ly = p[1] - (r / 1000) * R - 5; if (used.some((u) => Math.abs(u[0] - p[0]) < u[2] + m && Math.abs(u[1] - ly) < 17)) return; used.push([p[0], ly, m]); c.fillStyle = p[2] > 0.35 ? "#a0978a" : "#f3ecdf"; c.fillText(t, p[0], ly); });
  });
  useEffect(() => {
    if (!data) return; const calm = matchMedia("(prefers-reduced-motion: reduce)").matches; let id = 0, live = false;
    const tick = () => { const s = v.current; if (!s.drag) { s.yaw += s.vy + (calm ? 0 : 0.0016); s.vy *= 0.94; } redraw(); if (live && (!calm || s.drag || Math.abs(s.vy) > 1e-4)) id = requestAnimationFrame(tick); };
    const io = new IntersectionObserver(([e]) => { live = e.isIntersecting; cancelAnimationFrame(id); if (live) id = requestAnimationFrame(tick); }); io.observe(ref.current!);
    return () => { io.disconnect(); cancelAnimationFrame(id); };
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [data]);
  const find = (e: React.PointerEvent) => { const r = ref.current!.getBoundingClientRect(), P = v.current.pts; let best = -1, d = 16; for (let i = 0; i < P.length / 3; i++) { const k = Math.hypot(P[i * 3] - e.clientX + r.left, P[i * 3 + 1] - e.clientY + r.top); if (k < d) { d = k; best = i; } } setOn(best); };
  const uses = data && on >= 0 ? data.links.reduce((t, x, i) => { if (x === on) t[i % 2]++; return t; }, [0, 0]) : [0, 0];
  return (
    <div ref={box}>
      <canvas ref={ref} role="img" aria-label="Rotating 3D map of the Base UI repository: files as points, folders as clusters, imports as lines" className="block h-[88svh] min-h-104 w-full cursor-grab touch-pan-y active:cursor-grabbing"
        onPointerDown={(e) => { e.currentTarget.setPointerCapture(e.pointerId); Object.assign(v.current, { drag: true, px: e.clientX, py: e.clientY, vy: 0 }); find(e); }}
        onPointerMove={(e) => { const s = v.current; if (!s.drag) return; s.vy = (e.clientX - s.px) * 0.005; s.yaw += s.vy; s.pitch = Math.max(-1.3, Math.min(1.3, s.pitch - (e.clientY - s.py) * 0.005)); s.px = e.clientX; s.py = e.clientY; redraw(); }}
        onPointerUp={() => { v.current.drag = false; }} onPointerCancel={() => { v.current.drag = false; }} />
      <p className="wrap min-h-14 text-soft" aria-live="polite">{failed ? "The map data did not load. Reload the page to try again." : !data ? "Loading the map." : on >= 0 ? <><b className="text-ivory [overflow-wrap:anywhere]">{data.files[on][0]}</b>. Imports {uses[0]}, imported by {uses[1]}.</> : "Drag to turn it. Press a point to see its imports."}</p>
    </div>
  );
}
