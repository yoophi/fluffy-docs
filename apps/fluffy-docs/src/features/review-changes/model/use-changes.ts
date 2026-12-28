import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";

export type Change = { id: string; path: string; movedFrom: string | null; kind: "created" | "modified" | "moved" | "trashed" };
export type Sides = { before: string | null; after: string | null };

export const changeSides = (id: string) => invoke<Sides>("change_sides", { id });

/** What agents changed in a directory and the user has not reviewed yet. */
export function useChanges(root: string, report: (message: string) => void) {
  const [changes, setChanges] = useState<Change[]>([]);

  useEffect(() => {
    const load = () => invoke<Change[]>("list_changes", { root }).then(setChanges, error => report(String(error)));
    void load();
    const stop = listen("changes-changed", load);
    return () => { void stop.then(off => off()); };
  }, [root]);

  const run = (command: string, id: string) => invoke(command, { id }).then(() => report(""), error => report(String(error)));
  return {
    changes,
    /** Asks first when someone else changed the document as well. */
    revert: (id: string) => run("revert_change", id),
    accept: (id: string) => run("accept_change", id),
  };
}

export type ChangesModel = ReturnType<typeof useChanges>;
