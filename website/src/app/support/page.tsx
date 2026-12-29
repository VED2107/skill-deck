import type { Metadata } from "next";
import Link from "next/link";
import { Article } from "@/components/Article";
import { REPO } from "@/lib/release";

export const metadata: Metadata = { title: "Support", description: "Where to ask, report a problem, or send a change to Skill Deck.", alternates: { canonical: "/support" } };
export default function Page() {
  return (
    <Article path="/support" title="Ask a person." lede="One person answers, usually within a few days." wide={<nav aria-label="Ways to get help" className="asks font-display">
      <a href={`${REPO}/issues/new/choose`}><span>Something broke<small>Open an issue</small></span></a><a href={`${REPO}/discussions`}><span>I wonder how<small>Ask in Discussions</small></span></a><a href={`${REPO}/security/advisories/new`}><span>It is not safe<small>Report it privately</small></span></a><a href={`${REPO}/blob/main/CONTRIBUTING.md`}><span>I can help<small>Read the contributing guide</small></span></a>
    </nav>}>
      <h2>Before you open an issue</h2><p>Look at <Link href="/install">the common problems</Link> first. If yours is not there, add your Skill Deck version from Settings, and your Windows and Claude Code versions. Issues are public: leave out private skills, prompts and keys.</p>
      <h2>Anything else</h2><p>Write to <a href="mailto:hello@snowbros.me">hello@snowbros.me</a>.</p>
    </Article>
  );
}
