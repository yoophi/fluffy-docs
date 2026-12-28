import { IconButton, Toolbar } from "@yoophi/app-kit-react";
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from "@yoophi/app-kit-react/panels";
import { Columns3, List } from "lucide-react";
import { useEffect } from "react";
import type { Root } from "../../../entities/root";
import { ColumnView, ListView, useBrowser } from "../../../features/browse";

/** One registered directory: its files and the document being read. It stays mounted while another one is shown. */
export function LibraryPane({ root, active }: { root: Root; active: boolean }) {
  const browser = useBrowser(root.path);

  useEffect(() => {
    if (!active) return;
    function onKeyDown(event: KeyboardEvent) {
      if (!event.metaKey || event.shiftKey || event.altKey || (event.key !== "1" && event.key !== "2")) return;
      event.preventDefault();
      browser.setView(event.key === "1" ? "list" : "columns");
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  });

  return (
    <div className="library-pane" hidden={!active}>
      <ResizablePanelGroup orientation="horizontal">
        <ResizablePanel defaultSize="42%" minSize="240px">
          <section className="library-files" aria-label={`${root.name} 파일`}>
            <header className="library-bar">
              <h1 title={root.path}>{root.name}</h1>
              <Toolbar aria-label="보기 방식">
                <IconButton aria-label="목록으로 보기" title="목록으로 보기 (⌘1)" aria-pressed={browser.view === "list"} onClick={() => browser.setView("list")}><List size={16} /></IconButton>
                <IconButton aria-label="열로 보기" title="열로 보기 (⌘2)" aria-pressed={browser.view === "columns"} onClick={() => browser.setView("columns")}><Columns3 size={16} /></IconButton>
              </Toolbar>
            </header>
            <div className="library-entries">
              {browser.error ? <p className="library-note" role="alert">{browser.error}</p>
                : browser.folders.get(root.path)?.length === 0 ? <p className="library-note">마크다운 문서가 없습니다.</p>
                : browser.view === "list" ? <ListView browser={browser} /> : <ColumnView browser={browser} />}
            </div>
          </section>
        </ResizablePanel>
        <ResizableHandle />
        <ResizablePanel minSize="260px"><section className="library-document" aria-label="문서" /></ResizablePanel>
      </ResizablePanelGroup>
    </div>
  );
}
