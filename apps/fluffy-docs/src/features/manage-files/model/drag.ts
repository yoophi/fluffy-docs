import type { DragEvent, HTMLAttributes } from "react";

const entry = "application/x-fluffy-docs-path";

/** `type` keeps things apart that are dragged for another reason than moving a file. */
export const dragSource = (path: string, type = entry): HTMLAttributes<HTMLElement> => ({
  draggable: true,
  onDragStart(event) {
    event.dataTransfer.setData(type, path);
    event.dataTransfer.effectAllowed = "move";
  },
});

/** An element entries can be dropped on. `data-drop` marks it while one is above it. */
export function dropTarget(onDrop: (from: string) => void, type = entry): HTMLAttributes<HTMLElement> {
  const leave = (event: DragEvent<HTMLElement>) => { delete event.currentTarget.dataset.drop; };
  return {
    onDragOver(event) {
      if (!event.dataTransfer.types.includes(type)) return;
      event.preventDefault();
      event.stopPropagation();
      event.currentTarget.dataset.drop = "";
    },
    onDragLeave: leave,
    onDrop(event) {
      leave(event);
      const from = event.dataTransfer.getData(type);
      if (!from) return;
      event.preventDefault();
      event.stopPropagation();
      onDrop(from);
    },
  };
}
