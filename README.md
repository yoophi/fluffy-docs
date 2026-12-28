# fluffy-docs

로컬 디렉터리의 마크다운 문서를 훑어보고 읽으면서 agent에게 수정과 정리를 맡기는 macOS 앱입니다.

## 실행

Node.js 22.12+, pnpm 9.10, Rust, [cargo-gc](https://github.com/leostera/cargo-gc)와 Tauri 빌드 환경이 필요합니다.

```sh
git submodule update --init
pnpm install --frozen-lockfile
pnpm dev
```
