//! `if20-mcp`: the MCP server an AI client starts to operate the IF-20 desktop application
//! (`if20_plugin::agent`). It speaks MCP over its standard input and output and forwards each
//! tool to an open IF-20 that allows agents (SETTINGS > AGENTS). `--instance <id>` chooses one
//! when several are open; otherwise the only one, or the one `if20_select` names.

use if20_plugin::agent;
use plugin_kit_agent::bridge::Bridge;
use std::io::{BufReader, Write};

fn main() {
    let mut instance = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--instance" => instance = args.next(),
            "--version" => {
                println!("if20-mcp {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--help" | "-h" => {
                println!(
                    "if20-mcp: the IF-20's MCP server, over standard input and output.\n\
                     Allow agents in the IF-20 application (SETTINGS > AGENTS) first.\n\
                     \n  --instance <id>  operate this open IF-20\n  --version"
                );
                return;
            }
            other => {
                eprintln!("if20-mcp: unknown argument `{other}` (try --help)");
                std::process::exit(2);
            }
        }
    }
    let config = agent::config();
    let mut bridge = Bridge::at(agent::dir(), agent::config());
    bridge.choose(instance);
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    let result =
        plugin_kit_agent::mcp::serve(&mut bridge, &config, BufReader::new(stdin.lock()), &mut out);
    let _ = out.flush();
    if let Err(e) = result {
        eprintln!("if20-mcp: {e}");
        std::process::exit(1);
    }
}
