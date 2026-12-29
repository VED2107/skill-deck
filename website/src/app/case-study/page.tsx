import type { Metadata } from "next";
import { Article } from "@/components/Article";

export const metadata: Metadata = { title: "Case study: a lighter Claude Code setup", description: "What we measured and changed in one heavily extended Claude Code installation. Separate from Skill Deck.", alternates: { canonical: "/case-study" } };
export default function Page() {
  return (
    <Article title="A lighter Claude Code" lede="Before Skill Deck there was a slow setup. This is what we measured on one laptop, and what helped.">
      <p><b>These results do not come from Skill Deck.</b> The app makes none of these changes to your PC and does not make Claude faster. They come from tuning one personal installation, and yours will differ.</p>
      <h2>The setup</h2>
      <p>A four-core Core i5-10300H laptop with 16 GB of memory, Windows 11, a fast drive for the system and a slow one for the projects. Claude Code with many plugins, hooks and connectors, and around a thousand skills.</p>
      <h2>What changed</h2>
      <div className="scroll"><table><thead><tr><th>Measured</th><th>Before</th><th>After</th></tr></thead><tbody>
        <tr><td>Context used before the first prompt</td><td>55,700 tokens</td><td>37,200 tokens</td></tr><tr><td>Playwright connector start</td><td>2,204 ms</td><td>382 ms</td></tr><tr><td>First search in a large repository</td><td>11.5 s</td><td>2.4 s</td></tr><tr><td>Status line, each time it draws</td><td>432 ms</td><td>44 ms</td></tr></tbody></table></div>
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
