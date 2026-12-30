import type { Metadata } from "next";
import { Rise } from "@/components/client";
import { Article, Stays } from "@/components/Article";

export const metadata: Metadata = { title: "Privacy", description: "What Skill Deck reads, what it keeps on your PC, and the two things that leave it.", alternates: { canonical: "/privacy" } };
export default function Page() {
  return (
    <Article path="/privacy" title="Nothing to hide." lede="No account, no analytics, no crash reports. Here is everything the app reads, keeps and sends." wide={<div className="light overflow-clip pb-6"><Rise /><Stays /></div>}>
      <h2>What the app reads</h2>
      <ul><li>The start of each skill file, for its name and description</li><li>Claude Code’s settings and plugin list, to know what is installed and turned on</li><li>Claude Code’s list of open sessions: name, folder and whether it is busy</li><li>The code of the projects Claude works in, to find definitions and imports. Files that hold secrets, such as <code>.env</code> and keys, are listed by name and never opened</li><li>The conversation of a session, when you open it under Terminal. Claude Code keeps that file; Skill Deck shows its last part and copies nothing</li></ul>
      <p>With the codebase map on, the words of your prompt are compared with the index on your PC to find fitting files. Prompts and conversations are not stored by Skill Deck. Skill files are treated as text from a stranger: they are read, never run.</p>
      <h2>What it keeps</h2>
      <p>Everything is in <code>%LOCALAPPDATA%\SkillDeck</code>: favorites, presets, the current selections, a list of skills, code maps (names, line numbers and imports, no source text) and for each session the paths of files Claude used, when, and how full its context was. “Forget this session” in the command list (Ctrl+K) removes that. Removing the app removes it; favorites and presets stay unless you ask for those to go too.</p>
      <h2>What leaves your PC</h2>
      <h3>To Claude, through Claude Code</h3>
      <p>When you press Apply, a short text is added to your session. It names the skills, gives the path of a skill file when Claude has to read it, and lists the files you marked as the focus. Messages you write in the app go to the session you chose. With the codebase map on, a few paths, names and line numbers go along with each prompt, and answers to Claude’s own questions go the same way. Claude Code sends these to Anthropic like the rest of your session, under your agreement with Anthropic.</p>
      <h3>To GitHub</h3>
      <p>Once a day the app asks GitHub which version is newest. Like any web request, it shows GitHub your internet address. It contains nothing else about you. Turn it off in Settings, “Look for new versions”. A new version is downloaded only when you press Update.</p>
      <h2>This website</h2>
      <p>No cookies, no analytics and no outside scripts. The demo runs in your browser and sends nothing. Cloudflare delivers the site and, as any host does, handles your internet address to do so. The download comes from GitHub.</p>
      <p>Questions: <a href="mailto:hello@snowbros.me">hello@snowbros.me</a>. Last changed on 30 December 2026.</p>
    </Article>
  );
}
