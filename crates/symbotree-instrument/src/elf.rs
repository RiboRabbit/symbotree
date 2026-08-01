//! Minimal ELF symbol resolution for userspace probe attachment.
//!
//! Prefers `nm` / `readelf` when available (devcontainer PATH) and falls back
//! to a tiny ELF64 `.dynsym` / `.symtab` parser so CI never needs root or a
//! full bpftime toolchain just to map symbols → virtual addresses.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::process::Command;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ElfError {
    #[error("failed to read binary {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("unsupported or malformed ELF: {0}")]
    Format(String),
    #[error("symbol not found: {0}")]
    MissingSymbol(String),
}

/// Resolved virtual address for one ELF symbol.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolAddress {
    pub name: String,
    pub address: u64,
    pub size: u64,
}

/// Resolve a single symbol's virtual address inside `binary`.
pub fn resolve_symbol(binary: &Path, symbol: &str) -> Result<SymbolAddress, ElfError> {
    let map = resolve_symbols(binary)?;
    map.get(symbol)
        .cloned()
        .ok_or_else(|| ElfError::MissingSymbol(symbol.to_string()))
}

/// Resolve all named FUNC / OBJECT symbols with a non-zero address.
pub fn resolve_symbols(binary: &Path) -> Result<HashMap<String, SymbolAddress>, ElfError> {
    if let Ok(map) = resolve_via_nm(binary) {
        if !map.is_empty() {
            return Ok(map);
        }
    }
    resolve_via_parser(binary)
}

fn resolve_via_nm(binary: &Path) -> Result<HashMap<String, SymbolAddress>, ElfError> {
    let output = Command::new("nm")
        .args(["-D", "--defined-only", binary.to_str().unwrap_or_default()])
        .output();
    let output = match output {
        Ok(o) if o.status.success() => o,
        _ => {
            let output = Command::new("nm")
                .args(["--defined-only", binary.to_str().unwrap_or_default()])
                .output()
                .map_err(|source| ElfError::Io {
                    path: binary.display().to_string(),
                    source,
                })?;
            if !output.status.success() {
                return Err(ElfError::Format(format!(
                    "nm failed for {}",
                    binary.display()
                )));
            }
            output
        }
    };

    let text = String::from_utf8_lossy(&output.stdout);
    let mut map = HashMap::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let addr_s = parts.next();
        let kind = parts.next();
        let name = parts.next();
        let (Some(addr_s), Some(kind), Some(name)) = (addr_s, kind, name) else {
            continue;
        };
        if !matches!(
            kind.chars().next(),
            Some('T' | 't' | 'W' | 'w' | 'B' | 'b' | 'D' | 'd' | 'R' | 'r')
        ) {
            continue;
        }
        let Ok(address) = u64::from_str_radix(addr_s, 16) else {
            continue;
        };
        if address == 0 {
            continue;
        }
        // Strip version suffixes like `malloc@@GLIBC_2.2.5`.
        let bare = name.split("@@").next().unwrap_or(name);
        let bare = bare.split('@').next().unwrap_or(bare);
        map.insert(
            bare.to_string(),
            SymbolAddress {
                name: bare.to_string(),
                address,
                size: 0,
            },
        );
    }
    Ok(map)
}

fn resolve_via_parser(binary: &Path) -> Result<HashMap<String, SymbolAddress>, ElfError> {
    let bytes = std::fs::read(binary).map_err(|source| ElfError::Io {
        path: binary.display().to_string(),
        source,
    })?;
    parse_elf64_symbols(&bytes)
}

fn parse_elf64_symbols(bytes: &[u8]) -> Result<HashMap<String, SymbolAddress>, ElfError> {
    if bytes.len() < 64 || &bytes[0..4] != b"\x7fELF" {
        return Err(ElfError::Format("missing ELF magic".into()));
    }
    if bytes[4] != 2 {
        return Err(ElfError::Format("only ELF64 is supported".into()));
    }
    let little = bytes[5] == 1;
    let read_u16 = |off: usize| -> u16 {
        if little {
            u16::from_le_bytes([bytes[off], bytes[off + 1]])
        } else {
            u16::from_be_bytes([bytes[off], bytes[off + 1]])
        }
    };
    let read_u32 = |off: usize| -> u32 {
        if little {
            u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap_or([0; 4]))
        } else {
            u32::from_be_bytes(bytes[off..off + 4].try_into().unwrap_or([0; 4]))
        }
    };
    let read_u64 = |off: usize| -> u64 {
        if little {
            u64::from_le_bytes(bytes[off..off + 8].try_into().unwrap_or([0; 8]))
        } else {
            u64::from_be_bytes(bytes[off..off + 8].try_into().unwrap_or([0; 8]))
        }
    };

    let e_shoff = read_u64(40) as usize;
    let e_shentsize = read_u16(58) as usize;
    let e_shnum = read_u16(60) as usize;
    let e_shstrndx = read_u16(62) as usize;
    if e_shoff == 0 || e_shentsize < 64 || e_shnum == 0 {
        return Err(ElfError::Format("no section headers".into()));
    }

    let sh_name = |idx: usize| -> usize { e_shoff + idx * e_shentsize };
    let shstr_off = read_u64(sh_name(e_shstrndx) + 24) as usize;
    let shstr_size = read_u64(sh_name(e_shstrndx) + 32) as usize;
    if shstr_off + shstr_size > bytes.len() {
        return Err(ElfError::Format("shstrtab out of range".into()));
    }
    let shstr = &bytes[shstr_off..shstr_off + shstr_size];

    let section_name = |name_off: u32| -> String {
        let start = name_off as usize;
        if start >= shstr.len() {
            return String::new();
        }
        shstr[start..]
            .iter()
            .take_while(|b| **b != 0)
            .map(|b| *b as char)
            .collect()
    };

    let mut symtab: Option<(usize, usize, usize)> = None; // offset, size, entsize
    let mut strtab_off = 0usize;
    let mut strtab_size = 0usize;
    let mut dynsym: Option<(usize, usize, usize)> = None;
    let mut dynstr_off = 0usize;
    let mut dynstr_size = 0usize;

    for i in 0..e_shnum {
        let base = sh_name(i);
        if base + 40 > bytes.len() {
            break;
        }
        let name = section_name(read_u32(base));
        let sh_type = read_u32(base + 4);
        let offset = read_u64(base + 24) as usize;
        let size = read_u64(base + 32) as usize;
        let entsize = read_u64(base + 56) as usize;
        let link = read_u32(base + 40) as usize;
        match name.as_str() {
            ".symtab" if sh_type == 2 => {
                symtab = Some((offset, size, if entsize == 0 { 24 } else { entsize }));
                // link → strtab
                let sbase = sh_name(link);
                strtab_off = read_u64(sbase + 24) as usize;
                strtab_size = read_u64(sbase + 32) as usize;
            }
            ".dynsym" if sh_type == 11 => {
                dynsym = Some((offset, size, if entsize == 0 { 24 } else { entsize }));
                let sbase = sh_name(link);
                dynstr_off = read_u64(sbase + 24) as usize;
                dynstr_size = read_u64(sbase + 32) as usize;
            }
            _ => {}
        }
    }

    let mut map = HashMap::new();
    let mut load_syms = |table: (usize, usize, usize), stroff: usize, strsize: usize| {
        let (offset, size, entsize) = table;
        if offset + size > bytes.len() || stroff + strsize > bytes.len() || entsize == 0 {
            return;
        }
        let strs = &bytes[stroff..stroff + strsize];
        let count = size / entsize;
        for i in 0..count {
            let e = offset + i * entsize;
            if e + 24 > bytes.len() {
                break;
            }
            let st_name = read_u32(e) as usize;
            let st_info = bytes[e + 4];
            let st_value = read_u64(e + 8);
            let st_size = read_u64(e + 16);
            let st_type = st_info & 0xf;
            if st_value == 0 || (st_type != 1 && st_type != 2) {
                // NOTYPE(0) skipped; OBJECT(1) / FUNC(2) kept.
                if st_type != 1 && st_type != 2 {
                    continue;
                }
                if st_value == 0 {
                    continue;
                }
            }
            if st_name >= strs.len() {
                continue;
            }
            let name: String = strs[st_name..]
                .iter()
                .take_while(|b| **b != 0)
                .map(|b| *b as char)
                .collect();
            if name.is_empty() || name.starts_with('$') {
                continue;
            }
            let bare = name.split("@@").next().unwrap_or(&name);
            let bare = bare.split('@').next().unwrap_or(bare).to_string();
            map.entry(bare.clone()).or_insert(SymbolAddress {
                name: bare,
                address: st_value,
                size: st_size,
            });
        }
    };

    if let Some(table) = dynsym {
        load_syms(table, dynstr_off, dynstr_size);
    }
    if let Some(table) = symtab {
        load_syms(table, strtab_off, strtab_size);
    }
    if map.is_empty() {
        return Err(ElfError::Format("no resolvable symbols".into()));
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    use tempfile::TempDir;

    #[test]
    fn resolves_symbols_from_compiled_binary() {
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("sym.c");
        let bin = dir.path().join("sym.bin");
        std::fs::write(
            &src,
            r#"
            #include <stdlib.h>
            __attribute__((noinline)) void *probe_alloc(size_t n) { return malloc(n); }
            int main(void) { return probe_alloc(8) == 0; }
            "#,
        )
        .unwrap();
        let status = Command::new("gcc")
            .args([
                "-O0",
                "-g",
                src.to_str().unwrap(),
                "-o",
                bin.to_str().unwrap(),
            ])
            .status()
            .expect("gcc");
        assert!(status.success());
        let sym = resolve_symbol(&bin, "probe_alloc").expect("probe_alloc");
        assert!(sym.address > 0);
    }
}
