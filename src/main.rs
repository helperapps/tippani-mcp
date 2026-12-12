//! tippani-mcp: with no arguments, the MCP server Claude starts; `install` / `uninstall`; started by Chrome or Edge
//! (an argument is the extension's origin), the browser side.
mod client;
mod frame;
mod install;
mod mcp;
mod native;
mod paths;

use paths::{home, Os};
use std::io;
use std::process::{exit, Command};

fn reg(args: &[&str]) -> io::Result<()> {
    let ok = Command::new("reg").args(args).stdout(std::process::Stdio::null()).status()?.success();
    if ok { Ok(()) } else { Err(io::Error::other(format!("reg {} failed", args[0]))) }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (home, os) = (home(), Os::this());
    let result = if args.iter().any(|a| a.starts_with("chrome-extension://")) {
        let (entry, addr) = paths::endpoint(&home, os, std::process::id());
        native::run(io::stdin(), io::stdout(), &entry, &addr)
    } else {
        match args.first().map(String::as_str) {
            None => {
                let ask = |req: &serde_json::Value| client::ask_all(req, &client::endpoints(&home, os), client::TIMEOUT);
                mcp::run(io::stdin().lock(), io::stdout(), &ask)
            }
            Some("install") => std::env::current_exe().and_then(|exe| install::install(&home, os, &exe, &mut reg, &mut |l| println!("{l}"))).map(drop),
            Some("uninstall") => install::uninstall(&home, os, &mut reg, &mut |l| println!("{l}")),
            Some("--version" | "-V") => { println!("tippani-mcp {}", env!("CARGO_PKG_VERSION")); Ok(()) }
            _ => { eprintln!("Usage: tippani-mcp [install | uninstall | --version]"); exit(2) }
        }
    };
    if let Err(e) = result {
        eprintln!("tippani-mcp: {e}");
        exit(1);
    }
}
