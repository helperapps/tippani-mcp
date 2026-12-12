#!/usr/bin/env node
// tippani-mcp: with no arguments, the MCP server Claude starts; `install` / `uninstall`; started by Chrome or Edge
// (its first argument is the extension's origin), the browser side.
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { install, uninstall } from "./install";
import { runMcp } from "./mcp";
import { runNative } from "./native";
import { socketPath } from "./paths";

const args = process.argv.slice(2);
const reg = (a: string[]) => void execFileSync("reg", a, { stdio: "ignore" });
if (args.some((a) => a.startsWith("chrome-extension://"))) {
  runNative({ input: process.stdin, output: process.stdout }, socketPath(process.pid));
} else if (args[0] === "install") {
  install({ script: fileURLToPath(import.meta.url), runtime: process.execPath, reg });
} else if (args[0] === "uninstall") {
  uninstall({ reg });
} else if (args.length) {
  console.error("Usage: tippani-mcp [install | uninstall]");
  process.exit(2);
} else {
  await runMcp();
}
