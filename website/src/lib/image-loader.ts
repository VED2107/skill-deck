/** Every size is made at build time by scripts/build-images.mjs. The import's hash is kept, so a changed picture gets a new address. */
export default function loader({ src, width }: { src: string; width: number }) {
  return src.replace(/^.*\/([^/.]+)\.([^/]+)\.png$/, `/i/$1-${width}.webp?v=$2`);
}
