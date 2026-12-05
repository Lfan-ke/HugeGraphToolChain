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
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use std::ptr;
use std::slice;

use hugegraph_ffi::capi::{hg_call_with_handler, hg_free};

fn echo(input: &[u8]) -> Vec<u8> {
    if input.is_empty() {
        b"{}".to_vec()
    } else {
        input.to_vec()
    }
}

fn empty_handler(_input: &[u8]) -> Vec<u8> {
    Vec::new()
}

#[test]
fn null_out_len_returns_null_without_deref() {
    let payload = br#"{"op":"version"}"#;
    // SAFETY: `out_len` is null; `hg_call_with_handler` must return null without dereferencing.
    let out = unsafe {
        hg_call_with_handler(
            payload.as_ptr(),
            payload.len() as u64,
            ptr::null_mut(),
            echo,
        )
    };
    assert!(out.is_null());
}

#[test]
fn oversized_length_returns_null_and_zeroes_out_len() {
    let mut out_len = 99u64;
    // SAFETY: `out_len` is a valid stack pointer; oversized length must fail closed.
    let out = unsafe { hg_call_with_handler(ptr::null(), u64::MAX, &mut out_len, echo) };
    assert!(out.is_null());
    assert_eq!(out_len, 0);
}

#[test]
fn null_request_with_zero_length_roundtrips_and_frees_cleanly() {
    let mut out_len = 0u64;
    // SAFETY: `request` is null with zero length and `out_len` is writable.
    let out = unsafe { hg_call_with_handler(ptr::null(), 0, &mut out_len, echo) };
    assert!(!out.is_null());
    // SAFETY: `out` is valid for `out_len` bytes until `hg_free`.
    let slice = unsafe { slice::from_raw_parts(out, out_len as usize) };
    assert_eq!(slice, b"{}");
    // SAFETY: `out` and `out_len` came from `hg_call_with_handler` and are freed once.
    unsafe { hg_free(out, out_len) };
}

#[test]
fn valid_buffer_roundtrips_and_null_free_is_noop() {
    let payload = br#"{"op":"gremlin","script":"1+1"}"#;
    let mut out_len = 0u64;
    // SAFETY: `payload` is valid for its length and `out_len` is writable.
    let out =
        unsafe { hg_call_with_handler(payload.as_ptr(), payload.len() as u64, &mut out_len, echo) };
    assert!(!out.is_null());
    // SAFETY: `out` is valid for `out_len` bytes until `hg_free`.
    let slice = unsafe { slice::from_raw_parts(out, out_len as usize) };
    assert_eq!(slice, payload);
    // SAFETY: `out` and `out_len` came from `hg_call_with_handler` and are freed once.
    unsafe { hg_free(out, out_len) };
    // SAFETY: freeing null is a documented no-op.
    unsafe { hg_free(ptr::null_mut(), 0) };
}

#[test]
fn empty_response_alloc_and_free_under_miri() {
    let payload = b"x";
    let mut out_len = 123u64;
    // SAFETY: `payload` is valid for its length and `out_len` is writable.
    let out = unsafe {
        hg_call_with_handler(
            payload.as_ptr(),
            payload.len() as u64,
            &mut out_len,
            empty_handler,
        )
    };
    assert!(!out.is_null());
    assert_eq!(out_len, 0);
    // SAFETY: `out` and `out_len` came from `hg_call_with_handler` and are freed once.
    unsafe { hg_free(out, out_len) };
}
