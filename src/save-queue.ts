export interface SaveResult<T> {
  value: T;
  error: string | null;
}

export interface SaveQueue<T> {
  /** Runs saves one after another; each update sees the latest saved value. */
  enqueue(update: (current: T) => T): Promise<SaveResult<T>>;
  /** Number of saves not finished yet. */
  pending(): number;
}

export function createSaveQueue<T>(
  initial: T,
  persist: (value: T) => Promise<T>,
): SaveQueue<T> {
  let latest = initial;
  let tail: Promise<unknown> = Promise.resolve();
  let pending = 0;

  return {
    enqueue(update) {
      pending += 1;
      const run = async (): Promise<SaveResult<T>> => {
        try {
          latest = await persist(update(latest));
          return { value: latest, error: null };
        } catch (error) {
          return { value: latest, error: String(error) };
        } finally {
          pending -= 1;
        }
      };
      const result = tail.then(run);
      tail = result;
      return result;
    },
    pending: () => pending,
  };
}
