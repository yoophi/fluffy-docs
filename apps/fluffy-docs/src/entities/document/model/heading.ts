/** The anchor GitHub gives a heading. */
const slug = (text: string) => text.toLowerCase().replace(/[^\p{L}\p{M}\p{N}\s_-]/gu, "").trim().replace(/\s/g, "-");

/** The heading a link means, by its text or by its GitHub anchor (`text-1` for the second one with the same text). */
export function findHeading(headings: readonly { id: string; text: string }[], wanted: string): string | undefined {
  const text = wanted.normalize("NFC").trim().toLowerCase();
  const seen = new Map<string, number>();
  const anchors = headings.map(heading => {
    const base = slug(heading.text.normalize("NFC"));
    const count = seen.get(base) ?? 0;
    seen.set(base, count + 1);
    return count ? `${base}-${count}` : base;
  });
  return (headings.find(heading => heading.text.normalize("NFC").trim().toLowerCase() === text) ?? headings[anchors.indexOf(text)])?.id;
}
