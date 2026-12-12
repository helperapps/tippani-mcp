// `tippani-mcp install`: puts the program in ~/.tippani-mcp and tells Chrome and Edge where it is (their native
// messaging host manifests). `uninstall` takes both away.
import { copyFileSync, existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { homedir, platform } from "node:os";
import { join } from "node:path";
import { EXTENSION_IDS, HOST, installDir, manifestDirs, REGISTRY_KEYS } from "./paths";

export interface InstallEnv {
  home?: string;
  os?: NodeJS.Platform;
  /** This program's script, copied into place. */
  script: string;
  /** The JavaScript runtime that runs it (its absolute path: Chrome starts helpers with almost no PATH). */
  runtime: string;
  /** Windows: runs `reg`. */
  reg?: (args: string[]) => void;
  log?: (line: string) => void;
}

export function launcherPath(home = homedir(), os = platform()) {
  return join(installDir(home), os === "win32" ? "tippani-mcp.bat" : "tippani-mcp");
}

export function install({ home = homedir(), os = platform(), script, runtime, reg, log = console.log }: InstallEnv): string[] {
  const dir = installDir(home);
  mkdirSync(dir, { recursive: true });
  copyFileSync(script, join(dir, "tippani-mcp.js"));
  const launcher = launcherPath(home, os);
  // ponytail: the launcher names this runtime's path; if it moves (a Node upgrade, nvm), run install again.
  if (os === "win32") writeFileSync(launcher, `@echo off\r\n"${runtime}" "%~dp0tippani-mcp.js" %*\r\n`);
  else writeFileSync(launcher, `#!/bin/sh\nexec "${runtime}" "$(dirname "$0")/tippani-mcp.js" "$@"\n`, { mode: 0o755 });
  const manifest = JSON.stringify({ name: HOST, description: "Tippani AI access", path: launcher, type: "stdio", allowed_origins: EXTENSION_IDS.map((id) => `chrome-extension://${id}/`) }, null, 2);
  const done: string[] = [];
  if (os === "win32") {
    const file = join(dir, `${HOST}.json`);
    writeFileSync(file, manifest);
    for (const { browser, key } of REGISTRY_KEYS) { reg?.(["add", key, "/ve", "/t", "REG_SZ", "/d", file, "/f"]); done.push(browser); }
  } else {
    for (const { browser, dir: hosts, profile } of manifestDirs(home, os)) {
      if (!existsSync(profile)) continue; // that browser isn't installed
      mkdirSync(hosts, { recursive: true });
      writeFileSync(join(hosts, `${HOST}.json`), manifest);
      done.push(browser);
    }
  }
  log(done.length ? `Tippani can now reach tippani-mcp from ${done.join(" and ")}.` : "Neither Chrome nor Edge was found. Install one, then run this again.");
  log("Turn on Tippani › Settings › AI access, and choose the spaces AI may read.");
  log(`Then add it to Claude Code:  claude mcp add tippani -- "${launcher}"`);
  log(`Claude desktop: Settings › Developer › Edit config, under "mcpServers":  "tippani": { "command": "${launcher.replaceAll("\\", "\\\\")}" }`);
  return done;
}

export function uninstall({ home = homedir(), os = platform(), reg, log = console.log }: Omit<InstallEnv, "script" | "runtime">): void {
  if (os === "win32") for (const { key } of REGISTRY_KEYS) { try { reg?.(["delete", key, "/f"]); } catch { /* not there */ } }
  else for (const { dir } of manifestDirs(home, os)) rmSync(join(dir, `${HOST}.json`), { force: true });
  rmSync(installDir(home), { recursive: true, force: true });
  log("tippani-mcp is removed. Remove it from Claude too:  claude mcp remove tippani");
}
