import { invoke } from "@tauri-apps/api/core";
import type { Entry } from "./model/rows";

export * from "./model/rows";
export const listFolder = (path: string) => invoke<Entry[]>("list_folder", { path });
