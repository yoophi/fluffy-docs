---
name: fluffy-docs
description: Read, write, reorganize and link the local Markdown and HTML documents the user browses in the fluffy-docs app. Use when the fluffy-docs MCP server is connected and the user asks about the document on screen, or asks to edit, create, rename, move, split, merge or tidy up documents in a registered directory.
---

# fluffy-docs

fluffy-docs shows the Markdown and HTML files of the directories the user registered. The user reads there while you make the changes. Everything you change with these tools appears in the app at once, and the user can compare it with the text from before and undo it.

## Start

Call `get_context`. It returns the registered `directories`, the `activeDirectory` and the `openDocument`. "This document" means `openDocument`; "here" means `activeDirectory`. All paths are absolute. Only files ending in `.md`, `.markdown`, `.html` or `.htm` inside a registered directory can be read or changed. Write Markdown unless the user asks for HTML.

A message from the app may start with lines like `@block#<path>:<first line>-<last line> "<text>"`. These are the blocks the user selected in that document; the path is URL-encoded and relative to the directory. "This" or "here" means these blocks. Change only them unless the user asks for more. The text is a JSON string holding the Markdown source. If the lines have moved, find the block by its text.

To find documents, list and search the directories with your own read-only tools. Skip names starting with a dot and `node_modules`; the app does not show them.

## Change documents

**Change these files in a registered directory only with the tools below.** Your own editing tools, `sed`, `mv` or `rm` would also work, but the user could not see or undo what they did.

| To | Call |
| --- | --- |
| Change a passage | `edit_document` with `path`, `oldText`, `newText`, `expectedVersion` |
| Replace the whole text | `write_document` with `path`, `text`, `expectedVersion` |
| Create a document | `write_document` with `path` and `text`, without `expectedVersion` |
| Rename or move | `move_document` with `path`, `newPath`, `expectedVersion` |
| Delete | `trash_document` with `path`, `expectedVersion` |

1. Call `read_document` first and pass its `version` as `expectedVersion`. Each change returns the version for the next one.
2. `oldText` has to occur exactly once. If it does not, include more of the text around it.
3. If a change is refused because the document changed, read it again. Someone else edited it: keep their edit and apply yours to the new text. Never repeat the old text over it.
4. Prefer `edit_document` over `write_document`, so that the comparison shows only what you meant to change. Keep the front matter, line breaks and style of the document.
5. Move and delete documents only when the user asked for it.

Missing folders are created by `write_document` and `move_document`. Existing files are never replaced.

## Links

Documents link to each other with Markdown links, `[text](folder/note.md#heading)`, and with wikilinks, `[[note]]`, `[[folder/note|text]]`, `[[note#heading]]`. A Markdown link is relative to its document. A wikilink finds the nearest document with that name in the same directory. Use the style the document already uses.

For a Markdown document `read_document` lists the `links` to other documents; look for the links of an HTML document in its text. A link whose `path` is null is broken.

After moving or renaming a document, repair its links:

1. Search the directory for the old name to find documents that link to it, and edit those links. A wikilink by name alone still works after a move, but not after a rename.
2. Read the moved document and correct its own relative links.

## Diagrams

The app draws fenced `mermaid` blocks. Use them for diagrams instead of ASCII art.

HTML documents run their own inline scripts, but the app blocks everything they load from elsewhere except Google Fonts. Put styles, scripts and images into the file itself. Relative links to other documents work.

## Finish

Call `open_document` when the user asked to see a document, or when you made a new one for them. It brings the window to the front, so do not call it for every edit. Then say in the user's language which documents you changed, created, moved or trashed.
