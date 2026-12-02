import { strings } from "../i18n";

export interface Entry {
  readonly id: string;
  readonly items: readonly string[];
}

export const ENTRIES: readonly Entry[] = strings.whatsNew.entries;

/** The id a fresh install starts from: the newest entry, so it isn't shown news. */
export const NEWEST = ENTRIES[0]?.id ?? "";

/** At most this many at once: someone back after a long time gets the latest news, not a
 * history to read. */
const MOST = 3;

/** The entries newer than the one the person last saw, newest first. Ids are dates, so they
 * sort as text; nothing seen yet ("") counts as older than every entry. */
export function unseen(entries: readonly Entry[], seen: string): Entry[] {
  return entries.filter((e) => e.id > seen).slice(0, MOST);
}
