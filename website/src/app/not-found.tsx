import type { Metadata } from "next";
import Link from "next/link";
export const metadata: Metadata = { title: "Page not found" };
export default function NotFound() {
  return <div className="page-top min-h-[92svh]"><div className="wrap relative z-10"><h1 className="page-title">Not in the deck.</h1><p className="lede mt-6 max-w-[40ch] text-soft">There is no page at this address. It may have moved.</p></div><div className="get-stack mt-16"><p><span>404</span></p><Link href="/"><span>Go to the start</span></Link></div></div>;
}
