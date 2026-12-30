# fluffy-docs

로컬 디렉터리의 마크다운과 HTML 문서를 훑어보고 읽으면서 agent에게 수정과 정리를 맡기는 macOS 앱입니다.

## 실행

Node.js 22.12+, pnpm 9.10, Rust, [cargo-gc](https://github.com/leostera/cargo-gc)와 Tauri 빌드 환경이 필요합니다.

```sh
git submodule update --init
pnpm install --frozen-lockfile
pnpm dev
```

개발 앱에서는 agent와 대화할 수 없습니다. Agentic Workbench 서버가 허용하는 화면 주소에 `http://localhost:1428`이 없기 때문입니다. 대화까지 확인하려면 앱으로 묶어 실행합니다.

```sh
pnpm --filter @yoophi/fluffy-docs exec tauri build --debug --bundles app --runner cargo-gc
open target/debug/bundle/macos/fluffy-docs.app
```

## 둘러보기

설정(`⌘,`)에서 디렉터리를 등록합니다. 폴더 선택창에서 여러 개를 한 번에 고를 수 있고, 등록한 디렉터리는 왼쪽에 나열됩니다. 목록에서 빼도 파일은 지우지 않습니다.

파일 영역에는 폴더와 마크다운(`.md`, `.markdown`), HTML(`.html`, `.htm`) 문서만 나옵니다. 점으로 시작하는 이름과 `node_modules`는 보이지 않습니다.

| 하려는 일 | 방법 |
| --- | --- |
| 목록으로 보기, 열로 보기 | `⌘1`, `⌘2` 또는 파일 영역 위 버튼 |
| 이동, 폴더 펼치기와 접기 | 화살표 키 |
| 정렬 | 목록 보기에서 이름·수정일·크기 머리글 누르기 |
| 수정일과 크기 보이기, 숨기기 | 열 보기에서 파일 영역 위 `ⓘ` 버튼 |
| 열 너비 조정 | 열 사이 선 드래그, 더블클릭하면 처음 너비로 |
| 이름 변경 | `Enter` 또는 `F2` |
| 새 폴더 | `⇧⌘N` |
| 옮기기 | 폴더나 왼쪽 디렉터리로 드래그 |
| 휴지통으로 보내기 | `⌘⌫` |
| 폴더나 파일 숨기기 | 우클릭해 `숨기기` |
| 숨긴 항목 다시 보기 | 파일 영역 위 눈 버튼을 켜고 우클릭해 `숨기기 취소` |

파일을 우클릭해도 같은 일을 할 수 있고, Finder에서 보기도 그 메뉴에 있습니다. 같은 이름의 파일이 있으면 덮어쓰지 않고 멈춥니다. 다른 디스크로는 옮길 수 없습니다.

숨긴 항목은 등록한 디렉터리의 `.fluffydocsignore`에 `.gitignore`와 같은 규칙으로 저장됩니다. 직접 고쳐도 화면에 바로 반영됩니다.

```gitignore
/archive/
*.draft.md
!/plan.draft.md
```

다른 패턴 때문에 숨겨진 항목에서 `숨기기 취소`를 고르면 그 항목만 예외로 두는 `!` 줄이 붙습니다. 하위 폴더에 따로 둔 `.fluffydocsignore`는 읽지 않습니다. 숨기기는 파일 영역에만 적용되며 링크와 agent는 숨긴 문서도 계속 찾습니다.

문서는 4MiB 이하의 UTF-8 파일만 엽니다. 다른 앱에서 파일을 고치면 읽던 위치를 지킨 채 화면만 바뀝니다. 앱 안에 직접 편집기는 없습니다.

## 문서 연결과 차트

| 쓰는 법 | 여는 문서 |
| --- | --- |
| `[회의록](하위/회의록.md)` | 지금 문서를 기준으로 한 상대 경로 |
| `[결정](하위/회의록.md#결정-사항)` | 문서의 해당 소제목 |
| `[[회의록]]` | 같은 디렉터리에서 이름이 같은 가장 가까운 문서 |
| `[[하위/회의록\|표시 이름]]` | 경로로 찾고 다른 이름으로 표시 |
| `[[회의록#결정 사항]]` | 찾은 문서의 해당 소제목 |

상대 경로에 문서가 없으면 디렉터리 전체에서 파일 이름으로 다시 찾습니다. 문서 이름을 바꾸거나 옮겨도 그 문서를 가리키던 링크는 자동으로 고치지 않으니 agent에게 맡기세요. 웹 링크는 기본 브라우저에서 열립니다.

문서는 탭으로 열립니다. 파일을 한 번 클릭하면 제목이 기울어진 임시 탭에 나오고, 다음에 클릭한 문서가 그 자리에 들어갑니다. 계속 열어 두려면 파일이나 탭을 더블클릭하세요.

| 하려는 일 | 방법 |
| --- | --- |
| 다음 탭, 이전 탭 | `⌃Tab`, `⌃⇧Tab` |
| 탭 닫기 | `⌘W`, 탭의 `×` 또는 가운데 버튼 클릭 |
| 다른 탭 모두 닫기, 우측 탭 닫기 | 탭을 우클릭 |
| 탭 순서 바꾸기 | 탭 드래그 |
| 고정 너비와 전체 너비 바꾸기 | 문서 위 `↔` 버튼 |
| 목차 보이기, 숨기기 | 문서 위 목차 버튼 |

고정 너비는 최대 780px입니다. 목차에는 3단계 제목까지 나옵니다. 앱을 다시 켜면 탭은 비어 있고 나머지 보기 설정은 남습니다.

` ```mermaid ` 코드 블록은 차트로 그립니다. 차트는 본문 너비에 맞춰 전체가 보이고, 클릭하면 창 크기로 열려 확대해 볼 수 있습니다. [docs/samples](docs/samples)를 등록하면 지원하는 요소를 한 번에 볼 수 있습니다.

인터넷에 있는 이미지는 불러오지 않고 대체 텍스트만 보여 줍니다. 이미지 주소로 문서 내용이나 읽은 사실이 새어 나가는 것을 막기 위해서입니다. agent 답변에 든 이미지는 모두 링크로 바뀝니다.

## HTML 문서

Archify와 diagram-design으로 만든 다이어그램처럼 파일 하나로 된 HTML을 앱 안에서 봅니다. 어디서 받은 파일인지 알 수 없으므로 문서마다 따로 격리해 표시합니다.

| 허용 | 차단 |
| --- | --- |
| 문서에 직접 적힌 스크립트와 스타일 | 외부 스크립트, 이미지, 스타일시트와 `iframe` |
| 문서에 포함된 이미지와 글꼴(`data:`, `blob:`) | 서버와의 통신(로컬 서버 포함) |
| Google Fonts 글꼴 | 앱 기능, 다른 파일, 저장소와 쿠키 접근 |
| 등록한 디렉터리 안의 문서로 가는 상대 링크 | 외부 링크, 새 창, 폼 전송, 파일 내려받기 |

외부 링크를 누르면 열지 않고 주소만 상태 표시줄에 보여 줍니다. Archify의 내보내기 버튼은 파일을 내려받는 방식이라 앱 안에서는 동작하지 않으니 브라우저에서 여세요. 옆에 있는 이미지나 CSS 파일을 불러오는 HTML은 그 부분이 빠진 채 보입니다. 파일이 바뀌면 처음부터 다시 불러옵니다. 블록 선택과 목차는 마크다운에서만 쓸 수 있습니다.

## agent와 대화

문서 오른쪽 아래 입력창에서 문서에 대해 묻거나 수정을 맡깁니다. `Enter`로 보내고 `⇧Enter`로 줄을 바꿉니다. 보고 있는 문서는 메시지에 첨부됩니다.

문서의 일부만 맡기려면 블록을 선택합니다. 제목, 문단, 목록 항목, 코드, 표, 차트가 각각 한 블록이고, 마우스를 올리면 그 블록만 배경과 왼쪽 선으로 표시됩니다. 블록을 클릭하면 입력창에 첨부되니 바로 메시지를 쓰면 됩니다. 차트는 클릭하면 크게 열리므로 `⌘`를 누른 채 클릭해 선택합니다. `⌘`를 누른 채 클릭하면 여러 블록을 더하거나 뺄 수 있습니다. 선택은 `Esc`를 누르거나 빈 곳을 클릭하면 풀리고, 메시지를 보낸 뒤에도 풀립니다. 키보드로는 `↑` `↓`로 블록을 옮겨 다니고 `Space`로 선택한 뒤 `Enter`로 입력창에 갑니다.

- 대화는 디렉터리마다 하나이며, 앱을 다시 켜면 이어집니다. 이어 가지 못했을 때는 새 대화로 시작했다고 알립니다.
- 모델은 설정의 `모델`에서 고릅니다. 모델을 바꾸면 새 대화가 시작됩니다.
- fluffy-docs 도구는 묻지 않고 실행합니다. agent가 다른 도구를 쓰려고 권한을 요청하면 대화에 버튼이 나옵니다.

agent는 [Agentic Workbench](https://github.com/yoophi/agentic-workspace) 서버가 실행합니다. `AW_WORKBENCH_SERVER_PATH`, 앱 실행 파일 옆, `vendor/agentic-workspace/target`, `/Applications/Agentic Workbench.app` 순서로 서버를 찾습니다.

2026년 12월 9일 이전에 만든 Agentic Workbench는 앱을 꺼도 Codex 프로세스를 남깁니다. 남은 프로세스가 대화를 잡고 있어 다시 켰을 때 이어지지 않으니 Agentic Workbench를 업데이트하세요.

서버는 등록한 디렉터리에 `.acp-raw-events/` 폴더를 만들어 대화 원본을 기록합니다. 여기에는 agent 계정의 이메일도 들어갑니다. 앱이 이 폴더에 `.gitignore`를 넣어 두므로 Git에는 올라가지 않지만, iCloud 같은 동기화는 막지 못합니다. 그런 디렉터리에서는 폴더를 가끔 지우세요.

## 변경 확인과 되돌리기

agent가 고친 내용은 파일에 바로 반영됩니다. 앱은 고치기 전 내용을 보관하고, 바뀐 파일에 점을 찍습니다. 아래쪽 `변경`을 누르면 파일별 차이를 보고 `되돌리기`나 `확인`을 고를 수 있습니다. 확인하면 보관한 내용은 지워집니다. agent가 고친 파일을 그 뒤에 직접 또 고쳤다면 되돌리기 전에 한 번 더 묻고, 고친 내용은 휴지통에 남깁니다.

이 기록은 fluffy-docs의 MCP 도구로 바꾼 파일에만 남습니다. agent가 자체 편집 도구나 셸로 고친 파일은 목록에 나오지 않고 되돌릴 수도 없습니다.

## MCP와 스킬

앱이 켜져 있는 동안 Claude Code나 Codex에서도 같은 도구를 쓸 수 있습니다. 배포 앱은 `http://127.0.0.1:7443/mcp`, 개발 앱은 `http://127.0.0.1:7444/mcp`를 엽니다. 포트를 바꾸려면 `FLUFFY_DOCS_MCP_ADDR=127.0.0.1:7450`처럼 루프백 주소를 지정해 실행합니다.

저장소 루트에서 플러그인을 설치하면 스킬과 배포 앱의 MCP 설정이 함께 들어갑니다.

```sh
claude plugin marketplace add .
claude plugin install fluffy-docs@fluffy-docs --scope user
```

```sh
codex plugin marketplace add .
codex plugin add fluffy-docs@fluffy-docs
```

MCP만 등록할 수도 있습니다.

```sh
claude mcp add --scope user --transport http fluffy-docs http://127.0.0.1:7443/mcp
codex mcp add fluffy-docs --url http://127.0.0.1:7443/mcp
```

새 agent 세션에서 `get_instructions`를 호출해 연결을 확인합니다. 도구 사용법은 [SKILL.md](plugins/fluffy-docs/skills/fluffy-docs/SKILL.md)에 있으며, 앱과 플러그인이 이 파일을 함께 씁니다. 저장소의 `.mcp.json`은 개발 앱에 연결합니다.

## 버전과 설치

버전은 CalVer `YYYY.M.PATCH`입니다. 매월 첫 릴리스의 PATCH는 0이고, 같은 달에 다시 낼 때마다 1씩 올립니다. 앱의 `package.json`, `Cargo.toml`, `tauri.conf.json`과 두 `plugin.json`에 같은 버전을 적고 `Cargo.lock`을 갱신합니다.

업데이트할 때는 앱을 끄고 기존 `/Applications/fluffy-docs.app`을 휴지통으로 옮긴 뒤 설치합니다.

```sh
pnpm release:mac
ditto target/release/bundle/macos/fluffy-docs.app /Applications/fluffy-docs.app
open /Applications/fluffy-docs.app
```

## 검증

```sh
pnpm check-types
pnpm test
pnpm build
cargo gc clippy -- -D warnings
```

[설계](docs/superpowers/specs/2026-12-28-fluffy-docs-design.md)와 [구현 계획](docs/superpowers/plans/2026-12-28-fluffy-docs.md)
