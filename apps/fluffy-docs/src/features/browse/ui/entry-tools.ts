import type { HTMLAttributes, ReactNode } from "react";
import type { Entry } from "../../../entities/folder";

/** What can be done with the entries a view shows. The page brings it in. */
export type EntryTools = {
  name: (entry: Entry) => ReactNode;
  entry: (entry: Entry) => HTMLAttributes<HTMLElement>;
  folder: (path: string) => HTMLAttributes<HTMLElement>;
};
