import { invoke } from "@tauri-apps/api/core";

export type Root = { path: string; name: string; available: boolean };

export const listRoots = () => invoke<Root[]>("list_roots");
/** Opens the folder picker; cancelling returns the list unchanged. */
export const addRoots = () => invoke<Root[]>("add_roots");
export const removeRoot = (path: string) => invoke<Root[]>("remove_root", { path });
