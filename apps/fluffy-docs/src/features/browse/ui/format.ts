const date = new Intl.DateTimeFormat("ko-KR", { dateStyle: "medium", timeStyle: "short" });
export const formatDate = (time: number) => date.format(time);

/** Decimal units, as Finder shows them. */
export const formatSize = (bytes: number) =>
  bytes < 1000 ? `${bytes}바이트` : bytes < 1e6 ? `${Math.round(bytes / 1000)}KB` : `${(bytes / 1e6).toFixed(1)}MB`;
