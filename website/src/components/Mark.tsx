/** The Skill Deck mark: three leaning cards, the chosen one drawn out. Same geometry as the app's icon. */
export function Mark({ className = "" }: { className?: string }) {
  return (
    <svg viewBox="0 0 18.8 14" className={className} aria-hidden="true">
      <path fill="currentColor" d="M6.8 0h10l-2.2 4h-10zM2.2 10h10L10 14H0z" /><path fill="var(--orange)" d="M8.8 5h10l-2.2 4h-10z" />
    </svg>
  );
}
