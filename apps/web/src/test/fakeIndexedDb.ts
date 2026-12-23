// A minimal IndexedDB fake (jsdom has none). Every factory call shares one database, as a browser's tabs do,
// and its transactions run one after another: a later one answers nothing until the earlier one has no request
// left, those made inside an `onsuccess` counted. A request on a transaction that has ended throws.

type FakeRequest = { result: unknown; error: Error | null; onsuccess: (() => void) | null; onerror: (() => void) | null };

type FakeTransaction = { pending: (() => void)[]; ended: boolean };

export type FakeIndexedDb = {
  factory: IDBFactory;
  rows: Map<string, unknown>;
  opened: string[];
  /** While true, `put` throws, as a full or closed database's does. */
  refusePuts: boolean;
};

/** Every request answers on a macrotask. `failOpen` rejects the open, `failGet` every read of that key. */
export function fakeIndexedDb(options: { failOpen?: boolean; failGet?: string } = {}): FakeIndexedDb {
  const rows = new Map<string, unknown>();
  const stores = new Set<string>();
  const opened: string[] = [];
  const fake = { rows, opened, refusePuts: false } as FakeIndexedDb;
  /** The first one is running. */
  const queue: FakeTransaction[] = [];

  function step(): void {
    const running = queue[0];
    if (running === undefined) return;
    running.pending.shift()?.();
    if (running.pending.length === 0) {
      running.ended = true;
      queue.shift();
    }
    if (queue.length > 0) setTimeout(step, 0);
  }

  function request(transaction: FakeTransaction, result: () => unknown): FakeRequest {
    if (transaction.ended) throw new Error("the transaction has finished");
    const req: FakeRequest = { result: undefined, error: null, onsuccess: null, onerror: null };
    transaction.pending.push(() => {
      req.result = result();
      req.onsuccess?.();
    });
    return req;
  }

  function refuse(transaction: FakeTransaction): FakeRequest {
    const req = request(transaction, () => undefined);
    transaction.pending[transaction.pending.length - 1] = () => {
      req.error = new Error("unreadable");
      req.onerror?.();
    };
    return req;
  }

  const db = {
    createObjectStore: (name: string) => stores.add(name),
    transaction: (name: string) => {
      if (!stores.has(name)) throw new Error(`no store ${name}`);
      const transaction: FakeTransaction = { pending: [], ended: false };
      queue.push(transaction);
      if (queue.length === 1) setTimeout(step, 0);
      return {
        objectStore: () => ({
          get: (key: string) => (key === options.failGet ? refuse(transaction) : request(transaction, () => structuredClone(rows.get(key)))),
          put: (value: unknown, key: string) => {
            if (fake.refusePuts) throw new Error("the database is full");
            const copy: unknown = structuredClone(value);
            return request(transaction, () => rows.set(key, copy));
          },
          delete: (key: string) => request(transaction, () => rows.delete(key)),
        }),
      };
    },
  };

  const factory = {
    open: (name: string) => {
      opened.push(name);
      const req = { result: db, error: null, onsuccess: null, onerror: null, onupgradeneeded: null } as FakeRequest & {
        onupgradeneeded: (() => void) | null;
      };
      // The upgrade runs before success, as a first open's does.
      setTimeout(() => {
        if (options.failOpen === true) {
          req.error = new Error("blocked");
          req.onerror?.();
          return;
        }
        if (stores.size === 0) req.onupgradeneeded?.();
        req.onsuccess?.();
      }, 0);
      return req;
    },
  };
  fake.factory = factory as unknown as IDBFactory;
  return fake;
}

/** The fake's 0 ms timers run in the order they were set. */
export function macrotasks(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}
