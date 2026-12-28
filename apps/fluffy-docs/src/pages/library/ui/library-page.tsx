import { StatusBar } from "@yoophi/app-kit-react";
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from "@yoophi/app-kit-react/panels";
import "./library-page.css";

export function LibraryPage() {
  return (
    <main className="library">
      <ResizablePanelGroup orientation="horizontal" className="library-panels">
        <ResizablePanel defaultSize="200px" minSize="140px" maxSize="360px"><nav className="library-sidebar" aria-label="디렉터리" /></ResizablePanel>
        <ResizableHandle />
        <ResizablePanel defaultSize="38%" minSize="220px"><section className="library-files" aria-label="파일" /></ResizablePanel>
        <ResizableHandle />
        <ResizablePanel minSize="260px"><section className="library-document" aria-label="문서" /></ResizablePanel>
      </ResizablePanelGroup>
      <StatusBar />
    </main>
  );
}
