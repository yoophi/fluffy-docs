import { IconButton, StatusBar, Toolbar } from "@yoophi/app-kit-react";
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from "@yoophi/app-kit-react/panels";
import { Columns3, Eye, EyeOff, Info, List, MoveHorizontal, Settings, TableOfContents } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { DocumentView, followLink, HtmlView, isHtml, reportContext, type LinkTarget, type MarkdownBlock } from "../../../entities/document";
import { nameOf } from "../../../entities/folder";
import type { Root } from "../../../entities/root";
import { blockMention, documentMention, sessionNotePattern, useDirectoryAgent } from "../../../features/agent-chat";
import { ColumnView, ListView, useBrowser, type EntryTools } from "../../../features/browse";
import { useFileActions } from "../../../features/manage-files";
import { ChangesDialog, useChanges } from "../../../features/review-changes";
import type { Reading } from "../model";
import { AgentBar, AgentChat, AgentModels, useMentions } from "@yoophi/workbench-agent-chat/ui";
import { Answer, Attachment } from "./agent-parts";
import { DocumentTabs } from "./document-tabs";
import "./agent.css";

const noBlocks: MarkdownBlock[] = [];

/** One registered directory: its files and the document being read. It stays mounted while another one is shown. */
export function LibraryPane({ root, active, visit, message, report, reading, openSettings, models }: {
  root: Root; active: boolean; visit: { from?: string; to: string } | null;
  message: string; report: (message: string) => void; reading: Reading;
  openSettings: () => void; models: HTMLElement | null;
}) {
  const browser = useBrowser(root.path);
  const files = useFileActions(browser, report);
  const agent = useDirectoryAgent(root.path);
  const review = useChanges(root.path, report);
  const [reviewing, setReviewing] = useState(false);
  const changed = useMemo(() => new Set(review.changes.map(change => change.path)), [review.changes]);
  const tools: EntryTools = {
    ...files,
    name: entry => <>{files.name(entry)}{entry.hidden && <EyeOff className="entry-hidden" size={13} role="img" aria-label="숨김" />}{changed.has(entry.path) && <span className="entry-changed" role="img" aria-label="agent가 변경함" />}</>,
  };
  const [jump, setJump] = useState<LinkTarget | null>(null);

  // The selected blocks belong to one document and go with the next message.
  const [picked, setPicked] = useState<{ path: string | null; blocks: MarkdownBlock[] }>({ path: null, blocks: [] });
  const blocks = picked.path === browser.document ? picked.blocks : [];
  const setBlocks = (next: MarkdownBlock[], path = browser.document) => setPicked({ path, blocks: next });
  const input = useRef<HTMLTextAreaElement>(null);
  /** Empties the selection for a message being sent. The returned function brings it back when that failed. */
  function takeBlocks() {
    setBlocks([]);
    return () => setPicked(current => current.blocks.length ? current : picked);
  }

  // The document on screen and what is selected in it go with the next message.
  const attached = useMentions(browser.document ? [documentMention(root.path, browser.document)] : []);
  const blockMentions = browser.document ? blocks.map(block => blockMention(root.path, browser.document!, block)) : [];

  function open(next: LinkTarget) {
    report("");
    // Only a document on screen can scroll to a heading.
    void browser.reveal(next.path).then(() => setJump(next));
  }

  // An entry dropped on a directory in the sidebar leaves one pane and arrives in another.
  useEffect(() => {
    if (!visit) return;
    void (async () => {
      if (visit.from?.startsWith(`${root.path}/`)) await browser.follow(visit.from, visit.to);
      if (visit.to.startsWith(`${root.path}/`)) await browser.reveal(visit.to);
    })();
  }, [visit]);

  useEffect(() => { if (active) void reportContext(root.path, browser.document); }, [active, browser.document]);

  useEffect(() => {
    if (!active) return;
    function onKeyDown(event: KeyboardEvent) {
      if (event.metaKey && event.shiftKey && event.code === "KeyN") {
        event.preventDefault();
        files.addFolder(browser.place);
        return;
      }
      if (event.ctrlKey && event.key === "Tab" && browser.document) {
        event.preventDefault();
        const { paths } = browser.tabs;
        browser.show(paths[(paths.indexOf(browser.document) + (event.shiftKey ? -1 : 1) + paths.length) % paths.length]);
        return;
      }
      // Without a document the menu gets the key and closes the window.
      if (event.metaKey && !event.shiftKey && !event.altKey && event.code === "KeyW" && browser.document) {
        event.preventDefault();
        if (!event.repeat) browser.close(browser.document);
        return;
      }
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
                {browser.view === "columns" && <IconButton aria-label="수정일과 크기 보기" title="수정일과 크기 보기" aria-pressed={browser.showDetails} onClick={() => browser.setShowDetails(!browser.showDetails)}><Info size={16} /></IconButton>}
                <IconButton aria-label="숨긴 항목 보기" title="숨긴 항목 보기" aria-pressed={browser.showHidden} onClick={() => browser.setShowHidden(!browser.showHidden)}><Eye size={16} /></IconButton>
                <IconButton aria-label="목록으로 보기" title="목록으로 보기 (⌘1)" aria-pressed={browser.view === "list"} onClick={() => browser.setView("list")}><List size={16} /></IconButton>
                <IconButton aria-label="열로 보기" title="열로 보기 (⌘2)" aria-pressed={browser.view === "columns"} onClick={() => browser.setView("columns")}><Columns3 size={16} /></IconButton>
              </Toolbar>
            </header>
            <div className="library-entries" {...files.folder(root.path)} onKeyDown={files.onKeyDown}>
              {browser.error ? <p className="library-note" role="alert">{browser.error}</p>
                : browser.folders.get(root.path)?.length === 0 ? <p className="library-note">{browser.allHidden ? "숨긴 항목만 있습니다." : "마크다운이나 HTML 문서가 없습니다."}</p>
                : browser.view === "list" ? <ListView browser={browser} tools={tools} /> : <ColumnView browser={browser} tools={tools} />}
            </div>
          </section>
        </ResizablePanel>
        <ResizableHandle />
        <ResizablePanel minSize="260px">
          <section className="library-document" aria-label="문서"
            onKeyDown={event => { if (event.key === "Escape" && !event.nativeEvent.isComposing) setBlocks([]); }}>
            {browser.document
              ? <>
                  <DocumentTabs browser={browser} report={report} />
                  <header className="library-bar">
                    <h2 title={browser.document}>{browser.document.slice(root.path.length + 1)}</h2>
                    {!isHtml(browser.document) && <Toolbar aria-label="문서 보기 방식">
                      <IconButton aria-label="전체 너비로 보기" title="전체 너비로 보기" aria-pressed={reading.wide} onClick={() => reading.toggle("wide")}><MoveHorizontal size={16} /></IconButton>
                      <IconButton aria-label="목차 보기" title="목차 보기" aria-pressed={reading.toc} onClick={() => reading.toggle("toc")}><TableOfContents size={16} /></IconButton>
                    </Toolbar>}
                  </header>
                  {/* In an order of their own: a frame that moves in the page loses its document. */}
                  {browser.tabs.paths.slice().sort().map(path => (
                    <div key={path} className="library-tab" role="tabpanel" aria-label={nameOf(path)} hidden={path !== browser.document}>
                      {isHtml(path) ? <HtmlView path={path} target={jump} onOpen={open} report={report} />
                      : <DocumentView path={path} target={jump} wide={reading.wide} toc={reading.toc} selected={picked.path === path ? picked.blocks : noBlocks}
                        onSelect={next => setBlocks(next, path)} onAsk={() => input.current?.focus()} onOpen={open} report={report} />}
                    </div>
                  ))}
                </>
              : <p className="library-note">문서를 고르면 여기에 표시합니다.</p>}
            <AgentChat agent={agent} intro={sessionNotePattern} mentions={[...attached.mentions, ...blockMentions]}
              detach={mention => mention.kind === "block"
                ? setBlocks(blocks.filter((_, at) => blockMentions[at].id !== mention.id))
                : attached.detach(mention)}
              takeMentions={takeBlocks} input={input} Mention={Attachment}
              toolsUnavailable="이 에이전트는 fluffy-docs 도구를 쓸 수 없습니다." placeholder="문서에 대해 묻거나 고쳐 달라고 해보세요"
              answer={text => <Answer text={text} onLink={href => void followLink(browser.document ?? `${root.path}/_.md`, href, open, report)} />} />
          </section>
        </ResizablePanel>
      </ResizablePanelGroup>
      <StatusBar center={message}
        start={review.changes.length > 0 && <button type="button" className="library-changes" onClick={() => setReviewing(true)}>변경 {review.changes.length}</button>}
        end={<AgentBar agent={agent} ring menuEnd={close => (
          <button type="button" className="agent-menu-settings" onClick={() => { close(); openSettings(); }}>
            <Settings size={15} aria-hidden="true" /><span>설정…</span><kbd>⌘,</kbd>
          </button>
        )} />} />
      <ChangesDialog open={reviewing} close={() => setReviewing(false)} root={root.path} model={review} />
      {active && models && createPortal(<AgentModels agent={agent} name="settings-model" />, models)}
    </div>
  );
}
