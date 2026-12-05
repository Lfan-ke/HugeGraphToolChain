// Licensed to the Apache Software Foundation (ASF) under one
// or more contributor license agreements.  See the NOTICE file
// distributed with this work for additional information
// regarding copyright ownership.  The ASF licenses this file
// to you under the Apache License, Version 2.0 (the
// "License"); you may not use this file except in compliance
// with the License.  You may obtain a copy of the License at
//
//   http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing,
// software distributed under the License is distributed on an
// "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
// KIND, either express or implied.  See the License for the
// specific language governing permissions and limitations
// under the License.

use std::io::{Read, Write};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;

use crate::error::{Error, ErrorKind, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompressionCodec {
    #[default]
    None,
    Gzip,
    #[cfg(feature = "zstd")]
    Zstd,
}

impl CompressionCodec {
    pub fn compress(self, input: &[u8]) -> Result<Vec<u8>> {
        match self {
            Self::None => Ok(input.to_vec()),
            Self::Gzip => {
                let mut enc = GzEncoder::new(Vec::new(), Compression::default());
                enc.write_all(input).map_err(|e| {
                    Error::new(ErrorKind::Codec, format!("gzip compress failed: {e}"))
                        .with_source(e)
                })?;
                enc.finish().map_err(|e| {
                    Error::new(ErrorKind::Codec, format!("gzip finish failed: {e}")).with_source(e)
                })
            }
            #[cfg(feature = "zstd")]
            Self::Zstd => zstd::stream::encode_all(input, 3).map_err(|e| {
                Error::new(ErrorKind::Codec, format!("zstd compress failed: {e}")).with_source(e)
            }),
        }
    }

    pub fn decompress(self, input: &[u8]) -> Result<Vec<u8>> {
        match self {
            Self::None => Ok(input.to_vec()),
            Self::Gzip => {
                let mut dec = GzDecoder::new(input);
                let mut out = Vec::new();
                dec.read_to_end(&mut out).map_err(|e| {
                    Error::new(ErrorKind::Codec, format!("gzip decompress failed: {e}"))
                        .with_source(e)
                })?;
                Ok(out)
            }
            #[cfg(feature = "zstd")]
            Self::Zstd => zstd::stream::decode_all(input).map_err(|e| {
                Error::new(ErrorKind::Codec, format!("zstd decompress failed: {e}")).with_source(e)
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gzip_roundtrip() {
        let raw = b"apache hugegraph rust toolchain";
        let compressed = CompressionCodec::Gzip.compress(raw).unwrap();
        let restored = CompressionCodec::Gzip.decompress(&compressed).unwrap();
        assert_eq!(restored, raw);
    }
}
