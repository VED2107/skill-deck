import type { MetadataRoute } from "next";
export default function sitemap(): MetadataRoute.Sitemap {
  return ["", "/download", "/docs", "/install", "/changelog", "/privacy", "/faq", "/support", "/case-study"].map((p) => ({ url: `https://skilldeck.snowbros.me${p}` }));
}
