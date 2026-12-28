# AGENTS.md

<!-- td-agent-instructions:start -->
<!-- td-agent-instructions:version=3 -->

## Working with td

td keeps task context durable across sessions. In a new context, run `td usage --new-session -q` to see current work.

Use your judgment about how much tracking a task needs. For substantive work: `td start <id>`, record progress with `td log`, hand off with `td handoff <id>`, then `td review <id>`.

Closing needs a review. Say who did it (default trusted mode; delegated/strict allow only the first):

- independent session: `td approve <id> --reason "..."`
- a sub-agent: `td approve <id> --reviewed-by "<who>"`
- you: `td approve <id> --self-review --reason "..."`

Prefer a reviewer with its own `TD_CONTEXT_ID`; never name one who did not review.

Run `td usage` or `td <command> --help`.

<!-- td-agent-instructions:end -->

- Run Cargo through cargo gc: `cargo gc build`, `cargo gc test`, `cargo gc clippy`, and so on.
- Ports: Vite 1428, MCP 7443 in the built app and 7444 in `pnpm dev`. The agent chat works only in a built app; the Workbench server refuses `http://localhost:1428`.
- Leave `vendor/agentic-workspace` unchanged. It is a submodule shared with the other fluffy apps.
- Every file command goes through `Roots::resolve`. Changes made for an agent go through `application/changes.rs`, which keeps the text from before.
