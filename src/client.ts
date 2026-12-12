// The MCP side asks the running browsers: each Tippani helper listens on a socket named by its process id.
import { readdirSync, rmSync } from "node:fs";
import { createConnection } from "node:net";
import { homedir, platform, userInfo } from "node:os";
import { join } from "node:path";
import { decoder, encode } from "./frame";
import { socketDir } from "./paths";

export const NOT_REACHABLE = "Tippani isn't reachable. Open Chrome or Edge with Tippani, and check that Settings › AI access is on.";

/** Every helper's socket: one per open browser with AI access on. */
export function sockets(home = homedir(), os = platform()): string[] {
  try {
    if (os === "win32") {
      const prefix = `tippani-mcp-${userInfo().username}-`;
      return readdirSync("\\\\.\\pipe\\").filter((n) => n.startsWith(prefix)).map((n) => `\\\\.\\pipe\\${n}`);
    }
    const dir = socketDir(home, os);
    return readdirSync(dir).filter((n) => n.endsWith(".sock")).map((n) => join(dir, n));
  } catch {
    return [];
  }
}

export type Answer = { ok: true; data: unknown } | { ok: false; error: string };

/** One request to one helper; a socket nobody listens on (a crashed helper's) is removed. */
export function ask(path: string, req: Record<string, unknown>, timeoutMs = 15_000): Promise<Answer | null> {
  return new Promise((resolve) => {
    const sock = createConnection(path);
    const done = (a: Answer | null) => { clearTimeout(timer); sock.destroy(); resolve(a); };
    const timer = setTimeout(() => done(null), timeoutMs);
    sock.on("connect", () => sock.write(encode({ ...req, id: 1 })));
    sock.on("data", decoder((m) => done(m as Answer)));
    sock.on("error", (e: NodeJS.ErrnoException) => {
      if (e.code === "ECONNREFUSED" && !path.startsWith("\\\\")) rmSync(path, { force: true });
      done(null);
    });
  });
}

/** Asks every open browser. `answers` empty: none is reachable. */
export async function askAll(req: Record<string, unknown>, paths = sockets()): Promise<Answer[]> {
  return (await Promise.all(paths.map((p) => ask(p, req)))).filter((a): a is Answer => a !== null);
}
