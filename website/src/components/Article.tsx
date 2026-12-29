/** Shared layout of the reading pages: a dark title band, then text on paper. */
export function Article({ title, lede, children }: { title: string; lede: string; children: React.ReactNode }) {
  return (
    <>
      <div className="relative overflow-clip"><div className="lean inset-y-[-10%] left-[72%] right-[-20%] hidden bg-orange md:block" aria-hidden="true" /><div className="wrap relative pt-36 pb-16"><h1 className="max-w-[14ch] text-[clamp(2.4rem,5.6vw,4.6rem)]!">{title}</h1><p className="lede mt-5 max-w-[46ch] text-soft">{lede}</p></div></div>
      <div className="light"><div className="wrap pt-6 pb-24"><div className="prose">{children}</div></div></div>
    </>
  );
}
