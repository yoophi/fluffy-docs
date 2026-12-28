import type { MarkdownBlock } from "@yoophi/markdown-annotation-core";

type Block = Pick<MarkdownBlock, "id" | "order" | "rawContent" | "startLine">;

/** The selection after a click on `block`: only that block, or with `add` (⌘) the others as well. A second click takes it out. */
export function select<T extends Block>(selected: T[], block: T, add: boolean): T[] {
  const others = selected.filter(item => item.id !== block.id);
  const had = others.length < selected.length;
  if (!add) return had && !others.length ? [] : [block];
  return had ? others : [...others, block].sort((a, b) => a.order - b.order);
}

/** The selection in the changed document. IDs count blocks, so a block is found again by its text, nearest to where it was. */
export function keepSelected<T extends Block>(selected: T[], blocks: T[]): T[] {
  const free = new Set(blocks);
  return selected.flatMap(old => {
    const distance = (block: T) => Math.abs(block.startLine - old.startLine);
    const [found] = [...free].filter(block => block.rawContent === old.rawContent).sort((a, b) => distance(a) - distance(b));
    if (!found) return [];
    free.delete(found);
    return [found];
  });
}
