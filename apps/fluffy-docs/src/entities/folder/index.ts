import { invoke } from "@tauri-apps/api/core";
import type { Entry } from "./model/rows";

export * from "./model/rows";
export const listFolder = (path: string) => invoke<Entry[]>("list_folder", { path });
export const renameEntry = (path: string, name: string) => invoke<string>("rename_entry", { path, name });
/** `to` is the full new path. An existing file is never replaced. */
export const moveEntry = (from: string, to: string) => invoke<string>("move_entry", { from, to });
export const createFolder = (parent: string, name: string) => invoke<string>("create_folder", { parent, name });
export const trashEntry = (path: string) => invoke<void>("trash_entry", { path });
/** Writes a gitignore pattern to `.fluffydocsignore` of the registered directory, or takes it back. */
export const hideEntry = (path: string, hide: boolean) => invoke<void>("hide_entry", { path, hide });
export const revealEntry = (path: string) => invoke<void>("reveal_entry", { path });
