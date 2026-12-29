"use client";
export default function Failed({ reset }: { reset: () => void }) {
  return <div className="wrap grid min-h-[80svh] content-center pt-20"><h1>That did not load.</h1><p className="lede mt-5 max-w-[40ch] text-soft">Something failed on our side. Trying again usually works.</p><p className="mt-8"><button type="button" onClick={reset} className="btn ml-2">Try again</button></p></div>;
}
