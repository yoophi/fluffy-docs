import { convertFileSrc } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef, useState } from "react";
import { followLink, openPage, type LinkTarget, type Page } from "..";
import { leavesDirectory, shortcutOf } from "../model/frame";
import { touches } from "../model/links";

/**
 * An HTML document in a frame of its own. `inbound/html.rs` decides what it may do; here it only gets its shortcuts and links to
 * other documents. `target` is the last link that was followed; it may lead to a heading here.
 */
export function HtmlView({ path, target, onOpen, report }: {
  path: string; target: LinkTarget | null; onOpen: (target: LinkTarget) => void; report: (message: string) => void;
}) {
  const frame = useRef<HTMLIFrameElement>(null);
  const [page, setPage] = useState<Page | null>(null);
  const [heading, setHeading] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    let current = true, known: string | null = null;
    const load = () => openPage(path, known).then(
      next => { if (current) { setError(""); if (next) { known = next.version; setPage(next); } } },
      reason => { if (current) { known = null; setPage(null); setError(String(reason)); } },
    );
    void load();
    const stop = listen<{ paths: string[] }>("files-changed", ({ payload }) => { if (touches(payload.paths, path)) void load(); });
    return () => { current = false; void stop.then(off => off()); };
  }, [path]);

  useEffect(() => { if (target?.path === path && target.heading) setHeading(`#${encodeURIComponent(target.heading)}`); }, [target]);

  useEffect(() => {
    function onMessage({ source, data }: MessageEvent) {
      // A page that is not in use has nothing to report.
      if (!source || source !== frame.current?.contentWindow || document.activeElement !== frame.current) return;
      const shortcut = shortcutOf(data?.shortcut);
      if (shortcut) window.dispatchEvent(new KeyboardEvent("keydown", shortcut));
      const href = data?.href;
      if (typeof href !== "string") return;
      if (leavesDirectory(href)) report(`HTML 문서의 외부 링크는 열지 않습니다: ${href.slice(0, 200)}`);
      else void followLink(path, href, onOpen, report);
    }
    window.addEventListener("message", onMessage);
    return () => window.removeEventListener("message", onMessage);
  });

  if (error) return <p className="library-note" role="alert">{error}</p>;
  return page && <iframe ref={frame} className="html-view" title={path.slice(path.lastIndexOf("/") + 1)} sandbox="allow-scripts" src={convertFileSrc(page.ticket, "html-document") + heading} />;
}
