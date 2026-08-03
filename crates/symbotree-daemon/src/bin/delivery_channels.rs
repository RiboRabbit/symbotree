//! `symbotree-delivery-channels` — CTXPACK-2001 generated delivery channels.
//!
//! The packed-context discipline has one source of truth
//! (`.cursor/rules/symbotree-pack-context.mdc`) and two generated channels for
//! clients that do not read Cursor rules: the MCP
//! `InitializeResult.instructions` string and a portable memory file for
//! `CLAUDE.md` / `GEMINI.md`. This binary prints or rewrites them, so no channel
//! is ever hand-copied.
//!
//! ```text
//! cargo run -p symbotree-daemon --bin symbotree-delivery-channels -- --print json
//! cargo run -p symbotree-daemon --bin symbotree-delivery-channels -- --write
//! ```
//!
//! Offline and read-only against source: no socket, no network, no GPU.

use clap::{Parser, ValueEnum};
use std::path::PathBuf;
use symbotree_daemon::delivery::{
    delivery_channel_tokens, mcp_instructions, memory_file, rule_ids, MEMORY_FILE_REL_PATH,
    MIN_CHANNEL_TOKEN_SHARE, RULES_REL_PATH,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Channel {
    /// Token cost per channel plus the rule ids they all carry (default).
    Json,
    /// The `InitializeResult.instructions` string.
    Instructions,
    /// The portable memory-file artifact.
    Memory,
}

#[derive(Debug, Parser)]
#[command(
    name = "symbotree-delivery-channels",
    about = "CTXPACK-2001 generated packed-context delivery channels",
    long_about = "Generates the non-Cursor delivery channels for the \
packed-context discipline from .cursor/rules/symbotree-pack-context.mdc: the \
MCP InitializeResult.instructions string and a portable memory file. Offline, \
read-only against source."
)]
struct Cli {
    /// Which channel to print
    #[arg(long, value_enum, default_value_t = Channel::Json)]
    print: Channel,

    /// Rewrite the committed memory-file artifact under --root
    #[arg(long)]
    write: bool,

    /// Repository root used to resolve the artifact path
    #[arg(long, default_value = ".")]
    root: PathBuf,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    if cli.write {
        let path = cli.root.join(MEMORY_FILE_REL_PATH);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, memory_file())?;
        eprintln!("wrote {} from {RULES_REL_PATH}", path.display());
    }
    match cli.print {
        Channel::Instructions => println!("{}", mcp_instructions()),
        Channel::Memory => print!("{}", memory_file()),
        Channel::Json => {
            let channels = delivery_channel_tokens();
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "ticket": "CTXPACK-2001",
                    "source": RULES_REL_PATH,
                    "memory_file": MEMORY_FILE_REL_PATH,
                    "rule_ids": rule_ids(),
                    "min_channel_token_share": MIN_CHANNEL_TOKEN_SHARE,
                    "channels": {
                        "mdc": channels.mdc,
                        "instructions": channels.instructions,
                        "memory_file": channels.memory_file,
                    },
                    "billed_channel": channels.billed_channel,
                    "billed_tokens": channels.billed_tokens,
                }))?
            );
        }
    }
    Ok(())
}
