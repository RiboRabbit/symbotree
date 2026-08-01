//! Dense length-delimited binary encoding of a [`SymbolStream`].
//!
//! This is a compact, prefill-friendly companion to the JSON array contract.
//! Layout (little-endian):
//!
//! ```text
//! magic: b"ST301\0" (6)
//! version: u8 = 1
//! symbol_count: u32
//! repeated Symbol:
//!   op: u8
//!   node_id: u64
//!   depth: u32
//!   named: u8
//!   kind_len: u16 + kind UTF-8
//!   name_len: u16 + name UTF-8 (0 => absent)
//!   hash_len: u16 + hash UTF-8 (0 => absent)
//! ```
//!
//! Not a full protobuf runtime; the field packing is intentionally dense and
//! stable so STREAM-302 can threshold the same byte stream later.

use crate::serialize::{StreamSymbol, SymbolStream};
use crate::IntentOp;
use symbotree_core::{Language, NodeHash};
use thiserror::Error;

const MAGIC: &[u8; 6] = b"ST301\0";
const VERSION: u8 = 1;

#[derive(Debug, Error)]
pub enum DecodeError {
    #[error("symbol stream dense payload too short")]
    Truncated,
    #[error("symbol stream dense magic/version mismatch")]
    BadHeader,
    #[error("unknown intent opcode {0}")]
    BadOpcode(u8),
    #[error("invalid utf-8 in dense symbol stream")]
    Utf8,
}

/// Encode `stream` into the dense binary representation.
pub fn encode_dense(stream: &SymbolStream) -> Vec<u8> {
    let mut out = Vec::with_capacity(64 + stream.symbols.len() * 24);
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    out.extend_from_slice(&(stream.symbols.len() as u32).to_le_bytes());
    for symbol in &stream.symbols {
        out.push(symbol.op as u8);
        out.extend_from_slice(&symbol.node_id.to_le_bytes());
        out.extend_from_slice(&symbol.depth.to_le_bytes());
        out.push(u8::from(symbol.named));
        write_str(&mut out, &symbol.kind);
        match &symbol.name {
            Some(name) => write_str(&mut out, name),
            None => out.extend_from_slice(&0u16.to_le_bytes()),
        }
        match &symbol.hash {
            Some(hash) => write_str(&mut out, hash.as_str()),
            None => out.extend_from_slice(&0u16.to_le_bytes()),
        }
    }
    out
}

/// Decode a payload produced by [`encode_dense`].
pub fn decode_dense(bytes: &[u8]) -> Result<SymbolStream, DecodeError> {
    let mut cursor = 0usize;
    let magic = read_exact(bytes, &mut cursor, 6)?;
    if magic != MAGIC {
        return Err(DecodeError::BadHeader);
    }
    let version = read_u8(bytes, &mut cursor)?;
    if version != VERSION {
        return Err(DecodeError::BadHeader);
    }
    let count = read_u32(bytes, &mut cursor)? as usize;
    let mut symbols = Vec::with_capacity(count);
    for _ in 0..count {
        let op_raw = read_u8(bytes, &mut cursor)?;
        let op = IntentOp::from_u8(op_raw).ok_or(DecodeError::BadOpcode(op_raw))?;
        let node_id = read_u64(bytes, &mut cursor)?;
        let depth = read_u32(bytes, &mut cursor)?;
        let named = read_u8(bytes, &mut cursor)? != 0;
        let kind = read_str(bytes, &mut cursor)?;
        let name = read_optional_str(bytes, &mut cursor)?;
        let hash = read_optional_str(bytes, &mut cursor)?.map(NodeHash);
        symbols.push(StreamSymbol {
            op,
            kind,
            node_id,
            depth,
            named,
            name,
            hash,
        });
    }
    Ok(SymbolStream {
        path: String::new(),
        language: Language::Unknown,
        symbols,
        source_node_count: 0,
    })
}

fn write_str(out: &mut Vec<u8>, value: &str) {
    let bytes = value.as_bytes();
    let len = u16::try_from(bytes.len()).unwrap_or(u16::MAX);
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&bytes[..len as usize]);
}

fn read_exact<'a>(bytes: &'a [u8], cursor: &mut usize, n: usize) -> Result<&'a [u8], DecodeError> {
    let end = cursor.checked_add(n).ok_or(DecodeError::Truncated)?;
    let slice = bytes.get(*cursor..end).ok_or(DecodeError::Truncated)?;
    *cursor = end;
    Ok(slice)
}

fn read_u8(bytes: &[u8], cursor: &mut usize) -> Result<u8, DecodeError> {
    Ok(read_exact(bytes, cursor, 1)?[0])
}

fn read_u16(bytes: &[u8], cursor: &mut usize) -> Result<u16, DecodeError> {
    let raw = read_exact(bytes, cursor, 2)?;
    Ok(u16::from_le_bytes([raw[0], raw[1]]))
}

fn read_u32(bytes: &[u8], cursor: &mut usize) -> Result<u32, DecodeError> {
    let raw = read_exact(bytes, cursor, 4)?;
    Ok(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

fn read_u64(bytes: &[u8], cursor: &mut usize) -> Result<u64, DecodeError> {
    let raw = read_exact(bytes, cursor, 8)?;
    let mut buf = [0u8; 8];
    buf.copy_from_slice(raw);
    Ok(u64::from_le_bytes(buf))
}

fn read_str(bytes: &[u8], cursor: &mut usize) -> Result<String, DecodeError> {
    let len = read_u16(bytes, cursor)? as usize;
    let raw = read_exact(bytes, cursor, len)?;
    std::str::from_utf8(raw)
        .map(str::to_owned)
        .map_err(|_| DecodeError::Utf8)
}

fn read_optional_str(bytes: &[u8], cursor: &mut usize) -> Result<Option<String>, DecodeError> {
    let len = read_u16(bytes, cursor)? as usize;
    if len == 0 {
        return Ok(None);
    }
    let raw = read_exact(bytes, cursor, len)?;
    let s = std::str::from_utf8(raw)
        .map(str::to_owned)
        .map_err(|_| DecodeError::Utf8)?;
    Ok(Some(s))
}
