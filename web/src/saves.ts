/**
 * Local saves in IndexedDB (Stage 2 step 2.15). A save is the engine's JSON text, so it also works
 * as an exportable file. Every failure surfaces as `StorageError` (the UI shows `error.storage`).
 */

const DB_NAME = 'ad2028';
const STORE = 'saves';

export class StorageError extends Error {
  constructor() {
    super('storage');
    this.name = 'StorageError';
  }
}

function open(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    if (typeof indexedDB === 'undefined') {
      reject(new StorageError());
      return;
    }
    const req = indexedDB.open(DB_NAME, 1);
    req.onupgradeneeded = () => req.result.createObjectStore(STORE);
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(new StorageError());
    req.onblocked = () => reject(new StorageError());
  });
}

async function run<T>(
  mode: IDBTransactionMode,
  f: (s: IDBObjectStore) => IDBRequest<T>,
): Promise<T> {
  const db = await open();
  try {
    return await new Promise<T>((resolve, reject) => {
      const tx = db.transaction(STORE, mode);
      const req = f(tx.objectStore(STORE));
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => reject(new StorageError());
      tx.onabort = () => reject(new StorageError());
    });
  } catch {
    throw new StorageError();
  } finally {
    db.close();
  }
}

export const AUTOSAVE_SLOT = 'auto';

export async function putSave(slot: string, text: string): Promise<void> {
  await run('readwrite', (s) => s.put(text, slot));
}

export async function getSave(slot: string): Promise<string | undefined> {
  const value = await run<unknown>('readonly', (s) => s.get(slot));
  return typeof value === 'string' ? value : undefined;
}
