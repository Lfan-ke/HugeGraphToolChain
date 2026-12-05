// Licensed to the Apache Software Foundation (ASF) under one or more
// contributor license agreements.  See the NOTICE file distributed with
// this work for additional information regarding copyright ownership.
// The ASF licenses this file to You under the Apache License, Version 2.0
// (the "License"); you may not use this file except in compliance with
// the License.  You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Just enough of the zip format to read and write one shard.
//!
//! The Java tool stores each batch as a zip with a single entry, and the
//! `zip` crate that would do this for us only fixes a set of extraction
//! vulnerabilities in 9.0, which is far ahead of what this workspace can take.
//! Extraction is not something a backup reader should do anyway — an archive is
//! untrusted input, and unpacking it to disk is exactly the attack the
//! advisories describe.
//!
//! So this module reads entries into memory and writes one entry out, and
//! nothing else: no extraction, no permissions, no symlinks. It is a hundred
//! and fifty lines against a dependency that would need an exception list, and
//! the format is stable and frozen, which is what makes writing it a reasonable
//! trade.

use std::io::{Read, Write};

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use hugegraph_common::{Error, ErrorKind, Result};

const LOCAL_HEADER: u32 = 0x0403_4b50;
const CENTRAL_HEADER: u32 = 0x0201_4b50;
const END_OF_DIRECTORY: u32 = 0x0605_4b50;

/// The compression methods a shard may use.
const STORED: u16 = 0;
const DEFLATED: u16 = 8;

/// Reads every file entry of an archive, decompressed.
pub fn read_entries(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    let end = find_end(bytes)?;
    let count = u16_at(bytes, end + 10)? as usize;
    let mut offset = u32_at(bytes, end + 16)? as usize;

    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        if u32_at(bytes, offset)? != CENTRAL_HEADER {
            return Err(Error::new(ErrorKind::Codec, "corrupt zip directory"));
        }
        let method = u16_at(bytes, offset + 10)?;
        let compressed = u32_at(bytes, offset + 20)? as usize;
        let name_len = u16_at(bytes, offset + 28)? as usize;
        let extra_len = u16_at(bytes, offset + 30)? as usize;
        let comment_len = u16_at(bytes, offset + 32)? as usize;
        let local = u32_at(bytes, offset + 42)? as usize;
        let name = String::from_utf8_lossy(slice(bytes, offset + 46, name_len)?).into_owned();

        // The local header repeats the name and extra fields, and its lengths
        // are the ones that decide where the payload starts: a streaming writer
        // may put a data descriptor here instead of the sizes.
        if u32_at(bytes, local)? != LOCAL_HEADER {
            return Err(Error::new(ErrorKind::Codec, "corrupt zip entry"));
        }
        let local_name = u16_at(bytes, local + 26)? as usize;
        let local_extra = u16_at(bytes, local + 28)? as usize;
        let start = local + 30 + local_name + local_extra;
        let payload = slice(bytes, start, compressed)?;

        let data = match method {
            STORED => payload.to_vec(),
            DEFLATED => {
                let mut data = Vec::new();
                DeflateDecoder::new(payload)
                    .read_to_end(&mut data)
                    .map_err(|err| {
                        Error::new(ErrorKind::Codec, format!("cannot inflate shard: {err}"))
                    })?;
                data
            }
            other => {
                return Err(Error::new(
                    ErrorKind::Codec,
                    format!("unsupported zip method {other}"),
                ));
            }
        };
        out.push((name, data));
        offset += 46 + name_len + extra_len + comment_len;
    }
    Ok(out)
}

/// Builds an archive with a single deflated entry, as the Java tool writes it.
pub fn write_entry(name: &str, data: &[u8]) -> Result<Vec<u8>> {
    let name = name.as_bytes();
    if name.len() > u16::MAX as usize || data.len() > u32::MAX as usize {
        return Err(Error::new(
            ErrorKind::Validation,
            "shard is too large for one zip",
        ));
    }

    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(data)
        .map_err(|e| Error::new(ErrorKind::Io, e.to_string()).with_source(e))?;
    let deflated = encoder
        .finish()
        .map_err(|e| Error::new(ErrorKind::Io, e.to_string()).with_source(e))?;

    let mut crc = flate2::Crc::new();
    crc.update(data);
    let crc = crc.sum();

    let mut out = Vec::with_capacity(deflated.len() + name.len() + 128);
    let local_offset = 0u32;

    // Local file header, sizes included, so no data descriptor is needed.
    out.extend_from_slice(&LOCAL_HEADER.to_le_bytes());
    out.extend_from_slice(&20u16.to_le_bytes()); // version needed
    out.extend_from_slice(&0u16.to_le_bytes()); // flags
    out.extend_from_slice(&DEFLATED.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // time
    out.extend_from_slice(&0x0021u16.to_le_bytes()); // date: 1980-01-01
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&(deflated.len() as u32).to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&(name.len() as u16).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // extra
    out.extend_from_slice(name);
    out.extend_from_slice(&deflated);

    let directory_offset = out.len() as u32;
    out.extend_from_slice(&CENTRAL_HEADER.to_le_bytes());
    out.extend_from_slice(&20u16.to_le_bytes()); // version made by
    out.extend_from_slice(&20u16.to_le_bytes()); // version needed
    out.extend_from_slice(&0u16.to_le_bytes()); // flags
    out.extend_from_slice(&DEFLATED.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // time
    out.extend_from_slice(&0x0021u16.to_le_bytes()); // date
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&(deflated.len() as u32).to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&(name.len() as u16).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // extra
    out.extend_from_slice(&0u16.to_le_bytes()); // comment
    out.extend_from_slice(&0u16.to_le_bytes()); // disk
    out.extend_from_slice(&0u16.to_le_bytes()); // internal attributes
    out.extend_from_slice(&0u32.to_le_bytes()); // external attributes
    out.extend_from_slice(&local_offset.to_le_bytes());
    out.extend_from_slice(name);

    let directory_size = out.len() as u32 - directory_offset;
    out.extend_from_slice(&END_OF_DIRECTORY.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // this disk
    out.extend_from_slice(&0u16.to_le_bytes()); // directory disk
    out.extend_from_slice(&1u16.to_le_bytes()); // entries on this disk
    out.extend_from_slice(&1u16.to_le_bytes()); // entries
    out.extend_from_slice(&directory_size.to_le_bytes());
    out.extend_from_slice(&directory_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment

    Ok(out)
}

/// Locates the end-of-directory record, which is at the tail and of variable
/// length because of the optional comment.
fn find_end(bytes: &[u8]) -> Result<usize> {
    let shortest = 22;
    if bytes.len() < shortest {
        return Err(Error::new(ErrorKind::Codec, "zip is too short"));
    }
    let limit = bytes.len().saturating_sub(shortest + u16::MAX as usize);
    for at in (limit..=bytes.len() - shortest).rev() {
        if u32_at(bytes, at).ok() == Some(END_OF_DIRECTORY) {
            return Ok(at);
        }
    }
    Err(Error::new(ErrorKind::Codec, "zip has no directory"))
}

fn slice(bytes: &[u8], at: usize, len: usize) -> Result<&[u8]> {
    bytes
        .get(at..at + len)
        .ok_or_else(|| Error::new(ErrorKind::Codec, "zip entry is truncated"))
}

fn u16_at(bytes: &[u8], at: usize) -> Result<u16> {
    let slice = slice(bytes, at, 2)?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn u32_at(bytes: &[u8], at: usize) -> Result<u32> {
    let slice = slice(bytes, at, 4)?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_one_entry() {
        let data = br#"{"vertices": [{"id": "p0", "label": "person"}]}"#;
        let archive = write_entry("vertices0", data).expect("write");
        let entries = read_entries(&archive).expect("read");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].0, "vertices0");
        assert_eq!(entries[0].1, data);
    }

    /// A stored entry, which is what a writer without compression produces.
    #[test]
    fn reads_a_stored_entry() {
        let data = b"{\"vertices\": []}";
        let name = b"vertices0";

        let mut out = Vec::new();
        out.extend_from_slice(&LOCAL_HEADER.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&STORED.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0x0021u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(data);

        let directory = out.len() as u32;
        out.extend_from_slice(&CENTRAL_HEADER.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&STORED.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0x0021u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(name);

        let size = out.len() as u32 - directory;
        out.extend_from_slice(&END_OF_DIRECTORY.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&directory.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());

        let entries = read_entries(&out).expect("read");
        assert_eq!(entries[0].1, data);
    }
}
