import { ArrowUp, AtSign, ChevronDown, ChevronUp, Pilcrow, X } from "lucide-react";
import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState, type RefObject } from "react";
import ReactMarkdown, { type Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import { readMessage, threadRows, type Mention } from "@yoophi/workbench-agent-chat";
import { sessionNotePattern } from "../../../features/agent-chat";
import type { Agent } from "./agent-models";

// An image loads without a click, so an answer could send what the agent read to any server. It becomes a link instead.
const components: Components = {
  img: ({ src, alt }) => <a href={typeof src === "string" ? src : undefined}>{`이미지: ${alt || src || "주소 없음"}`}</a>,
};

/** `onLink` gets the address of a link in the answer. */
const Answer = memo(function Answer({ text, onLink }: { text: string; onLink: (href: string) => void }) {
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

function Attachment({ mention, remove }: { mention: Mention; remove?: () => void }) {
  const block = mention.kind === "block", Icon = block ? Pilcrow : AtSign;
  return (
    <span className="agent-mention" title={block ? mention.title : decodeURIComponent(mention.id)}>
      <Icon size={12} aria-hidden="true" /><span>{mention.title}</span>
      {remove && <button type="button" aria-label={block ? "블록 첨부 빼기" : "문서 첨부 빼기"} onClick={remove}><X size={12} /></button>}
    </span>
  );
}

function UserMessage({ sent, pending }: { sent: string; pending?: boolean }) {
  const { text, mentions } = readMessage(sent, sessionNotePattern);
  return (
    <p className="agent-message-user" data-pending={pending || undefined}>
      {mentions.map(mention => <Attachment key={mention.id} mention={mention} />)}
      {text}
    </p>
  );
}

/**
 * Floating over the document: a message box, with the conversation above it once it has started.
 * `reading` is the document on screen, `blocks` what is selected in it; they are attached to the next message.
 */
export function AgentChat({ agent, reading, blocks, removeBlock, takeBlocks, input, onLink }: {
  agent: Agent; reading: Mention | null; blocks: Mention[]; removeBlock: (index: number) => void; takeBlocks: () => () => void;
  input: RefObject<HTMLTextAreaElement | null>; onLink: (href: string) => void;
}) {
  const [draft, setDraft] = useState("");
  const [open, setOpen] = useState(true);
  // Removing the attachment lasts until another document is opened.
  const [detached, setDetached] = useState<string | null>(null);
  const mention = reading && reading.id !== detached ? reading : null;
  const thread = useRef<HTMLDivElement>(null);
  // The webview has no `field-sizing: content`, so the box grows with its text here, up to the CSS max-height.
  useLayoutEffect(() => {
    const box = input.current;
    if (!box) return;
    box.style.height = "auto";
    box.style.height = `${box.scrollHeight}px`;
  }, [draft]);
  const { session } = agent;
  const rows = useMemo(() => threadRows(session?.events ?? []), [session?.events]);
  const shown = !!session && open;

  useEffect(() => {
    thread.current?.scrollTo({ top: thread.current.scrollHeight });
  }, [rows, agent.queue.length, agent.asking.length, shown]);

  async function send() {
    const text = draft.trim();
    if (!text) return;
    setDraft("");
    setOpen(true);
    const restoreBlocks = takeBlocks();
    if (await agent.submit(text, mention ? [mention, ...blocks] : blocks)) return;
    setDraft(current => current || text);
    restoreBlocks();
  }

  return (
    <section className="agent-chat" aria-label="에이전트 대화">
      {shown && (
        <div className="agent-thread" ref={thread} role="log" aria-live="polite">
          {session.historyIncomplete && <p className="agent-thread-note">일부 대화 기록을 가져오지 못했습니다.</p>}
          {agent.mcpUnavailable && <p className="agent-thread-note">이 에이전트는 fluffy-docs 도구를 쓸 수 없습니다.</p>}
          {agent.resumeFailure && <p className="agent-thread-note" title={agent.resumeFailure}>이전 대화를 이어가지 못해 새 대화로 시작했습니다.</p>}
          {rows.map(row => row.role === "user"
            ? <UserMessage key={row.key} sent={row.text} />
            : <Answer key={row.key} text={row.text} onLink={onLink} />)}
          {agent.queue.map((sent, index) => <UserMessage key={index} sent={sent} pending />)}
          {agent.asking.map(permission => (
            <div key={permission.id} className="agent-permission" role="group" aria-label={permission.title}>
              <p>{permission.title}</p>
              <div>{permission.options.map(option => (
                <button type="button" key={option.optionId} disabled={permission.responding}
                  onClick={() => agent.respondPermission(permission.id, option.optionId)}>{option.name}</button>
              ))}</div>
            </div>
          ))}
          {session.status === "busy" && !agent.asking.length && <p className="agent-thread-note">응답 중…</p>}
        </div>
      )}
      {agent.error && <p className="agent-chat-error" role="alert">{agent.error}</p>}
      <form className="agent-input" onSubmit={event => { event.preventDefault(); void send(); }}>
        {session && (
          <button type="button" aria-label={open ? "대화 접기" : "대화 펼치기"} aria-expanded={open} onClick={() => setOpen(!open)}>
            {open ? <ChevronDown size={16} /> : <ChevronUp size={16} />}
          </button>
        )}
        <div className="agent-input-field">
          {(mention || blocks.length > 0) && (
            <div className="agent-attachments">
              {mention && <Attachment mention={mention} remove={() => setDetached(mention.id)} />}
              {blocks.map((block, index) => <Attachment key={block.id} mention={block} remove={() => removeBlock(index)} />)}
            </div>
          )}
          <textarea ref={input} rows={1} value={draft} aria-label="에이전트에게 보낼 메시지" disabled={!agent.agent}
          placeholder={agent.agent ? "문서에 대해 묻거나 고쳐 달라고 해보세요" : agent.loading ? "에이전트 연결 중…" : "에이전트를 쓸 수 없습니다"}
          onChange={event => setDraft(event.target.value)}
          onKeyDown={event => {
            // Enter also confirms a Korean IME composition; that Enter must not send.
            if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229) return;
            event.preventDefault();
            void send();
          }} />
        </div>
        <button type="submit" className="agent-send" aria-label="보내기" disabled={!agent.agent || !draft.trim()}><ArrowUp size={16} /></button>
      </form>
    </section>
  );
}
