import type { NextConfig } from "next";

const config: NextConfig = {
  turbopack: { root: process.cwd() },
  poweredByHeader: false,
  agentRules: false,
  experimental: { agentUpgrade: false },
  images: { formats: ["image/avif", "image/webp"], qualities: [75, 85], minimumCacheTTL: 2678400 },
  // One address that always gives the current installer.
  async redirects() { return [
    // Cloudflare ends HTTPS before the app, so its own header says how the visitor came.
    { source: "/:path*", has: [{ type: "header", key: "cf-visitor", value: '.*"scheme":"http".*' }], destination: "https://skilldeck.snowbros.me/:path*", permanent: true },
    { source: "/download/windows", destination: "https://github.com/VED2107/skill-deck/releases/latest/download/SkillDeckSetup.exe", permanent: false }]; },
  async headers() {
    return [{ source: "/:path*", headers: [
      { key: "X-Content-Type-Options", value: "nosniff" }, { key: "X-Frame-Options", value: "DENY" }, { key: "Referrer-Policy", value: "strict-origin-when-cross-origin" },
      { key: "Permissions-Policy", value: "camera=(), microphone=(), geolocation=()" }, { key: "Strict-Transport-Security", value: "max-age=31536000" },
    ] }, { source: "/data/:path*", headers: [{ key: "Cache-Control", value: "public, max-age=86400" }] }];
  },
};
export default config;
