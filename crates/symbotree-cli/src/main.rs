//! Symbotree unified CLI (CLI-1101).
//!
//! Subcommands map to the core pipeline: parse → hash → (future) stream/patch/scan.

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use std::path::{Path, PathBuf};
use symbotree_cache::AstCache;
use symbotree_parser::{parse_file, parse_source, ParserWorkerPool, WorkerPoolConfig};
use tracing_subscriber::EnvFilter;

#[derive(Debug, Parser)]
#[command(
    name = "symbotree",
    version,
    about = "Neuro-symbolic AST engineering CLI",
    long_about = "Parse, hash, and (eventually) surgically patch source code via deterministic AST operations."
)]
struct Cli {
    /// Output format
    #[arg(long, global = true, default_value = "json")]
    format: OutputFormat,

    /// Optional SQLite cache path (default: .symbotree/cache.db)
    #[arg(long, global = true)]
    cache: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Clone, ValueEnum)]
enum OutputFormat {
    Json,
    Text,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Parse a source file into a structural AST
    Parse {
        /// Path to source file
        file: PathBuf,
    },
    /// Parse multiple source files concurrently via the CPU worker pool (PARSER-103)
    ParseBatch {
        /// Paths to source files
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Worker pool thread count (defaults to SYMBOTREE_PARSER_THREADS env
        /// var, then available CPU parallelism)
        #[arg(long)]
        threads: Option<usize>,
    },
    /// Compute and persist \(H_{node}\) structural hashes
    Hash {
        /// Path to source file
        file: PathBuf,
    },
    /// Mask secrets in a source file (CACHE-203 preview)
    Mask {
        /// Path to source file
        file: PathBuf,
    },
    /// Show platform / toolchain status
    Doctor,
}

fn init_tracing() {
    let filter = EnvFilter::try_from_env("SYMBOTREE_LOG")
        .or_else(|_| EnvFilter::try_new("info"))
        .unwrap_or_else(|_| EnvFilter::new("info"));

    let use_json = std::env::var("SYMBOTREE_LOG")
        .map(|v| v.eq_ignore_ascii_case("json") || v.contains("json"))
        .unwrap_or(false);

    if use_json {
        tracing_subscriber::fmt()
            .json()
            .with_env_filter(filter)
            .with_target(false)
            .init();
    } else {
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_target(false)
            .init();
    }
}

fn cache_path(cli: &Cli) -> PathBuf {
    cli.cache
        .clone()
        .unwrap_or_else(|| PathBuf::from(".symbotree/cache.db"))
}

fn ensure_parent(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating cache directory {}", parent.display()))?;
    }
    Ok(())
}

fn main() {
    init_tracing();
    let cli = Cli::parse();
    if let Err(err) = run(cli) {
        eprintln!("error: {err:#}");
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<()> {
    match &cli.command {
        Commands::Parse { file } => {
            let parsed = parse_file(file.to_str().unwrap_or_default())?;
            match cli.format {
                OutputFormat::Json => {
                    println!("{}", serde_json::to_string_pretty(&parsed)?);
                }
                OutputFormat::Text => {
                    println!(
                        "path={} language={} nodes={} root_hash={}",
                        parsed.path,
                        parsed.language.as_str(),
                        parsed.node_count,
                        parsed.root.hash.as_str()
                    );
                }
            }
        }
        Commands::ParseBatch { files, threads } => {
            let config = match threads {
                Some(n) => WorkerPoolConfig::with_threads(*n),
                None => WorkerPoolConfig::from_env(),
            };
            let pool = ParserWorkerPool::new(config)
                .context("failed to initialize the CPU parse worker pool")?;
            let paths: Vec<String> = files
                .iter()
                .map(|f| f.to_str().unwrap_or_default().to_string())
                .collect();
            let results = pool.parse_files_blocking(paths.clone());

            let mut ok_count = 0usize;
            let mut payloads = Vec::with_capacity(results.len());
            for (path, result) in paths.iter().zip(results) {
                match result {
                    Ok(parsed) => {
                        ok_count += 1;
                        payloads.push(serde_json::json!({
                            "path": path,
                            "ok": true,
                            "language": parsed.language.as_str(),
                            "node_count": parsed.node_count,
                            "root_hash": parsed.root.hash,
                            "source_hash": parsed.source_hash,
                        }));
                    }
                    Err(err) => {
                        payloads.push(serde_json::json!({
                            "path": path,
                            "ok": false,
                            "error": format!("{err:#}"),
                        }));
                    }
                }
            }

            match cli.format {
                OutputFormat::Json => {
                    let payload = serde_json::json!({
                        "threads": pool.config().threads,
                        "total": paths.len(),
                        "succeeded": ok_count,
                        "results": payloads,
                    });
                    println!("{}", serde_json::to_string_pretty(&payload)?);
                }
                OutputFormat::Text => {
                    println!(
                        "parsed {ok_count}/{} files using {} worker threads",
                        paths.len(),
                        pool.config().threads
                    );
                    for payload in &payloads {
                        println!("{payload}");
                    }
                }
            }

            if ok_count != paths.len() {
                anyhow::bail!(
                    "{} of {} files failed to parse",
                    paths.len() - ok_count,
                    paths.len()
                );
            }
        }
        Commands::Hash { file } => {
            let path = file.to_str().unwrap_or_default();
            let parsed = parse_file(path)?;
            let db = cache_path(&cli);
            ensure_parent(&db)?;
            let mut cache = AstCache::open(db.to_str().unwrap_or(".symbotree/cache.db"))?;
            cache.upsert_parse(&parsed)?;
            let hashes = cache.node_hashes(path)?;
            let payload = serde_json::json!({
                "path": path,
                "root_hash": parsed.root.hash,
                "source_hash": parsed.source_hash,
                "node_count": parsed.node_count,
                "nodes": hashes.iter().map(|(id, kind, hash)| {
                    serde_json::json!({
                        "id": id,
                        "kind": kind,
                        "hash": hash,
                    })
                }).collect::<Vec<_>>(),
                "cache": db,
            });
            match cli.format {
                OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&payload)?),
                OutputFormat::Text => {
                    println!(
                        "cached {} nodes for {} root={}",
                        parsed.node_count,
                        path,
                        parsed.root.hash.as_str()
                    );
                }
            }
        }
        Commands::Mask { file } => {
            let source = std::fs::read_to_string(file)
                .with_context(|| format!("reading {}", file.display()))?;
            let masked = AstCache::mask_secrets(&source);
            // Re-parse masked content when language is known to prove pipeline continuity.
            let path = file.to_str().unwrap_or("masked");
            let language = symbotree_core::Language::from_path(path);
            if !matches!(language, symbotree_core::Language::Unknown) {
                let _ = parse_source(path, &masked, language)?;
            }
            print!("{masked}");
        }
        Commands::Doctor => {
            let payload = serde_json::json!({
                "name": "symbotree",
                "version": env!("CARGO_PKG_VERSION"),
                "phase": "1-foundation + 2-pipeline-baseline",
                "components": {
                    "parser": [
                        "python",
                        "rust",
                        "javascript",
                        "cpp",
                        "go",
                        "java",
                        "kotlin",
                        "xml",
                        "sql"
                    ],
                    "cache": "sqlite-wal",
                    "orchestrator": "python/symbotree_orchestrator (langgraph)",
                },
                "roadmap": "docs/project-files/01-master-plans/EPIC-000-master-execution-roadmap.docx",
            });
            println!("{}", serde_json::to_string_pretty(&payload)?);
        }
    }
    Ok(())
}
