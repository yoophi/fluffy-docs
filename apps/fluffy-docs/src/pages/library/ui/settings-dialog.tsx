import { Button } from "@yoophi/app-kit-react";
import { FolderPlus, X } from "lucide-react";
import { useEffect, useRef } from "react";
import type { RootsModel } from "../model";

/** A native modal dialog: Esc closes it and focus stays inside. */
export function SettingsDialog({ open, close, model, setModels }: { open: boolean; close: () => void; model: RootsModel; setModels: (slot: HTMLElement | null) => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (open) dialog.current?.showModal();
    else dialog.current?.close();
  }, [open]);
  return (
    <dialog ref={dialog} className="settings-dialog" aria-labelledby="settings-title" onClose={close}
      onClick={event => { if (event.target === event.currentTarget) close(); }}>
      <header><h2 id="settings-title">설정</h2><button type="button" aria-label="닫기" onClick={close}><X size={17} /></button></header>
      <section aria-labelledby="settings-roots">
        <h3 id="settings-roots">디렉터리</h3>
        <p>여기에 등록한 디렉터리만 앱과 agent가 읽고 고칩니다. 빼도 파일은 그대로 남습니다.</p>
        <ul className="settings-roots">
          {model.roots?.map(root => (
            <li key={root.path}>
              <div><strong>{root.name}</strong><span title={root.path}>{root.path}</span></div>
              {!root.available && <small>찾을 수 없음</small>}
              <Button type="button" size="sm" variant="outline" aria-label={`${root.name} 빼기`} onClick={() => void model.remove(root.path)}>빼기</Button>
            </li>
          ))}
        </ul>
        <Button type="button" variant="outline" onClick={() => void model.add()}><FolderPlus size={16} /> 디렉터리 추가…</Button>
      </section>
      {model.active && (
        <section aria-labelledby="settings-models">
          <h3 id="settings-models">모델</h3>
          <p>{model.active.name}에서 대화할 agent와 모델입니다. 바꾸면 새 대화를 시작합니다.</p>
          <div ref={setModels} />
        </section>
      )}
    </dialog>
  );
}
