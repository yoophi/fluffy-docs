// Swedish writes dates as yyyy-mm-dd HH:MM.
const date = new Intl.DateTimeFormat("sv-SE", { dateStyle: "short", timeStyle: "short" });
export const formatDate = (time: number) => date.format(time);

/** Decimal units, as Finder shows them. */
export const formatSize = (bytes: number) =>
  bytes < 1000 ? `${bytes}바이트` : bytes < 1e6 ? `${Math.round(bytes / 1000)}KB` : `${(bytes / 1e6).toFixed(1)}MB`;
