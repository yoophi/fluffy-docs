import { IconButton } from "@yoophi/app-kit-react";
import type { MermaidExpandedDialogComponents } from "@yoophi/markdown-annotation-react";
import { X } from "lucide-react";
import { cloneElement, createContext, useContext, useEffect, useRef } from "react";

const OpenChange = createContext<(open: boolean) => void>(() => {});

/** Shows a chart in a native modal dialog. The viewer brings the chart and its zoom buttons. */
export const mermaidDialog: MermaidExpandedDialogComponents = {
  Root: ({ onOpenChange, children }) => <OpenChange value={onOpenChange}>{children}</OpenChange>,
  Trigger: function Trigger({ children }) {
    const change = useContext(OpenChange);
    return cloneElement(children as React.ReactElement<React.ComponentProps<"button">>, { onClick: () => change(true), title: "크게 보기", "aria-label": "차트 크게 보기" });
  },
  Content: function Content({ children }) {
    const change = useContext(OpenChange);
    const dialog = useRef<HTMLDialogElement>(null);
    useEffect(() => {
      const element = dialog.current!;
      element.showModal();
      // Out of sight, once another tab is shown, an open dialog would still block the whole app.
      const watch = new ResizeObserver(() => { if (!element.offsetWidth) element.close(); });
      watch.observe(element);
      return () => watch.disconnect();
    }, []);
    // The dialog lies inside the block of its chart: a click must not select that block, nor Esc empty the selection.
    return (
      <dialog ref={dialog} className="mermaid-dialog" aria-label="차트 크게 보기" onClose={() => change(false)}
        onClick={event => { event.stopPropagation(); if (event.target === event.currentTarget) dialog.current?.close(); }}
        onKeyDown={event => { if (event.key === "Escape") event.stopPropagation(); }}>
        <IconButton className="mermaid-dialog-close" aria-label="닫기" title="닫기" onClick={() => dialog.current?.close()}><X size={16} /></IconButton>
        {children}
      </dialog>
    );
  },
};
