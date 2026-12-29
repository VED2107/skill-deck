import Image, { type StaticImageData } from "next/image";
import Link from "next/link";
import { Deck, GOAL } from "@/components/Deck";
import { CodeMap, Constellation } from "@/components/Maps";
import { Ranking, Rise, Shortcut } from "@/components/client";
import { Dial } from "@/components/Dial";
import { Scenes } from "@/components/Scenes";
import { Sort } from "@/components/Sort";
import { DOWNLOAD, REPO, day, latest, megabytes } from "@/lib/release";
import recommend from "@/shots/recommend.png";
import quick from "@/shots/quick.png";
import select from "@/shots/select.png";
import applied from "@/shots/applied.png";
import collections from "@/shots/collections.png";
import bar from "@/shots/bar.png";
import sessionA from "@/shots/session-a.png";
import sessionB from "@/shots/session-b.png";

export const revalidate = 600;
export const metadata = { alternates: { canonical: "/" } };

const TONES = ["bg-paper text-ink", "bg-orange text-ink", "bg-stone text-ink", "bg-base text-ivory"];
const MOVES: [string, string, string, StaticImageData, string][] = [
  ["Open.", "Open it over anything", "Ctrl+Shift+K brings up the quick deck from any program, already pointed at the session you used last. You can also type /deck inside Claude Code.", quick, "The quick deck, a small window with a search field and ranked skills"],
  ["Discover.", "Describe the work", "Type a skill's name if you know it. If you do not, write what you are building, and the skills that fit rise to the top with the reason beside them.", recommend, "Skill Deck listing skills for a cinematic portfolio, with labels such as Essential and Recommended"],
  ["Select.", "Tick what you want", "Read what a skill does, where it comes from and how many tokens it costs before you choose it. Keep a good combination as a preset.", select, "One skill selected, with its description, source and token cost on the right"],
  ["Apply.", "Watch it land", "Claude gets your choice at its next step if it is working, or with your next prompt. Each skill then moves from Queued to Delivered to Loaded, so you know it was really read.", applied, "Four applied skills, each marked Queued"],
];
// The panes of the window, cut from one screenshot: title and search, sidebar, list, details, bottom bar.
const PANES = ["inset(0 0 87% 0 round 10px 10px 0 0)", "inset(5.4% 80.4% 14.2% 0)", "inset(12.9% 27% 14.2% 19.6%)", "inset(5.4% 0 14.2% 73%)", "inset(85.8% 0 0 0 round 0 0 10px 10px)"];
const WHERE: [string, string][] = [
  ["Your own skills", "Everything in Claude Code's skills folder."],
  ["Folders inside folders", "Collections you cloned into that folder. Claude Code does not load these by itself; Skill Deck finds each skill in them and tells Claude which file to read."],
  ["Plugins", "The skills of every plugin you installed. If a plugin is turned off, the list says so."],
  ["The project you are in", "Skills kept in a repository appear only while you work there."],
  ["Favorites and presets", "Yours to keep. A preset can be the standing choice for one project, or for all of them."],
];

export default async function Home() {
  const now = await latest();
  const ld = { "@context": "https://schema.org", "@type": "SoftwareApplication", name: "Skill Deck", applicationCategory: "DeveloperApplication", operatingSystem: "Windows 11", softwareVersion: now.version, datePublished: now.date, fileSize: megabytes(now.size), downloadUrl: DOWNLOAD, url: "https://skilldeck.snowbros.me", license: "https://opensource.org/license/mit", offers: { "@type": "Offer", price: "0", priceCurrency: "USD" }, author: { "@type": "Person", name: "Ved Chauhan", url: "https://ved.snowbros.me" }, publisher: { "@type": "Organization", name: "Snowbros", url: "https://snowbros.me" } };
  return (
    <>
      <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: JSON.stringify(ld).replace(/</g, "\\u003c") }} />
      <Rise />
      <Scenes />

      <section className="relative overflow-clip pt-32 md:pt-36">
        <div className="wrap relative z-10 grid items-end gap-x-12 gap-y-8 lg:grid-cols-[1.35fr_1fr]">
          <h1 className="hero-rise">Every skill.<br />One shortcut.</h1>
          <div className="hero-rise pb-2" style={{ "--i": 1 } as React.CSSProperties}>
            <p className="lede max-w-[36ch] text-soft">Skill Deck is a Windows app that finds every Claude Code skill you have, and puts the right ones into the session you are working in.</p>
            <div className="mt-7 flex flex-wrap items-center gap-x-8 gap-y-4"><a href={DOWNLOAD} className="btn ml-2">Download for Windows</a><a href="#how" className="link min-h-11 content-center">See how it works</a></div>
          </div>
        </div>
        <div className="hero-stage relative mt-12 md:mt-16">
          <div className="hero-slab absolute inset-0" aria-hidden="true"><div className="hero-card lean inset-y-[-6%] left-[24%] right-[-60%] bg-orange" /></div>
          <div className="wrap relative"><div className="hero-window mx-auto max-w-[67.5rem]"><Image src={recommend} alt="Skill Deck with the text “Build a cinematic portfolio with advanced interactions” and a ranked list of matching skills" priority sizes="(max-width: 1100px) 94vw, 1180px" className="shot window hero-rise" style={{ "--i": 2 } as React.CSSProperties} /><span className="glint" aria-hidden="true"><i /></span></div></div>
          <div className="hero-sweep" aria-hidden="true"><i /><i /></div>
        </div>
        <div className="wrap flex flex-wrap items-center justify-between gap-6 pt-20 pb-12"><Shortcut /><p className="text-[0.9375rem] text-soft">Version {now.version}, free and open source. Screenshots show a sample library.</p></div>
      </section>

      <Sort />

      <section id="try" className="wrap py-24 md:py-32">
        <div className="grid items-end gap-6 md:grid-cols-[1.2fr_1fr]"><h2 data-rise>Go on, use it.</h2><p data-rise className="lede text-soft" style={{ "--i": 1 } as React.CSSProperties}>A working copy of the interface with 65 made-up skills. Tick a few and press Apply to read exactly what Claude would be told. It runs in this page and touches nothing on your PC.</p></div>
        <div data-rise className="window mt-10 h-[44rem] max-h-[88svh]"><Deck initial={GOAL} /></div>
      </section>

      <section id="how" className="light">
        <h2 data-rise className="wrap max-w-[18ch] pt-24 pb-14 md:pt-32 lg:mx-0">From a thought to a loaded skill</h2>
        <div className="moves"><div className="moves-stage">
          {MOVES.map(([verb, t, d, img, alt], i) => (
            <div key={verb} className={`move ${TONES[i]}`}>
              <div className="move-text"><p className="move-verb font-display">{verb}</p><h3 className="mt-5">{t}</h3><p className="mt-3 max-w-[40ch]">{d}</p></div>
              <Image src={img} alt={alt} sizes="(max-width: 1024px) 92vw, 62vw" className="shot window" />
            </div>
          ))}
        </div></div>
      </section>

      <section className="bg-stone text-ink">
        <div className="wrap grid gap-14 py-24 md:py-32 lg:grid-cols-[1fr_1.15fr] lg:gap-20">
          <div className="lg:sticky lg:top-16 lg:self-start">
            <h2 data-rise>It shows its reasons.</h2>
            <div data-rise className="mt-6 grid max-w-[46ch] gap-4 text-ink-soft" style={{ "--i": 1 } as React.CSSProperties}>
              <p className="lede text-ink">There is no AI behind the suggestions. Skill Deck compares your words with each skill’s name and description, on your PC.</p>
              <p>A word that few skills use counts for more than one they all share. A word in the skill’s name counts two and a half times. What your project is built with, such as React or Postgres, adds a little.</p>
              <p>The limit is honest too: it matches words, not meaning. If a skill is badly described, search for its name.</p>
            </div>
          </div>
          <div className="light-field" data-rise><Ranking /></div>
        </div>
      </section>

      <section className="overflow-clip py-24 md:py-32">
        <h2 data-rise className="wrap">All of it, wherever it lives</h2>
        <div className="wrap mt-16 grid items-center gap-16 lg:mt-24 lg:grid-cols-[1.7fr_1fr] lg:gap-28">
          <div className="apart"><div className="apart-card lean" aria-hidden="true" /><div className="apart-body">
            {PANES.map((clip, i) => <Image key={clip} src={collections} alt={i ? "" : "All skills with the Source filter open, listing personal skills, plugins and collections"} sizes="(max-width: 1024px) 92vw, 55vw" className="shot" style={{ clipPath: clip }} />)}
          </div></div>
          <dl className="grid gap-6">{WHERE.map(([t, d], i) => <div key={t} data-rise style={{ "--i": i } as React.CSSProperties}><dt className="font-display text-xl font-bold tracking-tight">{t}</dt><dd className="mt-1 text-soft">{d}</dd></div>)}</dl>
        </div>
      </section>

      <section className="relative overflow-clip bg-orange text-ink">
        <div className="wrap py-24 md:py-32">
          <div className="grid items-end gap-6 md:grid-cols-[1.2fr_1fr]"><h2 data-rise>Two sessions, two decks</h2><p data-rise className="lede" style={{ "--i": 1 } as React.CSSProperties}>A selection belongs to one session. Give the site its design skills and the API its security review; neither hears about the other.</p></div>
          <div className="split mt-14 grid gap-8 md:grid-cols-2">
            {([[sessionA, "atlas-portfolio", "on Opus at high effort, with four design skills"], [sessionB, "harbor-api", "on Sonnet at medium effort, with three security skills"]] as const).map(([img, n, d], i) => <figure key={n} className={i ? "md:mt-20" : ""}><Image src={img} alt={`Skill Deck pointed at the session ${n}`} sizes="(max-width: 768px) 92vw, 46vw" className="shot" /><figcaption className="mt-4"><b>{n}</b> {d}</figcaption></figure>)}
          </div>
        </div>
      </section>

      <section className="relative overflow-clip pt-24 md:pt-32">
        <div className="wrap grid items-end gap-6 md:grid-cols-[1.2fr_1fr]"><h2 data-rise>Change the mind, mid-thought</h2><p data-rise className="lede text-soft" style={{ "--i": 1 } as React.CSSProperties}>Pick the model and how hard it thinks from the bar under your skills. Claude takes both at its next step. Nothing restarts, and nothing you were typing is lost.</p></div>
        <Dial />
        <div className="wrap grid items-center gap-x-14 gap-y-6 py-14 md:grid-cols-[1.4fr_1fr]">
          <Image data-rise src={bar} alt="The bar in Skill Deck: effort levels from low to max, with the session, model and effort buttons below" sizes="(max-width: 768px) 92vw, 56vw" className="shot" />
          <p data-rise className="text-soft" style={{ "--i": 1 } as React.CSSProperties}>The same controls in the app. Effort counts for one session. A new model also becomes the default for new sessions, as it does in Claude Code. More effort takes longer and uses more of your plan. The list shows the models your own Claude Code offers.</p>
        </div>
      </section>

      <section className="py-24 md:py-32">
        <div className="wrap grid items-end gap-6 md:grid-cols-[1.2fr_1fr]"><h2 data-rise>See what you own</h2><p data-rise className="lede text-soft" style={{ "--i": 1 } as React.CSSProperties}>The constellation shows every skill as a point, grouped by kind. Press one to add it to the session in the middle.</p></div>
        <div className="mt-6"><Constellation /></div>
      </section>

      <section className="bg-panel py-24 md:py-32">
        <div className="wrap grid items-end gap-6 md:grid-cols-[1.2fr_1fr]"><h2 data-rise>Your code, as a place</h2><p data-rise className="lede text-soft" style={{ "--i": 1 } as React.CSSProperties}>Each point is a file, each cluster a folder, each line an import. In the app you mark a file or folder as the focus, and Claude starts there.</p></div>
        <CodeMap />
        <p className="wrap mt-2 max-w-[70ch] text-soft">Claude can ask the same map where something is defined and who imports it. The answer is paths and line numbers, never source text. Shown here: <a className="link" href="https://github.com/mui/base-ui">Base UI</a>, a public repository by MUI.</p>
      </section>

      <section className="light">
        <div className="wrap grid gap-16 py-24 md:py-32 lg:grid-cols-2 lg:gap-24">
          <div>
            <h2 data-rise>Your skills stay on your PC</h2>
            <div data-rise className="mt-8 grid gap-6 text-ink-soft" style={{ "--i": 1 } as React.CSSProperties}>
              <p><b className="text-ink">Stays local.</b> Finding, searching and ranking skills, the code map, favorites, presets and history. No account, no analytics, no crash reports.</p>
              <p><b className="text-ink">Goes to Claude.</b> The names of the skills you apply, or the file path when Claude has to read it, and any files you mark as the focus. Claude Code sends them as part of your own session.</p>
              <p><b className="text-ink">Goes to GitHub.</b> Once a day, a request for the newest version number. It says nothing about you, and Settings can turn it off.</p>
              <p><Link href="/privacy" className="link text-ink">Read the privacy page</Link></p>
            </div>
          </div>
          <div data-rise style={{ "--i": 2 } as React.CSSProperties}>
            <h3>Measured, not promised</h3>
            <table className="mt-5 w-full text-left"><tbody>{(await import("@/data/measured.json")).default.rows.map(([k, v]) => <tr key={k} className="odd:bg-stone"><th scope="row" className="py-3.5 pl-4 pr-4 font-normal text-ink-soft">{k}</th><td className="py-3.5 pr-4 text-right font-display text-xl font-bold tabular-nums">{v}</td></tr>)}</tbody></table>
            <p className="mt-4 text-[0.9375rem] text-ink-soft">One laptop: Core i5-10300H, 16 GB of memory, Windows 11, about 1,000 installed skills. Skill Deck does not make Claude itself faster.</p>
          </div>
        </div>
      </section>

      <section id="download" className="cards-get relative overflow-clip py-24 md:py-32">
        <h2 data-rise className="wrap">Draw yours</h2>
        <div className="get-stack mt-14">
          <p data-card><span>Version {now.version}<br />{day(now.date)}</span></p>
          <a data-card href={DOWNLOAD}><span>Download <small>for Windows, {megabytes(now.size)}</small></span></a>
          <p data-card><span>Your account only<br />No administrator rights</span></p>
        </div>
        <div className="wrap mt-14 flex flex-wrap items-start justify-between gap-x-14 gap-y-4"><p className="max-w-[58ch] text-soft">Needs 64-bit Windows and Claude Code. Tested on Windows 11. This is a beta, and it is not code signed yet, so Windows will say the publisher is unknown.</p><Link href="/download" className="link min-h-11 content-center">Checksum and steps</Link></div>
      </section>

      <section className="light">
        <div className="wrap grid gap-10 py-24 md:py-32 lg:grid-cols-[1fr_1.4fr] lg:gap-20">
          <h2 data-rise>Why I built it</h2>
          <div data-rise className="grid max-w-[60ch] gap-5 text-[1.1875rem]" style={{ "--i": 1 } as React.CSSProperties}>
            <p>I build software with Claude Code, and I collect skills for it: design, motion, databases, security. The folder kept growing until I could no longer remember what was in it, or what anything was called.</p>
            <p>I wanted a window that knows what I have, opens over whatever I am doing, and hands the right few to the session in front of me. So I wrote one in Rust, for my own desk first.</p>
            <p>It is open source now. If it is missing something you need, <a className="link" href={`${REPO}/issues`}>tell me</a> or <a className="link" href={`${REPO}/blob/main/CONTRIBUTING.md`}>send a change</a>.</p>
            <p className="text-ink-soft"><a className="link" href="https://ved.snowbros.me">Ved Chauhan</a>, <a className="link" href="https://snowbros.me">Snowbros</a>. <a className="link" href="https://github.com/VED2107">github.com/VED2107</a></p>
          </div>
        </div>
      </section>
    </>
  );
}
