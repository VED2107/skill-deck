import type { Metadata, Viewport } from "next";
import localFont from "next/font/local";
import Link from "next/link";
import { Mark } from "@/components/Mark";
import { DOWNLOAD, REPO } from "@/lib/release";
import "./globals.css";

const archivo = localFont({ src: "./archivo-latin.woff2", variable: "--font-archivo", weight: "100 900", declarations: [{ prop: "font-stretch", value: "62% 125%" }], display: "swap" });
const geist = localFont({ src: "./geist-latin.woff2", variable: "--font-geist", weight: "100 900", display: "swap" });

const description = "A free Windows app that finds every Claude Code skill you have installed, suggests the right ones for the task, and applies them to the session you are working in.";
export const metadata: Metadata = {
  metadataBase: new URL("https://skilldeck.snowbros.me"),
  title: { default: "Skill Deck: every Claude Code skill, one shortcut", template: "%s | Skill Deck" },
  description,
  openGraph: { type: "website", siteName: "Skill Deck", url: "/", title: "Every skill. One shortcut.", description },
  twitter: { card: "summary_large_image", title: "Every skill. One shortcut.", description },
};
export const viewport: Viewport = { themeColor: "#161412", colorScheme: "dark light" };

const PAGES = [["Docs", "/docs"], ["Install", "/install"], ["Changelog", "/changelog"], ["Privacy", "/privacy"], ["FAQ", "/faq"], ["Support", "/support"], ["Case study", "/case-study"]];

// If the image host fails, the picture loads from this domain instead.
const imageFallback = `addEventListener("error",function(e){var i=e.target,h="https://snowbros-img.pages.dev/skilldeck.snowbros.me";if(i.tagName!=="IMG"||(i.currentSrc||i.src).indexOf(h))return;[...((i.closest("picture")||i).children),i].forEach(function(n){["srcset","src"].forEach(function(a){var v=n.getAttribute(a);if(v)n.setAttribute(a,v.replaceAll(h,""))})})},true)`;

export default function Layout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" className={`${archivo.variable} ${geist.variable}`} suppressHydrationWarning>
      <body>
        <script dangerouslySetInnerHTML={{ __html: "document.documentElement.classList.add('js')" }} />
        <script dangerouslySetInnerHTML={{ __html: imageFallback }} />
        <a href="#main" className="sr-only focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-50 focus:bg-ivory focus:px-4 focus:py-2 focus:text-ink">Skip to content</a>
        <header className="absolute inset-x-0 top-0 z-30 text-ivory">
          <div className="wrap flex h-20 items-center justify-between gap-6">
            <Link href="/" className="flex items-center gap-3 font-display text-lg font-bold tracking-tight" style={{ fontStretch: "118%" }}><Mark className="h-5" />Skill Deck</Link>
            <nav aria-label="Main" className="flex items-center gap-1 text-[0.9375rem] sm:gap-3">
              <Link href="/docs" className="hidden min-h-11 items-center px-3 hover:underline sm:flex">Docs</Link>
              <Link href="/changelog" className="hidden min-h-11 items-center px-3 hover:underline md:flex">Changelog</Link>
              <a href={REPO} className="hidden min-h-11 items-center px-3 hover:underline min-[420px]:flex">GitHub</a>
              <Link href="/download" className="flex min-h-11 items-center px-3 font-semibold hover:underline">Download</Link>
            </nav>
          </div>
        </header>
        <main id="main">{children}</main>
        <footer className="overflow-clip bg-base text-soft">
          <div className="wrap grid gap-12 py-16 md:grid-cols-[1.3fr_1fr_1fr]">
            <div><p className="flex items-center gap-3 font-display text-2xl font-bold tracking-tight text-ivory"><Mark className="h-6" />Skill Deck</p><p className="mt-4 max-w-[38ch]">An independent open source project by Snowbros. Not made, endorsed or supported by Anthropic. Claude and Claude Code are trademarks of Anthropic.</p></div>
            <nav aria-label="Pages" className="columns-2 gap-8">{PAGES.map(([t, h]) => <Link key={h} href={h} className="block py-1.5 hover:text-ivory hover:underline">{t}</Link>)}</nav>
            <nav aria-label="Elsewhere">
              {[["Source on GitHub", REPO], ["Snowbros", "https://snowbros.me"], ["Ved Chauhan", "https://ved.snowbros.me"], ["VED2107 on GitHub", "https://github.com/VED2107"], ["Download for Windows", DOWNLOAD]].map(([t, h]) => <a key={h} href={h} className="block py-1.5 hover:text-ivory hover:underline">{t}</a>)}
            </nav>
          </div>
          <p className="sign font-display" aria-hidden="true"><span>Skill Deck</span></p>
        </footer>
      </body>
    </html>
  );
}
