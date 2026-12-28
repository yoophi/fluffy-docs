/** The open documents of one directory. The next document takes the place of the `preview`. */
export type Tabs = { paths: readonly string[]; active: string | null; preview: string | null };

export const noTabs: Tabs = { paths: [], active: null, preview: null };

export function openTab(tabs: Tabs, path: string): Tabs {
  if (tabs.paths.includes(path)) return { ...tabs, active: path };
  const paths = tabs.preview ? tabs.paths.map(item => item === tabs.preview ? path : item) : [...tabs.paths, path];
  return { paths, active: path, preview: path };
}

export const keepTab = (tabs: Tabs, path: string): Tabs => tabs.preview === path ? { ...tabs, preview: null } : tabs;

export function closeTab({ paths, active, preview }: Tabs, path: string): Tabs {
  const left = paths.filter(item => item !== path);
  return {
    paths: left,
    active: active === path ? left[Math.min(paths.indexOf(path), left.length - 1)] ?? null : active,
    preview: preview === path ? null : preview,
  };
}

/** Puts a tab where another one is now; that one makes room on the side the tab came from. */
export function placeTab(tabs: Tabs, path: string, target: string): Tabs {
  const { paths } = tabs;
  if (!paths.includes(path) || !paths.includes(target)) return tabs;
  const others = paths.filter(item => item !== path), at = paths.indexOf(target);
  return { ...tabs, paths: [...others.slice(0, at), path, ...others.slice(at)] };
}

/** `moved` tells where a file is now, or null when it left this directory. */
export function moveTabs(tabs: Tabs, moved: (path: string) => string | null): Tabs {
  const { paths, active, preview } = tabs.paths.filter(path => moved(path) === null).reduce(closeTab, tabs);
  return { paths: [...new Set(paths.map(path => moved(path)!))], active: active && moved(active), preview: preview && moved(preview) };
}
