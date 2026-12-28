import { useEffect, useState } from "react";

/** Widths the user chose: `modified` and `size` in the list, and a number for each level of the columns. */
export type Widths = Record<string, number>;

export const narrowest = 60;
export const widest = 600;
export const fit = (width: number, max = widest) => Math.round(Math.max(narrowest, Math.min(width, max, widest)));

export function storedWidths(text: string | null): Widths {
  try {
    return Object.fromEntries(Object.entries(JSON.parse(text ?? "{}") ?? {}).flatMap(([column, width]) => typeof width === "number" ? [[column, fit(width)]] : []));
  } catch {
    return {};
  }
}

export function useWidths(root: string) {
  const key = `fluffy-docs.widths:${root}`;
  const [widths, setWidths] = useState(() => storedWidths(localStorage.getItem(key)));
  useEffect(() => localStorage.setItem(key, JSON.stringify(widths)), [widths]);
  return { widths, setWidths: (next: Widths) => setWidths(current => ({ ...current, ...next })) };
}
