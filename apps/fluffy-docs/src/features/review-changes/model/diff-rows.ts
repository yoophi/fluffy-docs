import { diffLines } from "diff";

/** `fold` stands for equal lines that are left out; its text is how many. */
export type DiffRow = { kind: "+" | "-" | " " | "fold"; text: string };

const CONTEXT = 3;

/** The lines to show for a change, or null when the texts are too different to compare in time. */
export function diffRows(before: string, after: string): DiffRow[] | null {
  const parts = diffLines(before, after, { timeout: 2000 });
  if (!parts) return null;
  if (!parts.some(part => part.added || part.removed)) return [];
  return parts.flatMap((part, index) => {
    const lines = part.value.replace(/\r?\n$/, "").split("\n");
    const rows = lines.map((text): DiffRow => ({ kind: part.added ? "+" : part.removed ? "-" : " ", text }));
    if (part.added || part.removed) return rows;
    const head = index === 0 ? 0 : CONTEXT;
    const tail = index === parts.length - 1 ? 0 : CONTEXT;
    const hidden = rows.length - head - tail;
    if (hidden < 2) return rows;
    return [...rows.slice(0, head), { kind: "fold", text: String(hidden) }, ...rows.slice(rows.length - tail)];
  });
}
