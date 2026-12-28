import { useEffect, useState } from "react";
import { addRoots, listRoots, removeRoot, type Root } from "../../entities/root";

const ACTIVE = "fluffy-docs.active-root";

/** The registered directories and the one on screen. */
export function useRoots(report: (error: unknown) => void) {
  const [roots, setRoots] = useState<Root[] | null>(null);
  const [chosen, setChosen] = useState(() => localStorage.getItem(ACTIVE));
  const active = roots?.find(root => root.path === chosen && root.available) ?? roots?.find(root => root.available) ?? null;

  useEffect(() => { listRoots().then(setRoots, report); }, []);

  function activate(path: string) {
    localStorage.setItem(ACTIVE, path);
    setChosen(path);
  }

  async function add() {
    try {
      const next = await addRoots();
      const added = next.find(root => !roots?.some(old => old.path === root.path));
      setRoots(next);
      if (added) activate(added.path);
    } catch (error) { report(error); }
  }

  const remove = (path: string) => removeRoot(path).then(setRoots, report);
  return { roots, active, activate, add, remove };
}

export type RootsModel = ReturnType<typeof useRoots>;
