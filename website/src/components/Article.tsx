import Link from "next/link";

const NEXT: Record<string, [string, string]> = { "/download": ["/install", "Install it"], "/install": ["/docs", "Learn the deck"], "/docs": ["/changelog", "See what changed"], "/changelog": ["/download", "Get the newest"], "/privacy": ["/faq", "More questions"], "/faq": ["/support", "Ask a person"], "/support": ["/case-study", "Read the case study"], "/case-study": ["/", "Meet Skill Deck"] };

/** The other pages: one oversized title with its own picture made of leaning cards, then text on paper, then a card that leads on. */
export function Article({ path, title, lede, art, wide, children }: { path: string; title: string; lede: string; art?: React.ReactNode; wide?: React.ReactNode; children: React.ReactNode }) {
  const [href, label] = NEXT[path];
  return (
    <>
      <div className="page-top"><div className="wrap relative z-10"><h1 className="page-title hero-rise">{title}</h1><p className="lede hero-rise mt-6 max-w-[40ch] text-soft" style={{ "--i": 1 } as React.CSSProperties}>{lede}</p></div>{art && <div className="page-art">{art}</div>}</div>
      {wide}
      <div className="light"><div className="wrap pt-10 pb-28"><div className="prose">{children}</div></div></div>
      <Link href={href} className="onward font-display"><span>{label}</span></Link>
    </>
  );
}

/** What stays and what leaves, drawn as cards: nearly everything stays. */
export function Stays() {
  return (
    <div className="stays">
      <div data-rise><h3>Stays on your PC</h3><p>Finding, searching and ranking skills. The code map. Conversations you read in the app. Favorites, presets and history. No account, no analytics, no crash reports.</p></div>
      <div data-rise style={{ "--i": 1 } as React.CSSProperties}><h3>Goes to Claude</h3><p>The skills you apply, the messages you send, and paths and line numbers from the codebase map. Claude Code sends them as part of your own session.</p></div>
      <div data-rise style={{ "--i": 2 } as React.CSSProperties}><h3>Goes to GitHub</h3><p>Once a day, a request for the newest version number. Settings can turn it off.</p></div>
    </div>
  );
}
