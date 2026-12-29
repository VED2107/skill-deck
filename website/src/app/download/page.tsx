import type { Metadata } from "next";
import Link from "next/link";
import { Article } from "@/components/Article";
import { DOWNLOAD, REPO, day, latest, megabytes } from "@/lib/release";

export const revalidate = 600;
export const metadata: Metadata = { title: "Download for Windows", description: "Download the newest Skill Deck installer for Windows, with its size, date, checksum and system requirements.", alternates: { canonical: "/download" } };
export default async function Page() {
  const r = await latest();
  return (
    <Article path="/download" title="Take it with you." lede={`Version ${r.version}, beta. Free and open source.`} wide={<div className="get-stack pb-24"><p><span>Version {r.version}<br />{day(r.date)}</span></p><a href={DOWNLOAD}><span>Download <small>for Windows, {megabytes(r.size)}</small></span></a><p><span>Your account only<br />No administrator rights</span></p></div>}>
      <div className="scroll"><table><tbody>
        {[["Version", r.version], ["Released", day(r.date)], ["File", `SkillDeckSetup.exe, ${megabytes(r.size)}`], ["Works with", "64-bit Windows and Claude Code"], ["Tested on", "Windows 11"], ["Also needed", "Nothing. No WebView, no Visual C++ package, no Node.js or Rust"], ["Rights", "Your account only, no administrator"]].map(([k, v]) => <tr key={k}><th scope="row">{k}</th><td>{v}</td></tr>)}
      </tbody></table></div>
      <h2>Check the file</h2>
      <p>The SHA-256 checksum of this version is:</p>
      <pre><code>{r.sha256}</code></pre>
      <p>In PowerShell, in the folder of the download:</p>
      <pre><code>Get-FileHash SkillDeckSetup.exe</code></pre>
      <p>Each installer is built in public by GitHub from the source code. With the GitHub command line you can confirm that:</p>
      <pre><code>gh attestation verify SkillDeckSetup.exe --repo VED2107/skill-deck</code></pre>
      <h2>“Unknown publisher”</h2>
      <p>Skill Deck has no code signing certificate yet, so Windows SmartScreen may say it does not recognize the program. Compare the checksum first. Then you can choose More info and Run anyway, or wait for a signed version. Never turn off Windows protection to install it.</p>
      <h2>Next</h2>
      <ul><li><Link href="/install">Install, update or remove it</Link></li><li><Link href="/changelog">What changed</Link></li><li><a href={`${REPO}/releases`}>All versions on GitHub</a></li><li><a href={`${REPO}/releases/latest/download/THIRD-PARTY-NOTICES.txt`}>Third-party licences</a></li></ul>
      <p>There is no portable version. Skill Deck reaches your sessions through a small Claude Code plugin, which has to be installed.</p>
    </Article>
  );
}
