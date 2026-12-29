import type { Metadata } from "next";
import Link from "next/link";
import { Article } from "@/components/Article";

export const metadata: Metadata = { title: "Install, update and remove", description: "How to install Skill Deck on Windows, keep it up to date, and remove it completely.", alternates: { canonical: "/install" } };
export default function Page() {
  return (
    <Article path="/install" title="Under a minute." lede="How to install, update and remove Skill Deck. No administrator rights at any point." art={<div className="art-steps">{["Run it", "Say OK", "Start Claude Code", "Ctrl Shift K"].map((t) => <p key={t}><span>{t}</span></p>)}</div>}>
      <h2>Install</h2>
      <ol>
        <li>Have Claude Code installed. If it is missing, the setup says so and changes nothing.</li>
        <li><Link href="/download">Download</Link> and run <code>SkillDeckSetup.exe</code>. It lists what it will do and waits for your OK.</li>
        <li>Start a Claude Code session, or restart an open one with <code>claude --resume</code>. Sessions connect when they start.</li>
        <li>Press <b>Ctrl+Shift+K</b>, or type <code>/deck</code> in Claude Code.</li>
      </ol>
      <h3>What it puts on your PC</h3>
      <ul><li>The program and its data, in <code>%LOCALAPPDATA%\SkillDeck</code></li><li>Shortcuts on the desktop and in the Start menu, and an entry in Settings, Apps</li><li>A Claude Code plugin named <code>skill-deck</code>, installed with Claude Code’s own plugin command</li></ul>
      <p>It does not change your permissions, connectors, instructions, other plugins or how long conversations are kept.</p>
      <h2>Update</h2>
      <p>Once a day Skill Deck asks GitHub for the newest version. When there is one, an Update button appears in the title bar. Press it, and Skill Deck downloads the installer, compares its checksum, installs and opens again. Your favorites and presets stay. Nothing installs until you press the button.</p>
      <p>To look right away, or to turn the daily check off, open Settings. Running a newer installer yourself works too.</p>
      <h2>Remove</h2>
      <p>Open Windows Settings, Apps, Installed apps, and remove Skill Deck. That takes away the program, the shortcuts and the plugin. Favorites and presets stay in case you come back. To remove those as well, run this instead:</p>
      <pre><code>{`& "$env:LOCALAPPDATA\\SkillDeck\\skill-deck.exe" --uninstall --everything`}</code></pre>
      <h2>If something goes wrong</h2>
      <h3>“Claude Code was not found”</h3><p>Setup looks on the PATH, in npm’s folder and where Claude Code’s own installer puts it. Check that <code>claude --version</code> works in a new terminal, then run setup again.</p>
      <h3>The session is not connected</h3><p>It was open before Skill Deck was installed. Close it and return to it with <code>claude --resume</code>.</p>
      <h3>The shortcut does nothing</h3><p>Another program may own it. Skill Deck then says so, and you can choose other keys in Settings. The shortcut works while Skill Deck is running; “Start when you sign in” keeps it ready.</p>
      <h3>A skill is missing</h3><p>Skill Deck lists folders that contain a <code>SKILL.md</code>. Skills of a plugin that is turned off are listed but cannot be applied.</p>
      <h3>Still stuck</h3><p>See <Link href="/support">Support</Link>.</p>
    </Article>
  );
}
