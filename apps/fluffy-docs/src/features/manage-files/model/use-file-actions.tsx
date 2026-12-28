import { Menu } from "@tauri-apps/api/menu";
import { useState, type HTMLAttributes, type KeyboardEvent, type MouseEvent } from "react";
import { createFolder, hideEntry, listFolder, moveEntry, nameOf, parentOf, renameEntry, revealEntry, trashEntry, type Entry } from "../../../entities/folder";
import { NameField } from "../ui/name-field";
import { dragSource, dropTarget } from "./drag";

type Place = {
  selected: Entry | null;
  select: (entry: Entry | null) => void;
  reveal: (path: string) => Promise<void>;
  follow: (from: string, to: string | null) => Promise<void>;
  refresh: () => Promise<void>;
};

/** Renaming, moving, creating, hiding and trashing in the file area, by keyboard, menu and drag. */
export function useFileActions({ selected, select, reveal, follow, refresh }: Place, report: (message: string) => void) {
  const [renaming, setRenaming] = useState<string | null>(null);

  async function run(action: () => Promise<void>) {
    report("");
    try { await action(); } catch (error) { report(String(error)); }
  }

  function rename(entry: Entry, name: string | null) {
    setRenaming(null);
    if (name && name !== entry.name) void run(async () => follow(entry.path, await renameEntry(entry.path, name)));
  }

  function move(from: string, folder: string) {
    if (from === folder || parentOf(from) === folder) return;
    void run(async () => follow(from, await moveEntry(from, `${folder}/${nameOf(from)}`)));
  }

  const addFolder = (parent: string) => void run(async () => {
    const taken = new Set((await listFolder(parent)).map(entry => entry.name.normalize("NFC")));
    let name = "새 폴더";
    for (let count = 2; taken.has(name); count++) name = `새 폴더 ${count}`;
    const path = await createFolder(parent, name);
    await reveal(path);
    setRenaming(path);
  });

  const trash = (path: string) => void run(async () => { await trashEntry(path); await follow(path, null); });

  const hide = (path: string, hidden: boolean) => void run(async () => { await hideEntry(path, hidden); await refresh(); });

  function openMenu(event: MouseEvent, folder: string, entry?: Entry) {
    event.preventDefault();
    event.stopPropagation();
    if (entry) select(entry);
    void run(async () => {
      const menu = await Menu.new({
        items: [
          ...(entry ? [{ text: "이름 변경", action: () => setRenaming(entry.path) }] : []),
          { text: "새 폴더", action: () => addFolder(folder) },
          { text: "Finder에서 보기", action: () => void run(() => revealEntry(entry?.path ?? folder)) },
          ...(entry ? [{ text: entry.hidden ? "숨기기 취소" : "숨기기", action: () => hide(entry.path, !entry.hidden) }] : []),
          ...(entry ? [{ item: "Separator" as const }, { text: "휴지통으로 보내기", action: () => trash(entry.path) }] : []),
        ],
      });
      await menu.popup();
    });
  }

  function onKeyDown(event: KeyboardEvent) {
    if (!selected || renaming || event.target instanceof HTMLButtonElement) return;
    if (event.metaKey && event.key === "Backspace") trash(selected.path);
    else if ((event.key === "Enter" || event.key === "F2") && !event.metaKey && !event.nativeEvent.isComposing) setRenaming(selected.path);
    else return;
    event.preventDefault();
  }

  const folder = (path: string): HTMLAttributes<HTMLElement> => ({
    ...dropTarget(from => move(from, path)),
    onContextMenu: event => openMenu(event, path),
  });

  const entry = (item: Entry): HTMLAttributes<HTMLElement> => ({
    ...(renaming === item.path ? {} : dragSource(item.path)),
    // A drop on a file goes to the folder around it.
    ...(item.isDir ? dropTarget(from => move(from, item.path)) : {}),
    onContextMenu: event => openMenu(event, item.isDir ? item.path : parentOf(item.path), item),
  });

  const name = (item: Entry) => renaming === item.path
    ? <NameField entry={item} done={value => rename(item, value)} />
    : <span title={item.name}>{item.name}</span>;

  return { addFolder, onKeyDown, folder, entry, name };
}
