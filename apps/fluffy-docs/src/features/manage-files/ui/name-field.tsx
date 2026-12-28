import { useEffect, useRef } from "react";
import type { Entry } from "../../../entities/folder";

/** Edits a name in place. `done` gets the new name, or null when the edit is cancelled. */
export function NameField({ entry, done }: { entry: Entry; done: (name: string | null) => void }) {
  const input = useRef<HTMLInputElement>(null);
  const finished = useRef(false);

  useEffect(() => {
    const dot = entry.name.lastIndexOf(".");
    input.current?.focus();
    input.current?.setSelectionRange(0, entry.isDir || dot < 1 ? entry.name.length : dot);
  }, []);

  function finish(name: string | null) {
    if (finished.current) return;
    finished.current = true;
    done(name);
  }

  return (
    <input ref={input} className="name-field" aria-label="이름" defaultValue={entry.name} spellCheck={false}
      onClick={event => event.stopPropagation()} onDoubleClick={event => event.stopPropagation()} onContextMenu={event => event.stopPropagation()}
      onBlur={event => finish(event.target.value.trim())}
      onKeyDown={event => {
        event.stopPropagation();
        // Enter also ends a Hangul composition; WebKit reports that one with key code 229.
        if ((event.key !== "Enter" && event.key !== "Escape") || event.nativeEvent.isComposing || event.keyCode === 229) return;
        event.preventDefault();
        finish(event.key === "Enter" ? event.currentTarget.value.trim() : null);
        event.currentTarget.closest<HTMLElement>("[tabindex='0']")?.focus();
      }} />
  );
}
