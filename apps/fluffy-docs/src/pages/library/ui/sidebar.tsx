import { Folder, Settings } from "lucide-react";
import { dropTarget } from "../../../features/manage-files";
import type { RootsModel } from "../model";

export function Sidebar({ model, moveInto, openSettings }: { model: RootsModel; moveInto: (root: string, from: string) => void; openSettings: () => void }) {
  return (
    <nav className="library-sidebar" aria-label="디렉터리">
      <h2>디렉터리</h2>
      <ul>
        {model.roots?.map(root => (
          <li key={root.path} {...(root.available && dropTarget(from => moveInto(root.path, from)))}>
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
