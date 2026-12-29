import type { Metadata } from "next";
import { Article } from "@/components/Article";
import { REPO, day, releases } from "@/lib/release";

export const revalidate = 600;
export const metadata: Metadata = { title: "Changelog", description: "What changed in each version of Skill Deck.", alternates: { canonical: "/changelog" } };
/** Release notes are plain headings and bullets written by the release bot; anything else is shown as text. */
const lines = (t: string) => t.split("\n").map((l) => l.trim()).filter((l) => l && !/^#+ \[?\d/.test(l)).map((l) => ({ head: /^#/.test(l), text: l.replace(/^#+\s*|^[*-]\s*/g, "").replace(/\s*\(\[[0-9a-f]+\]\([^)]*\)\)/g, "").replace(/\*\*|`/g, "").replace(/\[([^\]]+)\]\([^)]+\)/g, "$1") }));
export default async function Page() {
  const all = await releases();
  return (
    <Article path="/changelog" title="What changed." lede="Every version, newest first. This page fills itself from the releases on GitHub." art={<p className="art-version font-display" aria-hidden="true"><span>{all[0].version}</span></p>}>
      {all.map((r) => <section key={r.version}><h2>{r.version}</h2><p>{day(r.date)}</p>{r.notes ? <ul>{lines(r.notes).map((l, i) => l.head ? <li key={i} className="list-none font-semibold">{l.text}</li> : <li key={i}>{l.text}</li>)}</ul> : <p>First public version.</p>}</section>)}
      <p><a href={`${REPO}/releases`}>All releases on GitHub</a></p>
    </Article>
  );
}
