"use client";
import { useState } from "react";

const MODELS = ["Opus", "Sonnet", "Haiku", "Fable"];
const LEVELS: [string, string, string][] = [
  ["Low", "a little", "Renames, small fixes, quick questions."],
  ["Medium", "it through", "Everyday work."],
  ["High", "hard", "A feature that touches several parts."],
  ["Extra high", "very hard", "Bugs that hide, code nobody remembers."],
  ["Max", "as hard as it can", "The one problem worth waiting for."],
];

/** Model and effort as one sentence. The leaning cards behind it are the effort control: press one, or drag across them. */
export function Dial() {
  const [model, setModel] = useState(0);
  const [effort, setEffort] = useState(2);
  return (
    <div className="dial">
      <p className="dial-line font-display" aria-live="polite">Let <b key={`m${model}`}>{MODELS[model]}</b> think <br /><b key={`e${effort}`}>{LEVELS[effort][1]}.</b></p>
      <fieldset className="dial-models">
        <legend>Model</legend>
        {MODELS.map((m, i) => <label key={m}><input type="radio" name="dial-model" checked={i === model} onChange={() => setModel(i)} />{m}</label>)}
      </fieldset>
      <fieldset className="dial-cards">
        <legend>Effort</legend>
        {LEVELS.map(([n, , d], i) => (
          <label key={n} data-lit={i <= effort || undefined} data-on={i === effort || undefined} style={{ "--k": i } as React.CSSProperties}
            onPointerDown={(e) => { (e.target as Element).releasePointerCapture?.(e.pointerId); setEffort(i); }} onPointerEnter={(e) => { if (e.buttons === 1) setEffort(i); }}>
            <input type="radio" name="dial-effort" checked={i === effort} onChange={() => setEffort(i)} aria-describedby="dial-use" /><span>{n}</span>
          </label>
        ))}
      </fieldset>
      <p id="dial-use" className="dial-use">{LEVELS[effort][2]}</p>
    </div>
  );
}
