// Writes every size next/image can ask for into public/i, before `next build` and `next dev`.
// Next's own optimizer is not used: resizing on the server ran the app out of memory and took the site down.
import { mkdir, readFile, readdir } from "node:fs/promises";
import path from "node:path";
import sharp from "sharp";

const { device, image } = JSON.parse(await readFile("src/lib/image-widths.json", "utf8"));
const shots = await readdir("src/shots");
await mkdir("public/i", { recursive: true });
for (const file of shots) {
  await Promise.all([...image, ...device].map((width) => sharp(path.join("src/shots", file))
    .resize({ width, withoutEnlargement: true }).webp({ quality: 85 }).toFile(`public/i/${path.parse(file).name}-${width}.webp`)));
}
console.log(`images: ${shots.length} pictures`);
