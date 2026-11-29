/** Which lessons the player has finished, kept in this browser only (never required for anything). */
const KEY = 'ad2028.tutorial.done';

interface Reader {
  getItem(key: string): string | null;
}
interface Writer extends Reader {
  setItem(key: string, value: string): void;
}

function browserStorage(): Writer | undefined {
  try {
    return typeof localStorage === 'undefined' ? undefined : localStorage;
  } catch {
    return undefined;
  }
}

/** Ids of the finished lessons. Corrupt or blocked storage reads as "none". */
export function loadCompleted(storage: Reader | undefined = browserStorage()): Set<string> {
  try {
    const raw = storage?.getItem(KEY);
    const parsed: unknown = raw ? JSON.parse(raw) : [];
    return new Set(
      Array.isArray(parsed) ? parsed.filter((x): x is string => typeof x === 'string') : [],
    );
  } catch {
    return new Set();
  }
}

/** Remembers that `id` was finished (best effort: a blocked storage just forgets). */
export function markCompleted(id: string, storage: Writer | undefined = browserStorage()): void {
  try {
    const done = loadCompleted(storage);
    done.add(id);
    storage?.setItem(KEY, JSON.stringify([...done].sort()));
  } catch {
    // Progress marks are a convenience only.
  }
}

const OFFERED_KEY = 'ad2028.tutorial.offered';

/** Whether the first-run offer to take the tour was already shown in this browser. */
export function wasOffered(storage: Reader | undefined = browserStorage()): boolean {
  try {
    return storage?.getItem(OFFERED_KEY) === '1';
  } catch {
    // With blocked storage the offer would repeat on every visit, so treat it as shown.
    return true;
  }
}

/** Remembers that the offer was shown (best effort). */
export function markOffered(storage: Writer | undefined = browserStorage()): void {
  try {
    storage?.setItem(OFFERED_KEY, '1');
  } catch {
    // A convenience only.
  }
}
