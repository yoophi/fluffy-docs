import { useRef, type KeyboardEvent, type PointerEvent } from "react";
import { fit, narrowest, widest } from "../model/widths";

/**
 * The line between two columns, to drag or to move with the arrow keys. A double click brings the first width back.
 * `reverse` is for a line at the start of the column it changes. `limit` gets the element around the line.
 */
export function WidthHandle({ label, width, reverse, limit, resize, reset }: {
  label: string; width: number; reverse?: boolean; limit?: (around: HTMLElement) => number; resize: (width: number) => void; reset: () => void;
}) {
  const start = useRef<{ x: number; width: number; max?: number } | null>(null);
  const side = reverse ? -1 : 1;

  function onPointerDown(event: PointerEvent<HTMLElement>) {
    if (event.button) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    start.current = { x: event.clientX, width, max: limit?.(event.currentTarget.parentElement!) };
  }

  function onPointerMove(event: PointerEvent) {
    if (start.current) resize(fit(start.current.width + side * (event.clientX - start.current.x), start.current.max));
  }

  function onKeyDown(event: KeyboardEvent<HTMLElement>) {
    const step = event.key === "ArrowRight" ? 10 : event.key === "ArrowLeft" ? -10 : 0;
    if (!step || event.metaKey || event.altKey || event.ctrlKey) return;
    event.preventDefault();
    resize(fit(width + side * step, limit?.(event.currentTarget.parentElement!)));
  }

  // The keyboard stays with the files while the mouse drags the line.
  return <button type="button" role="separator" className="width-handle" aria-orientation="vertical" aria-label={`${label} 너비`} title="드래그해 너비 조정, 더블클릭해 되돌리기"
    aria-valuenow={width} aria-valuemin={narrowest} aria-valuemax={widest} onMouseDown={event => event.preventDefault()} onPointerDown={onPointerDown}
    onPointerMove={onPointerMove} onLostPointerCapture={() => { start.current = null; }} onDoubleClick={reset} onKeyDown={onKeyDown} />;
}
