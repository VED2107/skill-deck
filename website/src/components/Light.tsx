"use client";
import { useEffect, useRef, useState } from "react";

const VERT = "attribute vec2 p;void main(){gl_Position=vec4(p,0.,1.);}";
// Late sun through a window of three leaning slats. The result is only light: it is added to the wall and to the cards alike.
const FRAG = `precision highp float;
uniform vec2 size, aim; uniform float open, scroll, time, gust;
float rnd(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
void main() {
  vec2 p = gl_FragCoord.xy / size; float wide = size.x / size.y;
  float x = p.x * wide - (p.y - 0.5) * 0.577 - wide * 0.74 - aim.x * 0.06 - scroll * 0.7;
  float far = clamp(1.1 - p.x + (1.0 - p.y) * 0.3, 0.0, 1.4), soft = 0.012 + far * 0.05, light = 0.0;
  for (int i = 0; i < 3; i++) { // three slats, as in the mark; the wind moves each a little
    float n = float(i), sway = sin(time * 0.6 + n * 1.9) * (0.006 + gust * 0.022), at = (n - 1.0) * 0.44 + sway, half_ = 0.165 * open;
    light += smoothstep(-soft, soft, x - at + half_) * smoothstep(-soft, soft, at + half_ - x);
  }
  float dust = 0.0; vec2 g = vec2(p.x * wide, p.y) * 7.0 + vec2(time * 0.08 + gust * 0.3, -time * 0.04), c = floor(g); float r = rnd(c);
  if (r > 0.8) dust = smoothstep(0.03, 0.0, length(fract(g) - 0.5 - 0.3 * vec2(sin(time * 0.4 + r * 40.0), cos(time * 0.33 + r * 70.0)))) * (0.5 + 0.5 * sin(time * 0.7 + r * 90.0));
  float fall = smoothstep(1.02, 0.0, far) * mix(0.35, 1.0, smoothstep(0.0, 0.95, p.y));
  vec3 lit = vec3(0.40, 0.185, 0.082) * light * fall + vec3(0.9, 0.62, 0.38) * dust * light * fall * 0.5;
  gl_FragColor = vec4(max(vec3(0.0), lit * (1.0 - scroll * 0.92) + (rnd(gl_FragCoord.xy * 0.017) - 0.5) * 0.01), 0.0);
}`;

/** The living light of the hero: sun, a little dust, and a wind that also stirs the cards. Without WebGL the plain dark wall stays. */
export function Light() {
  const ref = useRef<HTMLCanvasElement>(null), [paused, setPaused] = useState(false), still = useRef(false);
  useEffect(() => { still.current = paused; }, [paused]);
  useEffect(() => {
    const el = ref.current!, gl = el.getContext("webgl", { antialias: false, powerPreference: "low-power" }); if (!gl) return;
    const prog = gl.createProgram()!;
    for (const [type, text] of [[gl.VERTEX_SHADER, VERT], [gl.FRAGMENT_SHADER, FRAG]] as const) { const s = gl.createShader(type)!; gl.shaderSource(s, text); gl.compileShader(s); gl.attachShader(prog, s); }
    gl.linkProgram(prog); if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return;
    gl.useProgram(prog); gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const p = gl.getAttribLocation(prog, "p"); gl.enableVertexAttribArray(p); gl.vertexAttribPointer(p, 2, gl.FLOAT, false, 0, 0);
    const at = Object.fromEntries(["size", "aim", "open", "scroll", "time", "gust"].map((n) => [n, gl.getUniformLocation(prog, n)]));
    const calm = matchMedia("(prefers-reduced-motion: reduce)").matches, cards = [...el.parentElement!.querySelectorAll<HTMLElement>(".pile-y > i")];
    let id = 0, last = 0, time = 4, open = calm ? 1 : 0, stir = 0, seen = true; const aim = [0, 0], goal = [0, 0];
    const wind = (t: number) => Math.max(0, Math.sin(t * 0.53) * Math.sin(t * 0.31 + 1) + 0.25 * Math.sin(t * 1.7)) * 0.7; // calm, then a gust, never on a beat
    const draw = () => {
      const scroll = calm ? 0 : Math.min(1, scrollY / innerHeight), blow = calm ? 0.1 : wind(time) + stir;
      gl.viewport(0, 0, el.width, el.height); gl.uniform2f(at.size, el.width, el.height); gl.uniform2f(at.aim, aim[0], aim[1]); gl.uniform1f(at.open, open); gl.uniform1f(at.scroll, scroll); gl.uniform1f(at.time, time); gl.uniform1f(at.gust, blow); gl.drawArrays(gl.TRIANGLES, 0, 3);
      if (!calm) cards.forEach((c, i) => c.style.setProperty("--tilt", `${((wind(time - (cards.length - i) * 0.14) * 6 + stir * 4) * Math.max(0, 1 - scroll * 2.5)).toFixed(2)}deg`)); // the gust runs through the file from front to back
    };
    const tick = (now: number) => {
      id = requestAnimationFrame(tick); const dt = Math.min(0.1, (now - last) / 1000); if (dt < 0.024) return; last = now; // about 40 frames a second is enough for slow light
      open += (1 - open) * (1 - Math.exp(-dt * 1.7)); if (still.current) { if (open < 0.995) draw(); return; }
      time += dt; stir *= Math.exp(-dt * 1.6); aim.forEach((v, i) => { aim[i] = v + (goal[i] - v) * (1 - Math.exp(-dt * 3)); }); draw();
    };
    const run = () => { cancelAnimationFrame(id); if (seen && !calm) id = requestAnimationFrame(tick); };
    const move = (e: PointerEvent) => { if (e.pointerType !== "mouse" || !seen) return; goal[0] = (e.clientX / innerWidth) * 2 - 1; goal[1] = 1 - (e.clientY / innerHeight) * 2; stir = Math.min(0.9, stir + Math.hypot(e.movementX, e.movementY) * 0.0011); };
    const fit = new ResizeObserver(() => { const k = 0.62; el.width = Math.ceil(el.clientWidth * k); el.height = Math.ceil(el.clientHeight * k); draw(); }); fit.observe(el);
    const io = new IntersectionObserver(([e]) => { seen = e.isIntersecting; run(); }); io.observe(el); addEventListener("pointermove", move, { passive: true });
    return () => { cancelAnimationFrame(id); fit.disconnect(); io.disconnect(); removeEventListener("pointermove", move); };
  }, []);
  return <><canvas ref={ref} aria-hidden="true" className="light-fall" /><button type="button" className="still" aria-label={paused ? "Play motion" : "Pause motion"} onClick={() => setPaused(!paused)}><svg viewBox="0 0 12 12" width="12" height="12" fill="currentColor" aria-hidden="true"><path d={paused ? "M2 1l9 5-9 5z" : "M2 1h3v10H2zM7 1h3v10H7z"} /></svg></button></>;
}
