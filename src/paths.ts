// Where things live on this computer.
import { homedir, platform, userInfo } from "node:os";
import { join } from "node:path";

export const HOST = "dev.helperapps.tippani";

/** The extension ids allowed to start the helper: the development build's; the store ids once published. */
export const EXTENSION_IDS = [
  "fpndickjmlmgidkfloncmimlohajjkic", // development build (wxt.config.ts key)
  // ponytail: add the Chrome Web Store and Edge Add-ons ids here when Tippani is published, then release.
];

export const installDir = (home = homedir()) => join(home, ".tippani-mcp");

/** The folder of sockets, one per running browser helper (named by its process id); only this user can open it. */
export function socketDir(home = homedir(), os = platform()): string {
  return os === "darwin" ? join(home, "Library", "Application Support", "tippani-mcp") : join(installDir(home), "run");
}

/** A helper's socket: a file on macOS and Linux, a named pipe on Windows (its default ACL: this user only). */
export function socketPath(pid: number, home = homedir(), os = platform()): string {
  return os === "win32" ? `\\\\.\\pipe\\tippani-mcp-${userInfo().username}-${pid}` : join(socketDir(home, os), `${pid}.sock`);
}

/** Native messaging host manifests' folders, per browser (macOS, Linux); Windows uses the registry. */
export function manifestDirs(home = homedir(), os = platform()): { browser: string; dir: string; profile: string }[] {
  if (os === "darwin") {
    const as = join(home, "Library", "Application Support");
    return [
      { browser: "Chrome", profile: join(as, "Google", "Chrome"), dir: join(as, "Google", "Chrome", "NativeMessagingHosts") },
      { browser: "Edge", profile: join(as, "Microsoft Edge"), dir: join(as, "Microsoft Edge", "NativeMessagingHosts") },
    ];
  }
  const cfg = join(home, ".config");
  return [
    { browser: "Chrome", profile: join(cfg, "google-chrome"), dir: join(cfg, "google-chrome", "NativeMessagingHosts") },
    { browser: "Edge", profile: join(cfg, "microsoft-edge"), dir: join(cfg, "microsoft-edge", "NativeMessagingHosts") },
  ];
}

export const REGISTRY_KEYS = [
  { browser: "Chrome", key: `HKCU\\Software\\Google\\Chrome\\NativeMessagingHosts\\${HOST}` },
  { browser: "Edge", key: `HKCU\\Software\\Microsoft\\Edge\\NativeMessagingHosts\\${HOST}` },
];
