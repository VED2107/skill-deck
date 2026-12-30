import type { Metadata } from "next";
import Image, { type StaticImageData } from "next/image";
import Link from "next/link";
import { Article } from "@/components/Article";
import presets from "@/shots/presets.png";
import effort from "@/shots/effort.png";
import talk from "@/shots/talk.png";
import now from "@/shots/now.png";
import settings from "@/shots/settings.png";

const Shot = ({ src, alt }: { src: StaticImageData; alt: string }) => <Image loading="eager" src={src} alt={alt} sizes="(max-width: 800px) 92vw, 760px" className="shot my-6" />;
export const metadata: Metadata = { title: "Documentation", description: "How to use Skill Deck: search, presets, scopes, sessions, models, effort, the codebase map and every keyboard shortcut.", alternates: { canonical: "/docs" } };
const KEYS = [["Ctrl+Shift+K", "Open the quick deck, from any program"], ["Up, Down, Page Up, Page Down", "Move through the list"], ["Enter", "Select or remove the highlighted skill"], ["Ctrl+Enter", "Apply the selection"], ["Ctrl+Backspace", "Clear the selection"], ["Ctrl+Tab", "Next session"], ["Ctrl+J", "Next scope"], ["Ctrl+D", "Add to favorites"], ["Ctrl+S", "Save the selection as a preset"], ["Ctrl+E", "Quick deck or full deck"], ["Ctrl+1", "Session"], ["Ctrl+G", "Codebase"], ["Ctrl+T", "Terminal"], ["Ctrl+Shift+T", "Next terminal"], ["Ctrl+K, Ctrl+Shift+P", "Every command"], ["Alt+Left, Alt+Right", "Back and forward on the map"], ["Ctrl+M", "Constellation"], ["Ctrl+Comma", "Settings"], ["Tab, Shift+Tab", "Move between controls"], ["Esc", "Clear the search, then close"]];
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
      <p>If Claude is working, it gets the selection after its current step. Otherwise it goes along with your next prompt. Applying never sends or interrupts anything.</p>
      <div className="scroll"><table><thead><tr><th>State</th><th>Meaning</th></tr></thead><tbody><tr><td>Selected</td><td>Chosen here, not applied yet</td></tr><tr><td>Queued</td><td>Waiting for Claude’s next step or your next prompt</td></tr><tr><td>Delivered</td><td>Claude was told to load it</td></tr><tr><td>Loaded</td><td>Claude loaded the skill or read its file</td></tr></tbody></table></div>
      <h2>Presets and favorites</h2>
      <p>Save preset keeps the current combination under a name. Pressing a preset selects its skills; nothing reaches Claude before you press Apply. The heart keeps single skills close.</p>
      <Shot src={presets} alt="The Presets view with three saved combinations" />
      <h2>What Claude sees of your skills</h2>
      <p>Claude Code sends Claude the description of every skill. Under Session, choose <b>Selected first</b> to send full descriptions only for the skills you picked and names for the rest, or <b>Selected only</b> to hide the others from this session. No setting of Claude Code is changed, and rules of an administrator still hold.</p>
      <h2>Session</h2>
      <p>One sentence says what Claude is doing. Below it is the project, with the files Claude used joined in order by an amber line. Drag along the timeline to see the map as it was. On the right: the codebase map switch, what fills Claude’s context, and a note if another session changed the same file.</p>
      <Shot src={now} alt="The Session view: a headline, the map of the project with Claude’s route, a timeline and the context" />
      <h2>Terminal</h2>
      <p>Every open session is a tab. A filled dot runs here, a ring runs in another program, such as the terminal of your editor. Press a ring to read that session as a conversation, write to it or stop it. Sessions that started before you installed 2.0 can be read, and written to after a restart. When Claude asks for permission, answer in the window where the session runs.</p>
      <Shot src={talk} alt="A session from another terminal as a conversation, with a message field" />
      <p>The plus opens the start page: choose project, model, number of sessions and what they start with. They start one after another. Terminals keep running when you close the window and end when you quit Skill Deck. In a terminal, Shift+Enter makes a new line, Ctrl+C copies if text is marked, and Shift with the mouse marks text in programs that use the mouse.</p>
      <p>A recipe keeps the choices of a start. An exported recipe holds no paths, prompts or commands, and an imported one only fills in the form.</p>
      <h2>Codebase</h2>
      <p>Choose under Session how Claude uses the map, for this session, this project or all:</p>
      <ul><li><b>Off</b>: Claude can still ask the map, but is not told to</li><li><b>Map first</b>: each prompt goes along with the few places that fit it, about 150 tokens</li><li><b>Before search</b>: Claude also has to ask the map before it searches by hand. This guides Claude; it is not a security boundary</li></ul>
      <p>The map shows the project Claude is working in. Drag to turn it, scroll to zoom, press a file to see what it defines and who uses it. <b>Impact</b> marks what a change of that file reaches. Mark a file or folder as the focus, or hold Shift and drag around several, and press Apply: Claude is told to start there. <b>Index</b> chooses what is included, from source files only to everything, and leaves folders out.</p>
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
      <ul><li>Windows only. Developed and tested on Windows 11; Windows 10 is untested.</li><li>Suggestions and the codebase map match words, not meaning. Imports are found by reading the text of the code, so ones built at run time are missing.</li><li>A command Claude runs in a shell can still search without the map.</li><li>Sessions that were open before the installation connect after a restart.</li><li>Claude decides how to use a loaded skill. “Loaded” means it was read, not that it was followed.</li><li>The installer is not code signed yet.</li></ul>
    </Article>
  );
}
