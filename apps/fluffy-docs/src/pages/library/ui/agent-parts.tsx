import { AtSign, Pilcrow, X } from "lucide-react";
import { memo } from "react";
import ReactMarkdown, { type Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import type { MentionProps } from "@yoophi/workbench-agent-chat/ui";

// An image loads without a click, so an answer could send what the agent read to any server. It becomes a link instead.
const components: Components = {
  img: ({ src, alt }) => <a href={typeof src === "string" ? src : undefined}>{`이미지: ${alt || src || "주소 없음"}`}</a>,
};

/** `onLink` gets the address of a link in the answer. */
export const Answer = memo(function Answer({ text, onLink }: { text: string; onLink: (href: string) => void }) {
  return (
    <article className="agent-answer" onClick={event => {
      const href = (event.target as Element).closest("a")?.getAttribute("href");
      if (href == null) return;
      event.preventDefault();
      onLink(href);
    }}>
      <ReactMarkdown remarkPlugins={[remarkGfm]} components={components}>{text}</ReactMarkdown>
    </article>
  );
}, (old, next) => old.text === next.text);

export function Attachment({ mention, remove }: MentionProps) {
  const block = mention.kind === "block", Icon = block ? Pilcrow : AtSign;
  return (
    <span className="agent-mention" title={block ? mention.title : decodeURIComponent(mention.id)}>
      <Icon size={12} aria-hidden="true" /><span>{mention.title}</span>
      {remove && <button type="button" aria-label={block ? "블록 첨부 빼기" : "문서 첨부 빼기"} onClick={remove}><X size={12} /></button>}
    </span>
  );
}
