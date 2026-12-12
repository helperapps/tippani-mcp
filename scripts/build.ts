export {};
// One file, dist/cli.js, with its dependencies: what npm ships and `install` copies into ~/.tippani-mcp.
const r = await Bun.build({ entrypoints: ["src/cli.ts"], outdir: "dist", target: "node", naming: "cli.js", minify: false });
if (!r.success) { for (const l of r.logs) console.error(l); process.exit(1); }
const out = "dist/cli.js";
const code = await Bun.file(out).text();
await Bun.write(out, code.startsWith("#!") ? code : `#!/usr/bin/env node\n${code}`);
console.log(`built ${out}`);
