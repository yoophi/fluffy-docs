import { IconButton, Toolbar } from "@yoophi/app-kit-react";
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from "@yoophi/app-kit-react/panels";
import { Columns3, List } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { DocumentView, type LinkTarget } from "../../../entities/document";
import type { Root } from "../../../entities/root";
import { ColumnView, ListView, useBrowser } from "../../../features/browse";

/** One registered directory: its files and the document being read. It stays mounted while another one is shown. */
export function LibraryPane({ root, active, report }: { root: Root; active: boolean; report: (message: string) => void }) {
  const browser = useBrowser(root.path);
  const [jump, setJump] = useState<LinkTarget | null>(null);
  const target = useMemo(() => !browser.document ? null : jump?.path === browser.document ? jump : { path: browser.document, heading: null }, [browser.document, jump]);

  function open(next: LinkTarget) {
    report("");
    setJump(next);
    void browser.reveal(next.path);
  }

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
        <ResizablePanel minSize="260px">
          <section className="library-document" aria-label="문서">
            {target
              ? <>
                  <header className="library-bar"><h2 title={target.path}>{target.path.slice(root.path.length + 1)}</h2></header>
                  <DocumentView target={target} onOpen={open} report={report} />
                </>
              : <p className="library-note">문서를 고르면 여기에 표시합니다.</p>}
          </section>
        </ResizablePanel>
      </ResizablePanelGroup>
    </div>
  );
}
