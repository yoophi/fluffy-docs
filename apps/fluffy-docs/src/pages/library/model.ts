import { useEffect, useState } from "react";
import { addRoots, listRoots, removeRoot, type Root } from "../../entities/root";

const ACTIVE = "fluffy-docs.active-root";

/** The registered directories and the one on screen. */
export function useRoots(report: (error: unknown) => void) {
  const [roots, setRoots] = useState<Root[] | null>(null);
  const [chosen, setChosen] = useState(() => localStorage.getItem(ACTIVE));
  const active = roots?.find(root => root.path === chosen && root.available) ?? roots?.find(root => root.available) ?? null;

  // Again whenever the window comes to the front: a disk may have been plugged in or taken out.
  useEffect(() => {
    const load = () => void listRoots().then(setRoots, report);
    load();
    window.addEventListener("focus", load);
    return () => window.removeEventListener("focus", load);
  }, []);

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

const readingKey = "fluffy-docs.reading";

function storedReading() {
  try {
    const { wide, toc } = JSON.parse(localStorage.getItem(readingKey) ?? "{}");
    return { wide: wide === true, toc: toc === true };
  } catch {
    return { wide: false, toc: false };
  }
}

/** How documents are shown, the same in every directory. */
export function useReading() {
  const [reading, setReading] = useState(storedReading);
  useEffect(() => localStorage.setItem(readingKey, JSON.stringify(reading)), [reading]);
  return { ...reading, toggle: (name: "wide" | "toc") => setReading(current => ({ ...current, [name]: !current[name] })) };
}

export type Reading = ReturnType<typeof useReading>;
