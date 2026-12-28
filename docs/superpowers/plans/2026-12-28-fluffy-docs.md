# fluffy-docs Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 등록한 디렉터리의 마크다운을 Finder처럼 훑어 읽고, agent가 MCP로 고친 내용을 확인하거나 되돌리는 Tauri 앱의 첫 버전을 만든다.

**Architecture:** Rust가 등록 디렉터리, 파일 접근, 변경 기록, MCP 서버를 맡고 React가 화면을 맡는다. 앱 화면과 MCP는 같은 `application` 함수를 부른다. agent 대화는 vendored `workbench-agent-chat`이 처리한다.

**Tech Stack:** Tauri 2, React 19, TypeScript 5.8, Vite 7, Tailwind 4, Rust 2021, rmcp 3, axum 0.8, notify 6, app-kit 2026.12.3, agentic-workspace `7b118a6a`

**Spec:** `docs/superpowers/specs/2026-12-28-fluffy-docs-design.md`

## Global Constraints

- 참조 앱: `../fluffy-mind` (`d636bc1`). 아래에서 "mind의 X"는 그 저장소의 파일이다.
- Node 22.12 이상, pnpm 9.10.0(`packageManager`로 고정). Cargo는 `cargo gc`로, Tauri는 `--runner cargo-gc`로 실행한다. `tauri.conf.json`에 `build.runner`를 쓰지 않는다.
- 식별자 `com.yoophi.fluffy-docs`, 첫 버전 `2026.12.0`. package.json, Cargo.toml, tauri.conf.json, 두 plugin.json의 버전이 같다.
- 포트: Vite `1428`, MCP 배포 `7443`, MCP 개발 `7444`, 재정의 환경변수 `FLUFFY_DOCS_MCP_ADDR`.
- 화면 문구는 한국어, 코드 주석과 스킬은 영어. 문서의 도표는 Mermaid.
- 마크다운 확장자는 대소문자 구분 없이 `md`, `markdown`. 점으로 시작하는 이름과 `node_modules`는 목록과 MCP에서 뺀다.
- 파일 명령은 `Roots::resolve`를 거친 경로만 쓴다. 덮어쓰는 이동은 없다. 삭제는 휴지통만 쓴다.
- 문서 최대 크기 4 MiB, UTF-8만 연다.
- `vendor/agentic-workspace`는 고치지 않는다.
- `trash` crate는 관리가 중단돼 쓰지 않는다. `objc2-foundation`의 `NSFileManager.trashItemAtURL`을 쓴다.

## Review Focus

1. macOS가 만든 자모 분리(NFD) 파일 이름을 조합형(NFC) 링크로 찾기 → 같은 문서가 열린다. (Task 4)
2. `Note.md`를 `note.md`로 대소문자만 바꾸기 → "이미 있음" 없이 바뀐다. (Task 5)
3. 등록한 디렉터리 안의 심볼릭 링크가 바깥을 가리킴 → 목록에서 빠지고 직접 열어도 거절한다. (Task 2, 3)
4. 이름에서 `.md`를 지우고 확정하기 → 확장자가 유지돼 목록에서 사라지지 않는다. (Task 5)
5. agent가 고친 문서를 사용자가 다른 앱에서 또 고친 뒤 되돌리기 → 묻기 전에는 덮어쓰지 않는다. (Task 6)

## File Structure

```
apps/fluffy-docs/src/
  app/                    main.tsx, theme.css
  pages/library/ui/       library-page.tsx, library-page.css, sidebar.tsx, settings-dialog.tsx,
                          agent-bar.tsx, agent-chat.tsx, agent-models.tsx
  features/browse/        ui/list-view.tsx, ui/column-view.tsx, model/use-browser.ts
  features/manage-files/  model/use-file-actions.ts, ui/name-field.tsx
  features/agent-chat/    index.ts
  features/review-changes/ ui/changes-dialog.tsx, model/use-changes.ts
  entities/folder/        api.ts, model/rows.ts, model/rows.test.ts
  entities/document/      api.ts, ui/document-view.tsx, ui/viewer-components.tsx, document-view.css
apps/fluffy-docs/src-tauri/src/
  domain/mod.rs           이름 검사, 마크다운 판별, 링크 해석(순수 함수)
  application/            roots.rs, documents.rs, changes.rs
  infrastructure/         mod.rs(원자적 쓰기, 휴지통, 서버 찾기), watcher.rs
  inbound/                mod.rs(Tauri 명령), agent.rs, mcp.rs
plugins/fluffy-docs/      skills/fluffy-docs/SKILL.md, 두 plugin.json, .mcp.json
```

---

### Task 1: 실행되는 앱 뼈대

**Files:**
- Create: 루트 `package.json`, `pnpm-workspace.yaml`, `Cargo.toml`, `tsconfig.base.json`, `.gitignore`, `.gitmodules`, `AGENTS.md`, `README.md`
- Create: `vendor/agentic-workspace`(submodule), `vendor/app-kit/*-2026.12.3.tgz`
- Create: `apps/fluffy-docs/`의 `package.json`, `index.html`, `tsconfig.json`, `vite.config.ts`, `src/app/*`, `src/pages/library/*`, `src-tauri/{Cargo.toml,build.rs,tauri.conf.json,capabilities/default.json,icons/,src/main.rs}`

**Interfaces:**
- Produces: `pnpm dev`, `pnpm build`, `pnpm check-types`, `pnpm test`, `pnpm release:mac`. 빈 `LibraryPage` 컴포넌트.

- [ ] **Step 1:** mind의 루트 설정을 옮기고 이름을 바꾼다. submodule은 `7b118a6af82c444039f2993766b2b788861110d9`에 고정한다. `pnpm-workspace.yaml`에는 mind의 세 패키지에 `markdown-annotation-core`, `markdown-annotation-react`를 더한다.
- [ ] **Step 2:** `pnpm test`는 `pnpm --filter @yoophi/fluffy-docs test && cargo gc test --locked --workspace`다. 앱의 `test`는 mind와 같은 `node --experimental-strip-types --test "src/**/*.test.ts"`다.
- [ ] **Step 3:** `tauri.conf.json`의 창은 1240×800, 최소 760×520이다. CSP는 mind의 값에서 `img-src`만 `'self' data: https: asset: http://asset.localhost`로 바꾼다. `assetProtocol.enable`은 `true`, 정적 `scope`는 `[]`이며 `tauri`의 `protocol-asset` feature를 켠다.
- [ ] **Step 4:** 아이콘 SVG를 만들고 `pnpm tauri icon`으로 `icon.icns`, `icon.png`를 만든다.
- [ ] **Step 5:** `theme.css`는 mind의 파일에 다음 두 줄을 더한다.

```css
@import "@yoophi/markdown-annotation-react/styles.css";
@source "../../../../vendor/agentic-workspace/packages/markdown-annotation-react/src";
```

- [ ] **Step 6:** `LibraryPage`는 `사이드바 | 파일 영역 | 문서 영역`을 app-kit의 `ResizablePanelGroup`으로 나누고 아래에 `StatusBar`를 둔다. 내용은 비워 둔다.
- [ ] **Step 7:** `td init`을 실행하고 AGENTS.md에 td 안내와 `Run Cargo through cargo gc` 줄을 넣는다.
- [ ] **Step 8:** `pnpm install && pnpm check-types && pnpm build && cargo gc build` 실행. 기대: 모두 종료 코드 0.
- [ ] **Step 9:** `pnpm dev`로 창을 띄워 세 영역이 보이는지 화면을 캡처해 확인한다.
- [ ] **Step 10:** 커밋 `Scaffold the fluffy-docs Tauri app`.

### Task 2: 디렉터리 등록과 사이드바

**Files:**
- Create: `application/roots.rs`, `pages/library/ui/{sidebar,settings-dialog}.tsx`
- Modify: `inbound/mod.rs`, `main.rs`, `library-page.tsx`

**Interfaces:**
- Produces (Rust):
  - `Roots::load(file: PathBuf) -> Roots`
  - `Roots::list(&self) -> Vec<Root>`; `Root { path: String, name: String, available: bool }`
  - `Roots::add(&self, paths: Vec<PathBuf>) -> Result<Vec<Root>, String>`; `Roots::remove(&self, path: &Path) -> Result<Vec<Root>, String>`
  - `Roots::resolve(&self, path: &Path) -> Result<PathBuf, String>`: 있는 경로는 canonicalize하고, 없는 경로는 부모를 canonicalize한다. 등록한 디렉터리 밖이거나 숨김·`node_modules` 구간을 지나면 오류다.
  - `Roots::root_of(&self, path: &Path) -> Option<PathBuf>`: 가장 깊은 등록 디렉터리.
- Produces (명령): `list_roots`, `add_roots`(폴더 여러 개를 고르는 창), `remove_root`
- Produces (TS): `type Root = { path: string; name: string; available: boolean }`

- [ ] **Step 1: 실패하는 테스트** (`roots.rs`, `tempfile` 사용)
  - `registered_directories_survive_a_restart_without_duplicates`: 같은 폴더를 두 번 더하고 다시 `load`하면 1개다.
  - `paths_outside_registered_directories_are_refused`: `root/../other.md`, `/etc/hosts`, 바깥을 가리키는 심볼릭 링크 `root/link.md`가 모두 `Err`다.
  - `a_new_file_is_resolved_through_its_parent`: 없는 `root/new.md`는 `Ok`, `root/.git/new.md`는 `Err`다.
  - `a_missing_directory_stays_listed_as_unavailable`: 폴더를 지우면 `available == false`다.
  - `a_broken_registry_file_is_kept_aside`: 깨진 JSON이면 빈 목록으로 시작하고 원본을 `roots.json.broken`으로 남긴다.
- [ ] **Step 2:** `cargo gc test roots` 실행. 기대: 컴파일 실패.
- [ ] **Step 3:** `Roots`를 구현한다. `app_config_dir/roots.json`에 경로 배열을 원자적으로 쓴다(mind의 `write_bytes`).
- [ ] **Step 4:** 등록하고 시작할 때마다 `app.asset_protocol_scope().allow_directory(root, true)`를 부른다.
- [ ] **Step 5:** 설정 창(⌘,)에 `디렉터리` 구역을 만든다. 등록 목록, `디렉터리 추가…`, 항목마다 `빼기`가 있다. 창 구조는 mind의 `settings-dialog.tsx`를 따른다.
- [ ] **Step 6:** 사이드바에 디렉터리를 나열한다. 활성 항목은 `aria-current="true"`이고 `localStorage`의 `fluffy-docs.active-root`에 남긴다. 없는 디렉터리는 `찾을 수 없음`과 함께 비활성으로 보인다. 등록이 없으면 첫 화면에 `디렉터리 추가` 버튼을 보인다.
- [ ] **Step 7:** 테스트가 통과하는지 확인하고, 앱에서 폴더 두 개를 한 번에 등록한 뒤 재시작해 남는지 본다.
- [ ] **Step 8:** 커밋 `Register several directories in settings`.

### Task 3: 목록 보기와 열 보기

**Files:**
- Create: `application/documents.rs`, `infrastructure/watcher.rs`, `entities/folder/*`, `features/browse/*`
- Modify: `inbound/mod.rs`, `main.rs`, `library-page.tsx`

**Interfaces:**
- Consumes: `Roots::resolve`, `Roots::list`
- Produces (Rust): `documents::list(roots: &Roots, dir: &Path) -> Result<Vec<Entry>, String>`; `Entry { name, path: String, is_dir: bool, modified: u64, size: u64 }`(camelCase로 직렬화, `modified`는 Unix ms)
- Produces (명령·이벤트): `list_folder(path)`, 이벤트 `files-changed` `{ paths: string[] }`
- Produces (TS, `rows.ts`):
  - `type Sort = { by: "name" | "modified" | "size"; descending: boolean }`
  - `type Folders = ReadonlyMap<string, readonly Entry[]>`
  - `sortEntries(entries: readonly Entry[], sort: Sort): Entry[]`
  - `listRows(root: string, folders: Folders, expanded: ReadonlySet<string>, sort: Sort): { entry: Entry; depth: number }[]`
  - `columnPaths(root: string, selected: Entry | null): string[]`
- Produces (TS, `use-browser.ts`): `useBrowser(root: string)` → `{ view, setView, sort, setSort, folders, expanded, toggle, selected, select, reveal(path: string): Promise<void>, error }`. `view`는 `"list" | "columns"`다.

- [ ] **Step 1: 실패하는 Rust 테스트**
  - `only_folders_and_markdown_are_listed`: `a.md`, `B.MARKDOWN`, `c.txt`, `.hidden/`, `node_modules/`, `sub/`에서 `a.md`, `B.MARKDOWN`, `sub`만 나온다.
  - `links_that_leave_the_directory_are_not_listed`
- [ ] **Step 2: 실패하는 TS 테스트** (`rows.test.ts`)
  - 폴더가 항상 파일보다 먼저 나오고, 이름은 `localeCompare(…, "ko", { numeric: true })` 순서다. `2장.md`가 `10장.md`보다 앞선다.
  - 펼친 폴더의 자식만 `depth + 1`로 나온다. 아직 읽지 않은 폴더는 자식 없이 나온다.
  - `columnPaths("/r", /r/a/b.md)`는 `["/r", "/r/a"]`, 폴더 `/r/a`를 고르면 `["/r", "/r/a"]`다.
- [ ] **Step 3:** `list_folder`와 `rows.ts`를 구현하고 두 테스트를 통과시킨다.
- [ ] **Step 4:** `watcher.rs`: 사용할 수 있는 디렉터리를 `notify` 6으로 재귀 감시한다. 200ms 동안 이벤트를 모아 바뀐 경로의 부모와 경로 자체를 한 번에 보낸다. 등록 목록이 바뀌면 감시 대상도 바꾼다. 테스트 `a_burst_of_writes_is_reported_once`.
- [ ] **Step 5:** `useBrowser`: 폴더는 처음 펼칠 때 읽고, `files-changed`에 든 폴더 가운데 이미 읽은 것만 다시 읽는다. 선택한 파일이 사라지면 선택을 푼다. 보기와 정렬은 `localStorage`에 디렉터리별로 남긴다.
- [ ] **Step 6:** `list-view.tsx`: `role="treegrid"`와 이름·수정일·크기 열. ↑↓ 이동, → 펼치기, ← 접거나 부모로 이동. 머리글은 `aria-sort`가 있는 버튼이다.
- [ ] **Step 7:** `column-view.tsx`: 열마다 `role="listbox"`. ↑↓ 이동, → 다음 열, ← 이전 열. 열이 늘면 오른쪽 끝으로 스크롤한다.
- [ ] **Step 8:** 파일 영역 위에 `목록으로 보기`(⌘1), `열로 보기`(⌘2) 버튼을 둔다. 아이콘 보기는 넣지 않는다.
- [ ] **Step 9:** 디렉터리마다 `LibraryPane`을 처음 방문할 때 마운트하고, 다른 디렉터리로 가면 `hidden`으로 둔다. 상태와 진행 중인 대화가 유지된다.
- [ ] **Step 10:** 앱에서 `~/docs`를 등록해 두 보기와 키보드 이동, 터미널에서 만든 파일의 자동 표시를 확인한다.
- [ ] **Step 11:** 커밋 `Browse folders as a list or as columns`.

### Task 4: 문서 보기와 연결

**Files:**
- Create: `entities/document/*`
- Modify: `domain/mod.rs`, `application/documents.rs`, `inbound/mod.rs`, `library-page.tsx`

**Interfaces:**
- Consumes: `Roots::{resolve, root_of}`, `useBrowser().reveal`
- Produces (Rust):
  - `documents::read(roots: &Roots, path: &Path) -> Result<Document, String>`; `Document { path: String, text: String, version: String }`. `version`은 내용의 SHA-256 16진수다.
  - `documents::resolve_link(roots: &Roots, from: &Path, href: &str) -> Result<Option<LinkTarget>, String>`; `LinkTarget { path: String, heading: Option<String> }`
  - `domain::parse_link(href: &str) -> (String, Option<String>)`: 퍼센트 디코딩 뒤 경로와 소제목으로 나눈다. 위키 링크가 만드는 `문서%23소제목.md`도 `("문서.md", Some("소제목"))`이다.
- Produces (명령): `read_document(path)`, `resolve_link(from, href)`, `open_external(url)`(`http`, `https`, `mailto`만)
- Produces (TS): `DocumentView({ path, onOpen }: { path: string; onOpen: (target: LinkTarget) => void })`

- [ ] **Step 1: 실패하는 Rust 테스트**
  - `parse_link`: `a.md#h`, `./%ED%95%9C%EA%B8%80.md`, `./a%23h.md`, `#h`(경로는 빈 문자열).
  - `a_relative_link_wins_over_a_file_with_the_same_name`
  - `a_wikilink_finds_the_nearest_document_by_name`: `x/a.md`에서 `[[b]]`는 `x/sub/b.md`를 `y/z/b.md`보다 먼저 고른다. 거리는 두 경로의 공통 조상까지 단계 수의 합이고, 같으면 경로 사전순이다. 이름 비교는 대소문자를 가리지 않는다.
  - `a_composed_link_finds_a_decomposed_file_name`: NFD로 만든 `한글.md`를 NFC `[[한글]]`로 찾는다.
  - `links_never_leave_registered_directories`: `../../etc/hosts`는 `None`이다.
  - `large_or_binary_files_are_refused`: 4 MiB 초과와 UTF-8이 아닌 파일은 한국어 오류다.
- [ ] **Step 2:** 구현한다. 이름 검색은 `walkdir`로 등록 디렉터리를 그때그때 훑는다. NFC 정규화는 `unicode-normalization`을 쓴다. 테스트를 통과시킨다.
- [ ] **Step 3:** `DocumentView`: `parseMarkdownToBlocks(text)` 결과를 `MarkdownViewer`에 넘긴다. `viewer-components.tsx`의 `Button`은 app-kit 버튼, `Tooltip`은 `title`을 붙이는 `<span>`이다. 확대 창(`MermaidExpandedDialog`)은 주지 않는다.
- [ ] **Step 4:** 블록 도구는 CSS로 숨긴다: `.document-view [data-block-id] > .absolute { display: none; }`. 이유를 한 줄 주석으로 남긴다.
- [ ] **Step 5:** 링크는 바깥 요소의 `onClickCapture`에서 처리한다. 패키지의 `onLinkActivate`는 `./` 링크만 넘기기 때문이다. `#소제목`은 `extractTocEntries`에서 텍스트나 GitHub 방식 slug가 같은 항목을 찾아 `scrollToBlock`으로 간다. 웹 링크는 `open_external`, 나머지는 `resolve_link`로 보낸다. 못 찾으면 상태 막대에 `문서를 찾지 못했습니다: <이름>`을 보인다.
- [ ] **Step 6:** 로컬 이미지는 렌더 뒤 `useLayoutEffect`에서 `src`를 `convertFileSrc(문서 폴더 기준 절대 경로)`로 바꾼다. `react-markdown`이 `asset:` 주소를 지우기 때문이다.
- [ ] **Step 7:** `files-changed`에 현재 문서가 있으면 다시 읽는다. `version`이 같으면 그대로 두고, 다르면 `scrollTop`을 지킨다. 문서가 사라지면 `파일이 없어졌습니다`를 보인다.
- [ ] **Step 8:** `docs/samples/`에 표, 체크리스트, 코드, Mermaid, 이미지, 두 가지 링크를 담은 문서 세 개를 만들고 앱에서 캡처해 확인한다. 잘못된 Mermaid는 원문과 오류가 보여야 한다.
- [ ] **Step 9:** 커밋 `Read documents and follow Markdown and wiki links`.

### Task 5: 파일 관리

**Files:**
- Create: `features/manage-files/*`
- Modify: `domain/mod.rs`, `application/documents.rs`, `infrastructure/mod.rs`, `inbound/mod.rs`, 두 보기 컴포넌트

**Interfaces:**
- Consumes: `Roots::resolve`, `useBrowser()`
- Produces (Rust):
  - `domain::valid_name(name: &str) -> Result<(), String>`: 빈 이름, `/`, `:`, 점으로 시작하는 이름, 255바이트 초과를 거절한다.
  - `documents::rename(roots, path: &Path, name: &str) -> Result<PathBuf, String>`
  - `documents::move_to(roots, from: &Path, to: &Path) -> Result<PathBuf, String>`
  - `documents::create_folder(roots, parent: &Path, name: &str) -> Result<PathBuf, String>`
  - `documents::trash(roots, path: &Path) -> Result<(), String>`
- Produces (명령): `rename_entry`, `move_entry`, `create_folder`, `trash_entry`, `reveal_entry`(`open -R`)

- [ ] **Step 1: 실패하는 테스트**
  - `renaming_never_replaces_another_file`: 두 파일의 내용이 그대로이고 오류에 `이미 있습니다`가 들어간다.
  - `only_the_letter_case_can_change`: `Note.md` → `note.md` 뒤 디렉터리 목록의 이름이 `note.md`다.
  - `a_document_keeps_its_markdown_extension`: `a.md`를 `b`로 바꾸면 `b.md`다.
  - `a_folder_cannot_move_into_itself`
  - `a_registered_directory_cannot_be_renamed_moved_or_trashed`
- [ ] **Step 2:** 구현한다. 이동은 macOS `renamex_np`의 `RENAME_EXCL`로 덮어쓰기를 막고, 같은 inode인 대소문자 변경만 일반 `rename`을 쓴다. 테스트를 통과시킨다.
- [ ] **Step 3:** Enter 또는 F2로 이름을 편집한다. 확장자 앞까지만 선택하고, Esc는 취소하며, 한글 조합 중 Enter는 무시한다.
- [ ] **Step 4:** ⇧⌘N 새 폴더, ⌘⌫ 휴지통, 우클릭 메뉴(이름 변경, 새 폴더, Finder에서 보기, 휴지통으로 보내기)를 넣는다. 메뉴는 Tauri의 네이티브 `Menu.popup`을 쓴다.
- [ ] **Step 5:** 행을 폴더, 열, 사이드바 디렉터리로 끌어 옮긴다. HTML5 드래그를 쓰므로 창 설정에 `"dragDropEnabled": false`를 넣는다. 선택과 열린 문서는 새 경로를 따라간다.
- [ ] **Step 6:** 임시 디렉터리에서 다섯 동작을 앱으로 확인한다. 휴지통에 들어간 파일은 확인 뒤 되돌린다.
- [ ] **Step 7:** 커밋 `Rename, move, create and trash from the file area`.

### Task 6: MCP 서버, 변경 기록, 스킬

**Files:**
- Create: `application/changes.rs`, `inbound/mcp.rs`, `plugins/fluffy-docs/*`, `.mcp.json`, `.claude-plugin/marketplace.json`, `.agents/plugins/marketplace.json`, `.agents/skills/fluffy-docs`와 `.claude/skills/fluffy-docs`(심볼릭 링크)
- Modify: `application/documents.rs`, `main.rs`, `tauri.conf.json`(스킬을 resource로 포함), `library-page.tsx`

**Interfaces:**
- Consumes: Task 2~5의 `Roots`, `documents::*`
- Produces (Rust):
  - `documents::write(roots, path: &Path, text: &str, expected: Option<&str>) -> Result<Document, String>`: `None`이면 새 문서만 만든다.
  - `documents::edit(roots, path: &Path, old: &str, new: &str, expected: &str) -> Result<Document, String>`: `old`가 정확히 한 번 나와야 한다.
  - `Changes::load(dir: PathBuf) -> Changes`
  - `Changes::list(&self, root: &Path) -> Vec<Change>`; `Change { id: String, path: String, moved_from: Option<String>, kind: ChangeKind }`; `ChangeKind`는 `created | modified | moved | trashed`
  - `Changes::sides(&self, id: &str) -> Result<Sides, String>`; `Sides { before: Option<String>, after: Option<String> }`
  - `Changes::revert(&self, id: &str, force: bool) -> Result<Reverted, String>`; `Reverted`는 `done | changed_since`
  - `Changes::accept(&self, id: &str) -> Result<(), String>`
  - `Changes::follow(&self, from: &Path, to: &Path) -> Result<(), String>`: 앱에서 파일이나 상위 폴더를 옮기면 기록의 경로도 바꾼다. Task 5의 `rename_entry`, `move_entry`가 부른다.
- Produces (명령·이벤트): `mcp_url`, `report_context(root, document)`, `list_changes`, `change_sides`, `revert_change`, `accept_change`; 이벤트 `open-document` `{ path }`, `changes-changed`
- Produces (MCP): 스펙 표의 도구 8개. 인자는 camelCase, 버전 인자는 `expectedVersion`이다.

- [ ] **Step 1: 실패하는 변경 기록 테스트**
  - `several_edits_revert_to_the_text_before_the_first`
  - `reverting_a_created_document_moves_it_to_the_trash`
  - `an_edited_and_moved_document_returns_to_its_old_path_and_text`
  - `a_trashed_document_is_restored`
  - `a_document_changed_since_is_not_reverted_without_force`: `changed_since`를 돌려주고 파일은 그대로다.
  - `pending_changes_survive_a_restart`
  - `a_pending_change_follows_a_renamed_parent_folder`: 옮긴 뒤 되돌리면 새 위치의 파일이 원래 내용이 된다.
  - `the_before_copy_is_saved_first`: 보관본을 쓸 수 없으면 문서도 바뀌지 않는다.
- [ ] **Step 2:** `Changes`를 구현한다. `app_data_dir/changes/<id>.json`에 `before`, 마지막으로 쓴 버전, 경로를 담는다. 순서는 보관본 저장, 문서 쓰기, 마지막 버전 갱신이다. 테스트를 통과시킨다.
- [ ] **Step 3: 실패하는 쓰기 테스트:** `a_stale_version_is_refused`, `an_ambiguous_edit_is_refused`, `creating_over_an_existing_document_is_refused`. 구현하고 통과시킨다.
- [ ] **Step 4:** `mcp.rs`: mind의 `start`에서 루프백 검사, `enforce_origin_validation`, 허용 호스트를 옮긴다. 도구는 `documents`와 `Changes`를 부르기만 한다. `open_document`는 등록 디렉터리를 활성화하고 파일을 보여준 뒤 창을 앞으로 가져온다.
- [ ] **Step 5:** `SKILL.md`에 쓴다: 시작할 때 `get_context` 호출, 마크다운 변경은 반드시 이 MCP 도구로 하기, 읽은 `version`을 다음 수정에 넘기기, 거절되면 다시 읽기, 이동 뒤 깨진 링크 찾아 고치기, 마지막에 바꾼 문서 알리기.
- [ ] **Step 6:** 개발 앱을 띄우고 `curl`로 `initialize`, `tools/list`, `write_document`, `edit_document`를 호출한다. 기대: 도구 8개, 파일 생성과 수정 확인. `Origin: https://example.com`을 붙인 요청은 403이다.
- [ ] **Step 7:** 커밋 `Serve documents over MCP and keep the text before each change`.

### Task 7: ACP 대화와 변경 확인

**Files:**
- Create: `inbound/agent.rs`, `features/agent-chat/index.ts`, `pages/library/ui/{agent-bar,agent-chat,agent-models}.tsx`, `features/review-changes/*`
- Modify: `main.rs`, `infrastructure/mod.rs`, `settings-dialog.tsx`, `library-page.tsx`, `library-page.css`, 두 보기 컴포넌트

**Interfaces:**
- Consumes: Task 6의 명령, `useAgent`, `threadRows`, `readMessage`, `Mention`(`@yoophi/workbench-agent-chat`)
- Produces (TS): `useDirectoryAgent(root: string): Agent`, `useChanges(root: string): { changes: Change[]; revert(id: string): Promise<void>; accept(id: string): Promise<void> }`

- [ ] **Step 1:** mind의 `agent.rs`와 `server_executable`을 옮기고 개발 출처를 `http://localhost:1428`로 바꾼다. 창이 닫히면 `retire`, 앱이 끝나면 `shutdown`을 부른다.
- [ ] **Step 2:** `useDirectoryAgent`: `sessionKey`와 `cwd`는 디렉터리 경로, `mcp.name`은 `fluffy-docs`, `storagePrefix`는 `fluffy-docs`다. `intro`는 `[fluffy-docs]`로 시작하는 한 줄로 디렉터리와 "마크다운은 fluffy-docs MCP 도구로 고친다"를 알린다.
- [ ] **Step 3:** mind의 대화 화면 세 파일을 옮긴다. 첨부는 `{ kind: "doc", id: encodeURIComponent(상대 경로), title: 파일 이름 }`이다. 첨부 id에는 공백을 쓸 수 없기 때문이다. 안내에 디코딩 방법을 적는다. 답변은 `react-markdown`으로 그린다. 설정에 `모델` 구역을 더한다.
- [ ] **Step 4:** 한 창에서 디렉터리 두 개의 대화를 번갈아 진행한다. 기대: 한쪽이 응답 중일 때 전환해도 응답이 이어진다. 서버가 이를 막으면 멈추고 사용자에게 알린다.
- [ ] **Step 5:** 상태 막대에 `변경 N`을 두고 누르면 `changes-dialog.tsx`를 연다. 왼쪽은 파일 목록, 오른쪽은 줄 단위 차이다. 차이는 `diff` 패키지의 `diffLines`로 계산하고 추가와 삭제를 색과 `+`/`-`로 함께 표시한다. `되돌리기`, `확인`, `모두 확인`이 있다.
- [ ] **Step 6:** `changed_since`이면 `agent가 고친 뒤 다시 바뀐 파일입니다. 되돌리면 그 변경도 사라집니다.`를 네이티브 창으로 묻는다. 파일 영역에서는 바뀐 파일 이름 옆에 점과 `aria-label="agent가 변경함"`을 붙인다.
- [ ] **Step 7:** 실제 agent로 확인한다: "이 문서 제목을 바꿔줘" → 승인 창 없이 파일과 화면이 바뀜 → 변경 목록에서 차이 확인 → 되돌리기 → 원래 내용. 앱을 재시작해 대화가 이어지는지도 본다.
- [ ] **Step 8:** 커밋 `Chat with an agent per directory and review its changes`.

### Task 8: 배포 앱과 문서

**Files:**
- Modify: `README.md`, `AGENTS.md`

- [ ] **Step 1:** README에 실행, 조작, 연결 문법, MCP 등록(Claude Code와 Codex), 변경 추적의 한계, 버전 정책, macOS 설치를 적는다.
- [ ] **Step 2:** `pnpm check-types && pnpm test && pnpm build`, `cargo fmt --check`, `cargo gc clippy -- -D warnings`. 기대: 모두 종료 코드 0.
- [ ] **Step 3:** `pnpm release:mac`으로 만든 앱을 실행해 `7443` 포트, 문서 열기, 로컬 이미지, Mermaid를 확인한다. 배포 CSP에서만 드러나는 문제를 보기 위해서다. `/Applications` 설치는 사용자가 정한다.
- [ ] **Step 4:** 커밋 `Document fluffy-docs 2026.12.0`.
