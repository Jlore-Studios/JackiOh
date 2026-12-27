// A minimal IndexedDB fake (jsdom has none). Every factory call shares one database, as a browser's tabs do,
// and its transactions run one after another: a later one answers nothing until the earlier one has no request
// left, those made inside an `onsuccess` counted. A request on a transaction that has ended throws. Each open
// is a connection of its own, which `closeConnections` ends as a browser may.

type FakeRequest = { result: unknown; error: Error | null; onsuccess: (() => void) | null; onerror: (() => void) | null };

type FakeTransaction = {
  connection: FakeConnection;
  pending: { run: () => void; fail: () => void }[];
  ended: boolean;
  oncomplete: (() => void) | null;
  onerror: (() => void) | null;
  onabort: (() => void) | null;
  objectStore: () => unknown;
};

type FakeConnection = {
  closed: boolean;
  onclose: (() => void) | null;
  createObjectStore: (name: string) => unknown;
  transaction: (name: string) => FakeTransaction;
  close: () => void;
};

export type FakeIndexedDb = {
  factory: IDBFactory;
  rows: Map<string, unknown>;
  opened: string[];
  /** While true, `put` throws, as a full database's does. */
  refusePuts: boolean;
  /** While true, an open fails. */
  refuseOpens: boolean;
  /** Ends every connection as a browser does: its transactions abort, and `close` fires unless `silent`. */
  closeConnections: (options?: { silent?: boolean }) => void;
};

/** Every request answers on a macrotask. `failOpen` rejects the open, `failGet` every read of that key. */
export function fakeIndexedDb(options: { failOpen?: boolean; failGet?: string } = {}): FakeIndexedDb {
  const rows = new Map<string, unknown>();
  const stores = new Set<string>();
  const opened: string[] = [];
  const connections: FakeConnection[] = [];
  const fake = { rows, opened, refusePuts: false, refuseOpens: options.failOpen === true } as FakeIndexedDb;
  /** The first one is running. */
  const queue: FakeTransaction[] = [];
  let scheduled = false;

  function schedule(): void {
    if (scheduled || queue.length === 0) return;
    scheduled = true;
    setTimeout(step, 0);
  }

  function step(): void {
    scheduled = false;
    const running = queue[0];
    if (running === undefined) return;
    running.pending.shift()?.run();
    if (running.pending.length === 0) {
      running.ended = true;
      queue.shift();
      running.oncomplete?.();
    }
    schedule();
  }

  function request(transaction: FakeTransaction, result: () => unknown): FakeRequest {
    if (transaction.ended) throw new Error("the transaction has finished");
    const req: FakeRequest = { result: undefined, error: null, onsuccess: null, onerror: null };
    transaction.pending.push({
      run: () => {
        req.result = result();
        req.onsuccess?.();
      },
      fail: () => {
        req.error = new Error("aborted");
        req.onerror?.();
      },
    });
    return req;
  }

  function refuse(transaction: FakeTransaction): FakeRequest {
    const req = request(transaction, () => undefined);
    transaction.pending[transaction.pending.length - 1]!.run = () => {
      req.error = new Error("unreadable");
      req.onerror?.();
    };
    return req;
  }

  function connect(): FakeConnection {
    const connection: FakeConnection = {
      closed: false,
      onclose: null,
      createObjectStore: (name) => stores.add(name),
      transaction: (name) => {
        if (connection.closed) throw new DOMException("the connection is closed", "InvalidStateError");
        if (!stores.has(name)) throw new Error(`no store ${name}`);
        const transaction: FakeTransaction = {
          connection,
          pending: [],
          ended: false,
          oncomplete: null,
          onerror: null,
          onabort: null,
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
        queue.push(transaction);
        if (queue.length === 1) schedule();
        return transaction;
      },
      close: () => {
        connection.closed = true;
      },
    };
    connections.push(connection);
    return connection;
  }

  fake.closeConnections = ({ silent = false } = {}) => {
    for (const connection of connections.splice(0)) {
      if (connection.closed) continue;
      connection.closed = true;
      const aborted = queue.filter((transaction) => transaction.connection === connection);
      for (const transaction of aborted) {
        queue.splice(queue.indexOf(transaction), 1);
        transaction.ended = true;
        for (const pending of transaction.pending.splice(0)) pending.fail();
        transaction.onabort?.();
      }
      if (!silent) connection.onclose?.();
    }
  };

  const factory = {
    open: (name: string) => {
      opened.push(name);
      const req = { result: undefined, error: null, onsuccess: null, onerror: null, onupgradeneeded: null } as FakeRequest & {
        onupgradeneeded: (() => void) | null;
      };
      // The upgrade runs before success, as a first open's does.
      setTimeout(() => {
        if (fake.refuseOpens) {
          req.error = new Error("blocked");
          req.onerror?.();
          return;
        }
        req.result = connect();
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
