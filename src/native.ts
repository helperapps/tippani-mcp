// The browser side (started by Chrome or Edge when Tippani connects): relays requests from MCP processes, which
// connect to this helper's socket, to Tippani over stdin/stdout, and the answers back. Ids are renumbered here, so
// several Claude sessions can ask at once.
import { chmodSync, mkdirSync, rmSync } from "node:fs";
import { createServer, type Server, type Socket } from "node:net";
import { platform } from "node:os";
import { dirname } from "node:path";
import { decoder, encode } from "./frame";

export interface NativeIo {
  /** Chrome's messages, as raw chunks; `end` when Chrome disconnects. */
  input: { on(e: "data", f: (c: Uint8Array) => void): void; on(e: "end", f: () => void): void };
  output: { write(b: Uint8Array): unknown };
}

export function runNative(io: NativeIo, path: string, onExit: () => void = () => process.exit(0)): Server {
  const pending = new Map<number, { sock: Socket; id: unknown }>();
  let next = 0;
  const toBrowser = (m: unknown) => io.output.write(encode(m));
  const server = createServer((sock) => {
    sock.on("data", decoder((m) => {
      const msg = m as { id?: unknown };
      const nid = ++next;
      pending.set(nid, { sock, id: msg.id });
      toBrowser({ ...msg, id: nid });
    }));
    sock.on("error", () => {}); // a client gone mid-answer
    sock.on("close", () => { for (const [k, v] of pending) if (v.sock === sock) pending.delete(k); });
  });
  io.input.on("data", decoder((m) => {
    const msg = m as { id?: unknown; type?: unknown };
    if (msg.type === "hello") return; // Tippani's answer to ours
    const to = typeof msg.id === "number" ? pending.get(msg.id) : undefined;
    if (!to) return;
    pending.delete(msg.id as number);
    if (!to.sock.destroyed) to.sock.write(encode({ ...msg, id: to.id }));
  }));
  const close = () => { server.close(); if (platform() !== "win32") rmSync(path, { force: true }); onExit(); };
  io.input.on("end", close);
  if (platform() !== "win32") {
    mkdirSync(dirname(path), { recursive: true, mode: 0o700 });
    chmodSync(dirname(path), 0o700);
    rmSync(path, { force: true });
  }
  server.listen(path, () => {
    if (platform() !== "win32") chmodSync(path, 0o600);
    toBrowser({ type: "hello" }); // Tippani shows "Connected" from here
  });
  return server;
}
