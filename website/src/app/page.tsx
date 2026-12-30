import Image, { type StaticImageData } from "next/image";
import Link from "next/link";
import { Deck, GOAL } from "@/components/Deck";
import { CodeMap, Constellation } from "@/components/Maps";
import { Stays } from "@/components/Article";
import { Light } from "@/components/Light";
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
import now from "@/shots/now.png";
import talk from "@/shots/talk.png";
import start from "@/shots/start.png";
import measured from "@/data/measured.json";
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
// The cards behind the window, from the farthest to the nearest.
const CARDS = ["release-notes", "auth-review", "api-errors", "write-first-test", "review-the-diff", "postgres-basics", "motion-tokens", "cinematic-hero", "type-director"];
// The panes of the window, cut from one screenshot: title and search, sidebar, list, details, bottom bar.
const PANES = ["inset(0 0 94.6% 0 round 10px 10px 0 0)", "inset(5.4% 83.5% 11.9% 0)", "inset(5.4% 26% 11.9% 16.5%)", "inset(5.4% 0 11.9% 74%)", "inset(88.1% 0 0 0 round 0 0 10px 10px)"];
const WHERE: [string, string][] = [
  ["Your own skills", "Everything in Claude Code's skills folder."],
  ["Folders inside folders", "Collections you cloned into that folder. Claude Code does not load these by itself; Skill Deck finds each skill in them and tells Claude which file to read."],
  ["Plugins", "The skills of every plugin you installed. If a plugin is turned off, the list says so."],
  ["The project you are in", "Skills kept in a repository appear only while you work there."],
  ["Favorites and presets", "Yours to keep. A preset can be the standing choice for one project, or for all of them."],
];

export default async function Home() {
  const newest = await latest();
  const ld = { "@context": "https://schema.org", "@type": "SoftwareApplication", name: "Skill Deck", applicationCategory: "DeveloperApplication", operatingSystem: "Windows 11", softwareVersion: newest.version, datePublished: newest.date, fileSize: megabytes(newest.size), downloadUrl: DOWNLOAD, url: "https://skilldeck.snowbros.me", license: "https://opensource.org/license/mit", offers: { "@type": "Offer", price: "0", priceCurrency: "USD" }, author: { "@type": "Person", name: "Ved Chauhan", url: "https://ved.snowbros.me" }, publisher: { "@type": "Organization", name: "Snowbros", url: "https://snowbros.me" } };
  return (
    <>
      <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: JSON.stringify(ld).replace(/</g, "\\u003c") }} />
      <Rise />
      <Scenes />

      <section className="hero">
        <div className="hero-pin">
          <h1 className="hero-title"><span>See what</span><span>Claude sees.</span></h1>
          <div className="hero-copy">
            <p className="lede max-w-[34ch] text-soft">Skill Deck is a Windows app for Claude Code. It hands Claude the right skills and the right files, and shows you every session as it works.</p>
            <div className="mt-7 flex flex-wrap items-center gap-x-8 gap-y-4"><a href={DOWNLOAD} className="btn ml-2">Download for Windows</a><a href="#how" className="link min-h-11 content-center">See how it works</a></div>
            <div className="mt-9"><Shortcut /></div>
          </div>
          <div className="lean hero-back" aria-hidden="true" />
          <div className="pile"><div className="pile-x"><div className="pile-y">
            {CARDS.map((n, i) => <i key={n} aria-hidden="true" className="font-display" style={{ "--n": CARDS.length - i } as React.CSSProperties}><span>/{n}</span></i>)}
            <Image src={now} alt="Skill Deck following a session: the headline Changing DialogPopup.tsx above a map of the project, with the files Claude used joined by an amber line" priority sizes="(max-width: 767px) 94vw, 1180px" className="shot" />
          </div></div></div>
          <Light />
        </div>
      </section>
      <p className="wrap pt-8 pb-14 text-[0.9375rem] text-soft">Version {newest.version}, free and open source. Screenshots show a sample library.</p>

      <Sort />

      <section id="try" className="overflow-clip py-24 md:py-36"><div className="wrap">
        <div className="grid items-end gap-6 md:grid-cols-[1.5fr_1fr]"><h2 data-rise className="giant">Go on,<br />use it.</h2><p data-rise className="lede text-soft" style={{ "--i": 1 } as React.CSSProperties}>A working copy of the interface with 65 made-up skills. Tick a few and press Apply to read exactly what Claude would be told. It runs in this page and touches nothing on your PC.</p></div>
        <div className="relative mt-14"><div className="lean try-card" aria-hidden="true" /><div className="window relative h-[44rem] max-h-[88svh]"><Deck initial={GOAL} /></div></div>
      </div></section>

      <section id="how" className="light">
        <h2 data-rise className="wrap max-w-[18ch] pt-24 pb-14 md:pt-32 lg:mx-0">From a thought to a loaded skill</h2>
        <div className="moves"><div className="moves-stage">
          {MOVES.map(([verb, t, d, img, alt], i) => (
            <div key={verb} className={`move ${TONES[i]}`}>
              <div className="move-text"><p className="move-verb font-display">{verb}</p><h3 className="mt-5">{t}</h3><p className="mt-3 max-w-[40ch]">{d}</p></div>
              <Image loading="eager" fetchPriority="low" src={img} alt={alt} sizes="(max-width: 1024px) 92vw, 62vw" className="shot window" />
            </div>
          ))}
        </div></div>
      </section>

      <section className="overflow-clip bg-stone py-24 text-ink md:py-36">
        <div className="wrap grid items-end gap-6 md:grid-cols-[1.5fr_1fr]"><h2 data-rise className="giant">It shows<br />its reasons.</h2><p data-rise className="lede text-ink-soft" style={{ "--i": 1 } as React.CSSProperties}>No AI behind the suggestions. Skill Deck compares your words with each skill’s name and description, on your PC. Change the sentence and watch.</p></div>
        <Ranking />
        <div className="wrap mt-14 grid gap-x-14 gap-y-4 text-ink-soft md:grid-cols-3"><p><b className="text-ink">Rare words weigh more.</b> A word that few skills use says more than one they all share.</p><p><b className="text-ink">Names weigh most.</b> A word in the skill’s name counts two and a half times. What your project is built with adds a little.</p><p><b className="text-ink">The limit is honest.</b> It matches words, not meaning. If a skill is badly described, search for its name.</p></div>
      </section>

      <section className="overflow-clip py-24 md:py-32">
        <h2 data-rise className="wrap">All of it, wherever it lives</h2>
        <div className="wrap mt-16 grid items-center gap-16 lg:mt-24 lg:grid-cols-[1.7fr_1fr] lg:gap-28">
          <div className="apart"><div className="apart-card lean" aria-hidden="true" /><div className="apart-body">
            {PANES.map((clip, i) => <Image loading="eager" fetchPriority="low" key={clip} src={collections} alt={i ? "" : "All skills with the Source filter open, listing personal skills, plugins and collections"} sizes="(max-width: 1024px) 92vw, 55vw" className="shot" style={{ clipPath: clip }} />)}
          </div></div>
          <dl className="grid gap-6">{WHERE.map(([t, d], i) => <div key={t} data-rise style={{ "--i": i } as React.CSSProperties}><dt className="font-display text-xl font-bold tracking-tight">{t}</dt><dd className="mt-1 text-soft">{d}</dd></div>)}</dl>
        </div>
      </section>

      <section className="relative overflow-clip bg-orange text-ink">
        <div className="wrap py-24 md:py-32">
          <div className="grid items-end gap-6 md:grid-cols-[1.2fr_1fr]"><h2 data-rise>Two sessions, two decks</h2><p data-rise className="lede" style={{ "--i": 1 } as React.CSSProperties}>A selection belongs to one session. Give the site its design skills and the API its security review; neither hears about the other.</p></div>
          <div className="split mt-14 grid gap-8 md:grid-cols-2">
            {([[sessionA, "atlas-portfolio", "on Opus at high effort, with four design skills"], [sessionB, "harbor-api", "on Sonnet at medium effort, with three security skills"]] as const).map(([img, n, d], i) => <figure key={n} className={i ? "md:mt-20" : ""}><Image loading="eager" fetchPriority="low" src={img} alt={`Skill Deck pointed at the session ${n}`} sizes="(max-width: 768px) 92vw, 46vw" className="shot" /><figcaption className="mt-4"><b>{n}</b> {d}</figcaption></figure>)}
          </div>
        </div>
      </section>

      <section className="relative overflow-clip pt-24 md:pt-32">
        <div className="wrap grid items-end gap-6 md:grid-cols-[1.5fr_1fr]"><h2 data-rise className="giant">Any window.<br />One desk.</h2><p data-rise className="lede text-soft" style={{ "--i": 1 } as React.CSSProperties}>A session in your editor, in another terminal or started here: each is a tab you can read as a conversation. Write to it, stop it, change its model. Claude Code itself passes your words on; nothing is typed into another program.</p></div>
        <div className="wrap mt-14"><Image loading="eager" fetchPriority="low" data-rise src={talk} alt="A session from another terminal shown as a conversation, with a message field, a stop button and the live map beside it" sizes="(max-width: 1280px) 92vw, 1180px" className="shot" /></div>
        <div className="wrap grid items-center gap-x-14 gap-y-6 py-14 md:grid-cols-[1fr_1.4fr] md:py-24">
          <div data-rise><h3>Start six, calmly</h3><p className="mt-4 max-w-[44ch] text-soft">Real terminals, inside the app. Choose project, model, skills and map once, and start up to six sessions. Each begins when the one before it is ready, in its own Git worktree if you like. Save the set-up as a recipe and share it: a recipe holds no paths, prompts or commands.</p></div>
          <Image loading="eager" fetchPriority="low" data-rise src={start} alt="The start page: project, model, number of sessions, files, codebase map and a start button" sizes="(max-width: 768px) 92vw, 56vw" className="shot" />
        </div>
      </section>

      <section className="relative overflow-clip pt-24 md:pt-32">
        <div className="wrap grid items-end gap-6 md:grid-cols-[1.2fr_1fr]"><h2 data-rise>Change the mind, mid-thought</h2><p data-rise className="lede text-soft" style={{ "--i": 1 } as React.CSSProperties}>Pick the model and how hard it thinks from the bar under your skills. Claude takes both at its next step. Nothing restarts, and nothing you were typing is lost.</p></div>
        <Dial />
        <div className="wrap grid items-center gap-x-14 gap-y-6 py-14 md:grid-cols-[1.4fr_1fr]">
          <Image loading="eager" fetchPriority="low" data-rise src={bar} alt="The bar in Skill Deck: effort levels from low to max, with the session, model and effort buttons below" sizes="(max-width: 768px) 92vw, 56vw" className="shot" />
          <p data-rise className="text-soft" style={{ "--i": 1 } as React.CSSProperties}>The same controls in the app. Effort counts for one session. A new model also becomes the default for new sessions, as it does in Claude Code. More effort takes longer and uses more of your plan. The list shows the models your own Claude Code offers.</p>
        </div>
      </section>

      <section className="relative pt-24 pb-24 md:pt-32 md:pb-32">
        <div className="wrap pointer-events-none relative z-10 grid items-start gap-6 md:grid-cols-[1.5fr_1fr]"><h2 data-rise className="giant">See what<br />you own.</h2><p data-rise className="lede text-soft" style={{ "--i": 1 } as React.CSSProperties}>The constellation shows every skill as a point, grouped by kind. Press one to add it to the session in the middle.</p></div>
        <div className="mt-6 lg:-mt-36"><Constellation /></div>
      </section>

      <section className="relative overflow-clip bg-panel pt-24 pb-24 md:pt-32 md:pb-32">
        <div className="wrap pointer-events-none relative z-10 grid items-start gap-6 md:grid-cols-[1.5fr_1fr]"><h2 data-rise className="giant">Your code,<br />as a place.</h2><p data-rise className="lede text-soft" style={{ "--i": 1 } as React.CSSProperties}>Each point is a file, each cluster a folder, each line an import. Turn the map on once, and every prompt goes to Claude with the few places that fit it.</p></div>
        <div className="lg:-mt-28"><CodeMap /></div>
        <p className="wrap mt-2 max-w-[70ch] text-soft">The search runs on your PC, in a few milliseconds, without a model. Claude gets paths and line numbers, reads the right file first, and can ask who uses it or what a change would touch. In six questions about one project, Claude needed 26 steps without the map and 17 with it, and gave the same right answers. A small test, not a promise. Shown here: <a className="link" href="https://github.com/mui/base-ui">Base UI</a>, a public repository by MUI.</p>
      </section>

      <section className="light overflow-clip py-24 md:py-36">
        <div className="wrap grid items-end gap-6 md:grid-cols-[1.5fr_1fr]"><h2 data-rise className="giant">Your skills stay home.</h2><p data-rise className="lede text-ink-soft" style={{ "--i": 1 } as React.CSSProperties}>Two things leave your PC, and both are small. <Link href="/privacy" className="link text-ink">The privacy page has every detail.</Link></p></div>
        <Stays />
        <h3 className="wrap pt-24 md:pt-32">Measured, not promised</h3>
        <dl className="numbers">{measured.rows.map(([k, v], i) => <div key={k} data-rise style={{ "--i": i } as React.CSSProperties}><dt>{k}</dt><dd>{v}</dd></div>)}</dl>
        <p className="wrap max-w-[64rem]! ml-0! mt-8 text-[0.9375rem] text-ink-soft">One laptop: Core i5-10300H, 16 GB of memory, Windows 11, about 1,000 installed skills. Skill Deck does not make Claude itself faster.</p>
      </section>

      <section id="download" className="cards-get relative overflow-clip py-24 md:py-32">
        <h2 data-rise className="wrap">Draw yours</h2>
        <div className="get-stack mt-14">
          <p data-card><span>Version {newest.version}<br />{day(newest.date)}</span></p>
          <a data-card href={DOWNLOAD}><span>Download <small>for Windows, {megabytes(newest.size)}</small></span></a>
          <p data-card><span>Your account only<br />No administrator rights</span></p>
        </div>
        <div className="wrap mt-14 flex flex-wrap items-start justify-between gap-x-14 gap-y-4"><p className="max-w-[58ch] text-soft">Needs 64-bit Windows and Claude Code. Tested on Windows 11. The installer is not code signed yet, so Windows will say the publisher is unknown.</p><Link href="/download" className="link min-h-11 content-center">Checksum and steps</Link></div>
      </section>

      <section className="light">
        <div className="wrap py-24 md:py-40">
          <p data-rise className="story font-display">I collect skills for Claude Code. The folder kept growing until I could no longer remember what was in it.</p>
          <div className="mt-14 grid gap-8 md:grid-cols-[1fr_1.4fr] md:gap-20">
            <p data-rise className="self-end font-semibold"><a className="link" href="https://ved.snowbros.me">Ved Chauhan</a><br /><a className="link" href="https://snowbros.me">Snowbros</a><br /><a className="link" href="https://github.com/VED2107">github.com/VED2107</a></p>
            <div data-rise className="grid max-w-[58ch] gap-5 text-[1.1875rem]" style={{ "--i": 1 } as React.CSSProperties}>
              <p>I wanted a window that knows what I have, opens over whatever I am doing, and hands the right few to the session in front of me. So I wrote one in Rust, for my own desk first.</p>
              <p>It is open source now. If it is missing something you need, <a className="link" href={`${REPO}/issues`}>tell me</a> or <a className="link" href={`${REPO}/blob/main/CONTRIBUTING.md`}>send a change</a>.</p>
            </div>
          </div>
        </div>
      </section>
    </>
  );
}
