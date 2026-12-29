import type { Metadata } from "next";
import Link from "next/link";
export const metadata: Metadata = { title: "Page not found" };
export default function NotFound() {
  return <div className="wrap grid min-h-[80svh] content-center pt-20"><h1>Not in the deck.</h1><p className="lede mt-5 max-w-[40ch] text-soft">There is no page at this address. It may have moved.</p><p className="mt-8"><Link href="/" className="btn ml-2">Go to the start</Link></p></div>;
}
