import { expect, test } from "bun:test";
import { decoder, encode } from "../src/frame";

test("framing: a 4-byte little-endian length, then JSON; split and joined reads give whole messages", () => {
  const a = encode({ id: 1, type: "ai.search", query: "räte" }), b = encode({ id: 2 });
  expect(new DataView(a.buffer).getUint32(0, true)).toBe(a.length - 4);
  const got: unknown[] = [];
  const feed = decoder((m) => got.push(m));
  const both = new Uint8Array([...a, ...b]);
  feed(new Uint8Array(0)); // an empty chunk is fine
  feed(both.subarray(0, 3));
  feed(both.subarray(3, a.length + 2));
  feed(both.subarray(a.length + 2));
  expect(got).toEqual([{ id: 1, type: "ai.search", query: "räte" }, { id: 2 }]);
  expect(() => decoder(() => {}, 10)(encode({ long: "x".repeat(20) }))).toThrow("too large");
});
