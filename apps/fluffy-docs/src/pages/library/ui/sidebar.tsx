import { Folder, Settings } from "lucide-react";
import type { RootsModel } from "../model";

export function Sidebar({ model, openSettings }: { model: RootsModel; openSettings: () => void }) {
  return (
    <nav className="library-sidebar" aria-label="디렉터리">
      <h2>디렉터리</h2>
      <ul>
        {model.roots?.map(root => (
          <li key={root.path}>
            <button type="button" title={root.path} disabled={!root.available}
              aria-current={root.path === model.active?.path || undefined} onClick={() => model.activate(root.path)}>
              <Folder size={15} aria-hidden="true" />
              <span>{root.name}</span>
              {!root.available && <small>찾을 수 없음</small>}
            </button>
          </li>
        ))}
      </ul>
      <button type="button" className="library-settings" onClick={openSettings}><Settings size={15} aria-hidden="true" /><span>설정…</span><kbd>⌘,</kbd></button>
    </nav>
  );
}
