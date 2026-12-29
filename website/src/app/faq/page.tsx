import type { Metadata } from "next";
import Link from "next/link";
import { Article } from "@/components/Article";
import { REPO } from "@/lib/release";

export const metadata: Metadata = { title: "Questions and answers", description: "Is Skill Deck official? What does it cost? Does it use tokens? Short answers to common questions.", alternates: { canonical: "/faq" } };
const QA: [string, React.ReactNode][] = [
  ["What is a skill?", "A folder with instructions that Claude Code can load for a certain kind of work, such as reviewing code or designing a page. You add skills yourself or get them with plugins."],
  ["Is this made by Anthropic?", "No. Skill Deck is an independent project by Ved Chauhan at Snowbros. Anthropic does not endorse or support it."],
  ["What does it cost?", <>Nothing. It is open source under the MIT licence. <a href={REPO}>The source is on GitHub.</a></>],
  ["Does it come with skills?", "No. It works with the skills you already have. The ones in the demo and the screenshots are made up."],
  ["Does it use my Claude plan?", "The app itself never talks to Claude. The skills you apply are read by Claude in your session, and that costs tokens. The app shows an estimate for each skill before you apply it."],
  ["Does it make Claude faster?", "No. It helps you find and load the right skills. Claude works at its own speed."],
  ["Will it interrupt Claude or send my prompt?", "Never. A selection waits for Claude’s next step or for the next prompt you send yourself."],
  ["Does it run in the desktop app or an editor?", "It connects to interactive Claude Code sessions on the same Windows PC. It is tested in the terminal."],
  ["Mac or Linux?", "Not now. The window code could move, the Windows parts would need replacing. Help is welcome."],
  ["Why does Windows warn me?", <>The installer is not code signed yet. <Link href="/download">See how to check the file.</Link></>],
];
export default function Page() {
  return <Article path="/faq" title="Good questions." lede="The short version of everything else on this site."><div className="faq">{QA.map(([q, a], i) => <details key={q} open={i === 0}><summary><h2>{q}</h2></summary><p>{a}</p></details>)}</div></Article>;
}
