import type { Metadata } from "next";
import Image, { type StaticImageData } from "next/image";
import Link from "next/link";
import { Article } from "@/components/Article";
import presets from "@/shots/presets.png";
import effort from "@/shots/effort.png";
import settings from "@/shots/settings.png";

const Shot = ({ src, alt }: { src: StaticImageData; alt: string }) => <Image loading="eager" src={src} alt={alt} sizes="(max-width: 800px) 92vw, 760px" className="shot my-6" />;
export const metadata: Metadata = { title: "Documentation", description: "How to use Skill Deck: search, presets, scopes, sessions, models, effort, the codebase map and every keyboard shortcut.", alternates: { canonical: "/docs" } };
const KEYS = [["Ctrl+Shift+K", "Open the quick deck, from any program"], ["Up, Down, Page Up, Page Down", "Move through the list"], ["Enter", "Select or remove the highlighted skill"], ["Ctrl+Enter", "Apply the selection"], ["Ctrl+Backspace", "Clear the selection"], ["Ctrl+Tab", "Next session"], ["Ctrl+J", "Next scope"], ["Ctrl+D", "Add to favorites"], ["Ctrl+S", "Save the selection as a preset"], ["Ctrl+E", "Quick deck or full deck"], ["Ctrl+M", "Constellation"], ["Ctrl+G", "Codebase"], ["Ctrl+Comma", "Settings"], ["Tab, Shift+Tab", "Move between controls"], ["Esc", "Clear the search, then close"]];
export default function Page() {
  return (
    <Article path="/docs" title="Learn the deck." lede="Search, apply, model, effort, code map and every key." art={<div className="art-keys" aria-hidden="true">{["Ctrl", "Shift", "K"].map((k) => <kbd key={k}><span>{k}</span></kbd>)}</div>}>
      <p>Setting up is on its own page: <Link href="/install">Install, update and remove</Link>.</p>
      <h2>Find skills</h2>
      <p>Type a name, or describe the work. For a word or two, exact matches come first. For a sentence, suggestions come first, each with the words that matched.</p>
      <p>Narrow the list with the chips under the search field, or type them: <code>#security review</code>, <code>#ui dark dashboard</code>. Two kinds together show more. A kind and a source together show less.</p>
      <div className="scroll"><table><thead><tr><th>Label</th><th>Meaning</th></tr></thead><tbody>
        <tr><td>Essential, Recommended, Optional</td><td>How strongly the skill’s words match yours, compared with the best match</td></tr>
        <tr><td>Redundant</td><td>Covers the same ground as a skill higher in the list</td></tr>
        <tr><td>Conflicts</td><td>Sets a different visual direction than one you already picked</td></tr>
        <tr><td>Unavailable</td><td>Its plugin is off, or its author allows only you to start it</td></tr></tbody></table></div>
      <h2>Apply a selection</h2>
      <p>First check the session at the bottom left, then choose how long the selection lasts:</p>
      <ul><li><b>Next prompt</b>: one request only</li><li><b>Session</b>: until the session ends. After Claude compacts the conversation, the selection is given again</li><li><b>Project</b>: also the default for new sessions in this project</li><li><b>All projects</b>: the default for every new session</li></ul>
      <p>If Claude is working, it gets the selection after its current step. Otherwise it goes along with your next prompt. Skill Deck never types, sends or interrupts anything.</p>
      <div className="scroll"><table><thead><tr><th>State</th><th>Meaning</th></tr></thead><tbody><tr><td>Selected</td><td>Chosen here, not applied yet</td></tr><tr><td>Queued</td><td>Waiting for Claude’s next step or your next prompt</td></tr><tr><td>Delivered</td><td>Claude was told to load it</td></tr><tr><td>Loaded</td><td>Claude loaded the skill or read its file</td></tr></tbody></table></div>
      <h2>Presets and favorites</h2>
      <p>Save preset keeps the current combination under a name. Pressing a preset selects its skills; nothing reaches Claude before you press Apply. The heart keeps single skills close.</p>
      <Shot src={presets} alt="The Presets view with three saved combinations" />
      <h2>Codebase</h2>
      <p>The map shows the project Claude is working in. Drag to turn it, scroll to zoom, press a file to see what it defines and who uses it. Mark a file or folder as the focus and press Apply, and Claude is told to start there. Files Claude has used are amber.</p>
      <p>Claude has the same map as a tool named <code>codebase_map</code>. It answers with paths, definitions, line numbers and imports. It shows every file except what Git ignores and generated folders such as <code>node_modules</code>. It opens about 25 types of source file; documents, images and settings are listed by name and size. The first reading of a very large repository can take a minute; later ones take well under a second.</p>
      <h2>Model</h2>
      <p>The button beside the session lists the models your Claude Code offers. The change takes effect at Claude’s next step. As in Claude Code’s own <code>/config</code>, it also becomes the default for new sessions.</p>
      <h2>Effort</h2>
      <p>Next to the model, this sets how hard Claude thinks: low, medium, high, extra high or max. It counts for this session only, from Claude’s next step, and leaves your Claude Code settings alone. More effort takes longer and uses more of your plan. If you later use <code>/effort</code> in Claude Code, that choice wins. Subagents keep their own effort, and a model without effort levels shows no button.</p>
      <Shot src={effort} alt="The effort levels low, medium, high, extra high and max above the bottom bar" />
      <h2>Keyboard</h2>
      <div className="scroll"><table><tbody>{KEYS.map(([k, v]) => <tr key={k}><th scope="row"><span className="keys">{k.split(", ").map((x) => <span key={x}>{x.split("+").map((y) => <kbd key={y}>{y}</kbd>)}</span>)}</span></th><td>{v}</td></tr>)}</tbody></table></div>
      <h2>Settings</h2>
      <Shot src={settings} alt="Settings: shortcut, start when you sign in, reduce motion, look for new versions, bridge and files" />
      <h2>Known limits</h2>
      <ul><li>Windows only. Developed and tested on Windows 11; Windows 10 is untested.</li><li>Suggestions match words, not meaning.</li><li>Sessions that were open before the installation connect after a restart.</li><li>Claude decides how to use a loaded skill. “Loaded” means it was read, not that it was followed.</li><li>The installer is not code signed yet.</li></ul>
    </Article>
  );
}
