import { listen } from "@tauri-apps/api/event";
import { Button, StatusBar } from "@yoophi/app-kit-react";
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from "@yoophi/app-kit-react/panels";
import { FolderPlus } from "lucide-react";
import { useEffect, useState } from "react";
import { moveEntry, nameOf, parentOf } from "../../../entities/folder";
import { useReading, useRoots } from "../model";
import { LibraryPane } from "./library-pane";
import { SettingsDialog } from "./settings-dialog";
import { Sidebar } from "./sidebar";
import "./library-page.css";

export function LibraryPage() {
  const [message, setMessage] = useState("");
  const [settings, setSettings] = useState(false);
  // Where the directory on screen puts the models of its agent.
  const [models, setModels] = useState<HTMLElement | null>(null);
  const reading = useReading();
  const model = useRoots(error => setMessage(String(error)));

  // A directory keeps its state and its running conversation once it has been opened.
  const [opened, setOpened] = useState<readonly string[]>([]);
  const active = model.active?.path;
  useEffect(() => { if (active) setOpened(list => list.includes(active) ? list : [...list, active]); }, [active]);

  // An entry to show: dropped on a directory here, or opened by an agent.
  const [visit, setVisit] = useState<{ from?: string; to: string } | null>(null);
  async function moveInto(root: string, from: string) {
    if (parentOf(from) === root) return;
    try {
      setVisit({ from, to: await moveEntry(from, `${root}/${nameOf(from)}`) });
      setMessage("");
      model.activate(root);
    } catch (error) { setMessage(String(error)); }
  }

  const paths = model.roots?.map(root => root.path);
  useEffect(() => {
    const stop = listen<{ path: string }>("open-document", ({ payload: { path } }) => {
      const root = paths?.filter(item => path.startsWith(`${item}/`)).sort((a, b) => b.length - a.length)[0];
      if (!root) return;
      model.activate(root);
      setVisit({ to: path });
    });
    return () => { void stop.then(off => off()); };
  }, [paths?.join("\n")]);

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (!event.metaKey || event.key !== ",") return;
      event.preventDefault();
      setSettings(true);
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  return (
    <main className="library">
      <ResizablePanelGroup orientation="horizontal" className="library-panels">
        <ResizablePanel defaultSize="200px" minSize="140px" maxSize="360px"><Sidebar model={model} moveInto={moveInto} openSettings={() => setSettings(true)} /></ResizablePanel>
        <ResizableHandle />
        <ResizablePanel minSize="480px">
          {model.roots?.filter(root => root.available && opened.includes(root.path)).map(root => <LibraryPane key={root.path} root={root} active={root.path === active} visit={visit} message={message} report={setMessage} reading={reading} openSettings={() => setSettings(true)} models={settings ? models : null} />)}
          {model.roots && !model.active && (
            <div className="library-empty">
              <p>{model.roots.length ? "등록한 디렉터리를 찾을 수 없습니다." : "마크다운이 있는 디렉터리를 등록하세요."}</p>
              <Button type="button" onClick={() => void model.add()}><FolderPlus size={16} /> 디렉터리 추가</Button>
            </div>
          )}
        </ResizablePanel>
      </ResizablePanelGroup>
      {!model.active && <StatusBar center={message} />}
      <SettingsDialog open={settings} close={() => setSettings(false)} model={model} setModels={setModels} />
    </main>
  );
}
