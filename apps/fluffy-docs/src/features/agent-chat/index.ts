import { invoke, isTauri } from "@tauri-apps/api/core";
import { useAgent, type Mention } from "@yoophi/workbench-agent-chat";
import type { ConnectionInfo } from "@yoophi/workbench-client";
import type { MarkdownBlock } from "../../entities/document";

const sessionNote = (root: string) =>
  `[fluffy-docs] 이 대화는 fluffy-docs 앱에서 디렉터리 "${root}"의 문서를 보며 나누는 것입니다. `
  + "먼저 fluffy-docs MCP 도구 get_instructions 를 읽으세요. 이 디렉터리의 마크다운과 HTML은 반드시 fluffy-docs MCP 도구로만 고치세요. 다른 방법으로 고치면 사용자가 변경을 확인하거나 되돌릴 수 없습니다. "
  + '메시지가 @doc#<경로> "<파일 이름>" 줄로 시작하면 사용자가 그 문서를 보며 한 말이고, <경로>는 URL 인코딩한 디렉터리 기준 상대 경로입니다. '
  + '@block#<경로>:<첫 줄>-<끝 줄> "<원문>" 줄은 사용자가 그 문서에서 고른 블록입니다. 부탁은 고른 블록에 대한 것이니 다른 곳은 고치지 마세요.\n\n';

/** Matches the note whatever directory it named. */
export const sessionNotePattern = /^\[fluffy-docs\][^\n]*\n\n/;

/** A document as an attachment. Its ID cannot hold spaces, so the path is encoded. */
export const documentMention = (root: string, path: string): Mention => ({
  kind: "doc", id: encodeURIComponent(path.slice(root.length + 1)), title: path.slice(path.lastIndexOf("/") + 1),
});

/** A selected block as an attachment. It carries its text, because the lines may have moved when the agent gets to it. */
export const blockMention = (root: string, path: string, block: MarkdownBlock): Mention => ({
  kind: "block", id: `${documentMention(root, path).id}:${block.startLine}-${block.endLine}`, title: block.rawContent,
});

/** One agent conversation for each registered directory. The agent works in that directory. */
export const useDirectoryAgent = (root: string) =>
  useAgent({
    // The Agentic Workbench server runs the ACP agents; a plain browser has none.
    connection: isTauri() ? () => invoke<ConnectionInfo>("agent_connection") : null,
    mcp: { name: "fluffy-docs", url: () => invoke<string>("mcp_url", { root }) },
    storagePrefix: "fluffy-docs",
    sessionKey: root,
    cwd: () => root,
    intro: () => sessionNote(root),
  }, 0);
