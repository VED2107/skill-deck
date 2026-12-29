import type { Metadata } from "next";
import Link from "next/link";
import { Article } from "@/components/Article";
import { REPO } from "@/lib/release";

export const metadata: Metadata = { title: "Support", description: "Where to ask, report a problem, or send a change to Skill Deck.", alternates: { canonical: "/support" } };
export default function Page() {
  return (
    <Article title="Support" lede="One person answers, usually within a few days.">
      <h2>Something is broken</h2><p>Look at <Link href="/install">the common problems</Link> first. If yours is not there, <a href={`${REPO}/issues/new/choose`}>open an issue</a> with your Skill Deck version from Settings, and your Windows and Claude Code versions. Issues are public: leave out private skills, prompts and keys.</p>
      <h2>A question or an idea</h2><p><a href={`${REPO}/discussions`}>Ask in Discussions</a>, where the answer helps the next person too.</p>
      <h2>A security problem</h2><p>Please <a href={`${REPO}/security/advisories/new`}>report it privately</a>.</p>
      <h2>You want to help</h2><p>The <a href={`${REPO}/blob/main/CONTRIBUTING.md`}>contributing guide</a> explains the code and how changes get in.</p>
      <h2>Anything else</h2><p><a href="mailto:hello@snowbros.me">hello@snowbros.me</a></p>
    </Article>
  );
}
