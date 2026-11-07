import { describe, expect, it } from "vitest";
import { createSaveQueue } from "./save-queue";

interface Value {
  a: boolean;
  b: boolean;
}

function slowPersist(log: Value[]): (value: Value) => Promise<Value> {
  return async (value) => {
    await new Promise((resolve) => setTimeout(resolve, 5));
    log.push(value);
    return value;
  };
}

describe("save queue", () => {
  it("does not lose updates from two quick changes", async () => {
    const log: Value[] = [];
    const queue = createSaveQueue({ a: false, b: false }, slowPersist(log));
    const first = queue.enqueue((current) => ({ ...current, a: true }));
    const second = queue.enqueue((current) => ({ ...current, b: true }));
    expect(queue.pending()).toBe(2);
    await Promise.all([first, second]);
    expect(log).toEqual([
      { a: true, b: false },
      { a: true, b: true },
    ]);
    expect(queue.pending()).toBe(0);
  });

  it("reports the error and keeps the last saved value", async () => {
    let fail = true;
    const queue = createSaveQueue({ a: false, b: false }, async (value) => {
      if (fail) {
        throw new Error("disk full");
      }
      return value;
    });
    const failed = await queue.enqueue((c) => ({ ...c, a: true }));
    expect(failed.error).toContain("disk full");
    expect(failed.value).toEqual({ a: false, b: false });
    fail = false;
    const ok = await queue.enqueue((c) => ({ ...c, b: true }));
    expect(ok.error).toBeNull();
    expect(ok.value).toEqual({ a: false, b: true });
  });
});
