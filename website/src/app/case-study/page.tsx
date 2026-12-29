import type { Metadata } from "next";
import { Article } from "@/components/Article";

export const metadata: Metadata = { title: "Case study: a lighter Claude Code setup", description: "What we measured and changed in one heavily extended Claude Code installation. Separate from Skill Deck.", alternates: { canonical: "/case-study" } };
const ROWS: [string, string, string, number][] = [["Context used before the first prompt", "55,700 tokens", "37,200 tokens", 37.2 / 55.7], ["Playwright connector start", "2,204 ms", "382 ms", 382 / 2204], ["First search in a large repository", "11.5 s", "2.4 s", 2.4 / 11.5], ["Status line, each time it draws", "432 ms", "44 ms", 44 / 432]];
/** Before and after, drawn to scale within each row. */
const Before = () => <div className="light overflow-clip pt-16"><dl className="scale">{ROWS.map(([k, a, b, r]) => <div key={k}><dt>{k}</dt><dd><i aria-hidden="true" /><span><small>Before</small> {a}</span></dd><dd style={{ "--w": r } as React.CSSProperties}><i aria-hidden="true" /><span><small>After</small> {b}</span></dd></div>)}</dl></div>;
export default function Page() {
  return (
    <Article path="/case-study" title="A lighter Claude Code." lede="Before Skill Deck there was a slow setup. This is what we measured on one laptop, and what helped." wide={<Before />}>
      <p><b>These results do not come from Skill Deck.</b> The app makes none of these changes to your PC and does not make Claude faster. They come from tuning one personal installation, and yours will differ.</p>
      <h2>The setup</h2>
      <p>A four-core Core i5-10300H laptop with 16 GB of memory, Windows 11, a fast drive for the system and a slow one for the projects. Claude Code with many plugins, hooks and connectors, and around a thousand skills.</p>
      <h2>What helped</h2>
      <h3>Showing Claude fewer descriptions</h3><p>Each installed skill can put its name and description into every session. Most were duplicates or rarely used. Hiding them from the automatic list, while keeping them installed, gave back about a third of the starting context. Finding the hidden ones again became the next problem, and that is where Skill Deck began.</p>
      <h3>Starting programs directly</h3><p>Several connectors started through <code>npx</code>, which checks packages before it runs anything. A fixed, local copy skips that.</p>
      <h3>Reading a repository from its pack</h3><p>On a slow drive, a first search opens thousands of files. Git already holds the same content in one packed file, and searching that avoids most of the waiting.</p>
      <h3>One process instead of many</h3><p>The status line started several shells for each redraw. On Windows, starting a process costs more than the work it does.</p>
      <h2>What did not help</h2>
      <p>None of this changes how fast the model answers. Security hooks and required checks were left in place, even where they cost time.</p>
    </Article>
  );
}
