import { afterEach, expect, test } from "bun:test";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { install, launcherPath, uninstall } from "../src/install";
import { HOST } from "../src/paths";

const homes: string[] = [];
afterEach(() => { for (const h of homes.splice(0)) rmSync(h, { recursive: true, force: true }); });

test("install on macOS: the program and a launcher in ~/.tippani-mcp; a manifest for each browser present; uninstall removes them", () => {
  const home = mkdtempSync(join(tmpdir(), "tmcp-")); homes.push(home);
  const as = join(home, "Library", "Application Support");
  mkdirSync(join(as, "Google", "Chrome"), { recursive: true }); // Chrome is installed; Edge isn't
  const script = join(home, "cli.js"); writeFileSync(script, "console.log(1)");
  const lines: string[] = [];
  expect(install({ home, os: "darwin", script, runtime: "/opt/node/bin/node", log: (l) => lines.push(l) })).toEqual(["Chrome"]);
  const launcher = launcherPath(home, "darwin");
  expect(readFileSync(launcher, "utf8")).toContain('exec "/opt/node/bin/node"');
  expect(statSync(launcher).mode & 0o111).not.toBe(0);
  const manifest = JSON.parse(readFileSync(join(as, "Google", "Chrome", "NativeMessagingHosts", `${HOST}.json`), "utf8"));
  expect(manifest).toMatchObject({ name: HOST, path: launcher, type: "stdio" });
  expect(manifest.allowed_origins).toContain("chrome-extension://fpndickjmlmgidkfloncmimlohajjkic/");
  expect(existsSync(join(as, "Microsoft Edge"))).toBe(false);
  expect(lines.join("\n")).toContain(`claude mcp add tippani -- "${launcher}"`);
  uninstall({ home, os: "darwin", log: () => {} });
  expect(existsSync(join(as, "Google", "Chrome", "NativeMessagingHosts", `${HOST}.json`))).toBe(false);
  expect(existsSync(join(home, ".tippani-mcp"))).toBe(false);
});

test("install on Windows: a .bat launcher and the manifest's path in both browsers' registry keys", () => {
  const home = mkdtempSync(join(tmpdir(), "tmcp-")); homes.push(home);
  const script = join(home, "cli.js"); writeFileSync(script, "x");
  const reg: string[][] = [];
  expect(install({ home, os: "win32", script, runtime: "C:\\node\\node.exe", reg: (a) => reg.push(a), log: () => {} })).toEqual(["Chrome", "Edge"]);
  expect(readFileSync(launcherPath(home, "win32"), "utf8")).toContain('"C:\\node\\node.exe" "%~dp0tippani-mcp.js"');
  expect(reg.map((r) => r[1])).toEqual([`HKCU\\Software\\Google\\Chrome\\NativeMessagingHosts\\${HOST}`, `HKCU\\Software\\Microsoft\\Edge\\NativeMessagingHosts\\${HOST}`]);
  expect(reg[0]!.at(-2)).toBe(join(home, ".tippani-mcp", `${HOST}.json`));
});
