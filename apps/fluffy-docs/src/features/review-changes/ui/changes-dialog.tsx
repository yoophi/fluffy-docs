import { listen } from "@tauri-apps/api/event";
import { Button } from "@yoophi/app-kit-react";
import { Check, Undo2, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { diffRows } from "../model/diff-rows";
import { changeSides, type Change, type ChangesModel, type Sides } from "../model/use-changes";
import "./changes-dialog.css";

const kinds: Record<Change["kind"], string> = { created: "새 문서", modified: "수정", moved: "이동", trashed: "휴지통" };

function Difference({ sides }: { sides: Sides }) {
  const rows = useMemo(() => diffRows(sides.before ?? "", sides.after ?? ""), [sides]);
  if (!rows) return <p className="changes-note">차이가 너무 커서 표시하지 못했습니다.</p>;
  if (!rows.length) return <p className="changes-note">내용은 그대로입니다.</p>;
  return (
    <div className="changes-diff" role="region" aria-label="차이" tabIndex={0}>
      {rows.map((row, index) => row.kind === "fold"
        ? <div key={index} data-kind="fold">같은 줄 {row.text}개</div>
        : <div key={index} data-kind={row.kind}><span>{row.kind}</span><code>{row.text}</code></div>)}
    </div>
  );
}

/** Compares each document an agent changed with its text from before. */
export function ChangesDialog({ open, close, root, model }: { open: boolean; close: () => void; root: string; model: ChangesModel }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [chosen, setChosen] = useState<string | null>(null);
  const [sides, setSides] = useState<Sides | null>(null);
  const { changes } = model;
  const change = changes.find(item => item.id === chosen) ?? changes[0];
  const short = (path: string) => path.slice(root.length + 1);

  useEffect(() => {
    if (!open) return dialog.current?.close();
    dialog.current?.showModal();
    // Otherwise the first button has the focus, and Enter would accept every change.
    dialog.current?.querySelector<HTMLElement>("[aria-current]")?.focus();
  }, [open]);
  useEffect(() => { if (open && !changes.length) close(); }, [open, changes.length]);

  useEffect(() => {
    if (!open || !change) return;
    let current = true;
    const show = (next: Sides | null) => { if (current) setSides(next); };
    const load = () => changeSides(change.id).then(show, () => show(null));
    void load();
    const stop = listen<{ paths: string[] }>("files-changed", ({ payload }) => { if (payload.paths.includes(change.path)) void load(); });
    return () => { current = false; void stop.then(off => off()); };
  }, [open, change]);

  return (
    <dialog ref={dialog} className="changes-dialog" aria-labelledby="changes-title" onClose={close}
      onClick={event => { if (event.target === event.currentTarget) close(); }}>
      <header>
        <h2 id="changes-title">agent가 바꾼 문서</h2>
        <Button type="button" size="sm" variant="outline" onClick={async () => { for (const item of changes) await model.accept(item.id); }}>모두 확인</Button>
        <button type="button" aria-label="닫기" onClick={close}><X size={17} /></button>
      </header>
      {change && (
        <div className="changes-body">
          <ul aria-label="바뀐 문서">
            {changes.map(item => (
              <li key={item.id}>
                <button type="button" aria-current={item === change || undefined} title={item.path} onClick={() => setChosen(item.id)}>
                  <span>{short(item.path)}</span><small>{kinds[item.kind]}</small>
                </button>
              </li>
            ))}
          </ul>
          <section aria-label={short(change.path)}>
            {change.movedFrom && <p className="changes-note">이전 위치: {short(change.movedFrom)}</p>}
            {sides && <Difference sides={sides} />}
            <footer>
              <Button type="button" variant="outline" onClick={() => void model.revert(change.id)}><Undo2 size={15} /> 되돌리기</Button>
              <Button type="button" onClick={() => void model.accept(change.id)}><Check size={15} /> 확인</Button>
            </footer>
          </section>
        </div>
      )}
    </dialog>
  );
}
