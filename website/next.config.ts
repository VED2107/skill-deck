import type { NextConfig } from "next";
import widths from "./src/lib/image-widths.json";

const config: NextConfig = {
  turbopack: { root: process.cwd() },
  poweredByHeader: false,
  agentRules: false,
  experimental: { agentUpgrade: false },
  images: { loader: "custom", loaderFile: "./src/lib/image-loader.ts", deviceSizes: widths.device, imageSizes: widths.image, qualities: [75, 85] },
  // One address that always gives the current installer.
  async redirects() { return [
    // Cloudflare ends HTTPS before the app, so its own header says how the visitor came.
    { source: "/:path*", has: [{ type: "header", key: "cf-visitor", value: '.*"scheme":"http".*' }], destination: "https://skilldeck.snowbros.me/:path*", permanent: true },
    { source: "/download/windows", destination: "https://github.com/VED2107/skill-deck/releases/latest/download/SkillDeckSetup.exe", permanent: false }]; },
  async headers() {
    return [{ source: "/:path*", headers: [
      { key: "X-Content-Type-Options", value: "nosniff" }, { key: "X-Frame-Options", value: "DENY" }, { key: "Referrer-Policy", value: "strict-origin-when-cross-origin" },
      { key: "Permissions-Policy", value: "camera=(), microphone=(), geolocation=()" }, { key: "Strict-Transport-Security", value: "max-age=31536000" },
    ] }, { source: "/i/:path*", headers: [{ key: "Cache-Control", value: "public, max-age=31536000, immutable" }] }, { source: "/data/:path*", headers: [{ key: "Cache-Control", value: "public, max-age=86400" }] }];
  },
};
export default config;
