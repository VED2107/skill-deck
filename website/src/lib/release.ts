import bundled from "@/data/release.json";

export const REPO = "https://github.com/VED2107/skill-deck";
/** GitHub always serves the newest installer here, so the button never goes stale. */
export const DOWNLOAD = `${REPO}/releases/latest/download/SkillDeckSetup.exe`;
export type Release = { version: string; date: string; size: number; sha256: string; notes: string };
type Asset = { name: string; size: number; digest: string | null };
type Answer = { tag_name: string; published_at: string; body: string | null; assets: Asset[] };

/** The newest release, asked from GitHub every ten minutes. If GitHub does not answer, the one known at build time. */
export async function releases(): Promise<Release[]> {
  try {
    const r = await fetch("https://api.github.com/repos/VED2107/skill-deck/releases?per_page=20", { next: { revalidate: 600 }, headers: { Accept: "application/vnd.github+json" }, signal: AbortSignal.timeout(8000) });
    if (!r.ok) return [bundled];
    const list = ((await r.json()) as Answer[]).flatMap((x) => {
      const a = x.assets.find((f) => f.name === "SkillDeckSetup.exe");
      return a ? [{ version: x.tag_name.replace(/^v/, ""), date: x.published_at.slice(0, 10), size: a.size, sha256: (a.digest ?? "").replace("sha256:", ""), notes: x.body ?? "" }] : [];
    });
    return list.length ? list : [bundled];
  } catch { return [bundled]; }
}
export const latest = async () => (await releases())[0];
export const megabytes = (n: number) => `${(n / 1e6).toFixed(1)} MB`;
export const day = (d: string) => new Date(`${d}T00:00:00Z`).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });
