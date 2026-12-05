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

#[cfg(kani)]
mod kani_proofs {
    use std::ptr;

    use crate::capi::{hg_call_with_handler, hg_free};

    fn echo_handler(input: &[u8]) -> Vec<u8> {
        input.to_vec()
    }

    #[kani::proof]
    fn prove_null_out_len_is_safe() {
        let buf = [1u8, 2, 3];
        // SAFETY: `out_len` is null; `hg_call_with_handler` must return null without dereferencing.
        let out = unsafe { hg_call_with_handler(buf.as_ptr(), 3, ptr::null_mut(), echo_handler) };
        assert!(out.is_null());
    }

    #[kani::proof]
    fn prove_oversized_request_len_zeroes_out_len() {
        let buf = [1u8];
        let mut out_len: u64 = 99;
        let bad_len = (isize::MAX as u64).saturating_add(1);
        // SAFETY: `out_len` is a valid writable stack pointer; oversized length must fail closed.
        let out =
            unsafe { hg_call_with_handler(buf.as_ptr(), bad_len, &mut out_len, echo_handler) };
        assert!(out.is_null());
        assert_eq!(out_len, 0);
    }

    #[kani::proof]
    fn prove_null_or_zero_request_roundtrips_cleanly() {
        let mut out_len: u64 = 123;
        // SAFETY: `request` is null with zero length; `out_len` is a valid stack pointer.
        let ptr = unsafe { hg_call_with_handler(ptr::null(), 0, &mut out_len, echo_handler) };
        assert_eq!(out_len, 0);
        // SAFETY: `ptr` and `out_len` came directly from `hg_call_with_handler`.
        unsafe { hg_free(ptr, out_len) };
    }

    #[kani::proof]
    fn prove_hg_free_null_and_zero_len_are_safe() {
        // SAFETY: freeing null is explicitly defined as a safe no-op.
        unsafe { hg_free(ptr::null_mut(), 0) };
        unsafe { hg_free(ptr::null_mut(), u64::MAX) };
    }

    #[kani::proof]
    fn prove_roundtrip_alloc_and_free() {
        let len: usize = kani::any();
        kani::assume(len <= 32);
        let input = vec![0x42u8; len];
        let mut out_len: u64 = 0;
        // SAFETY: `input` is valid for `len` bytes and `out_len` is a valid stack pointer.
        let ptr =
            unsafe { hg_call_with_handler(input.as_ptr(), len as u64, &mut out_len, echo_handler) };
        assert_eq!(out_len as usize, len);
        // SAFETY: `ptr` and `out_len` came directly from `hg_call_with_handler`.
        unsafe { hg_free(ptr, out_len) };
    }

    #[kani::proof]
    fn prove_roundtrip_preserves_arbitrary_bytes() {
        let len: usize = kani::any();
        kani::assume(len <= 16);
        let input: Vec<u8> = (0..len).map(|_| kani::any()).collect();
        let mut out_len: u64 = 0;
        // SAFETY: `input` is valid for `len` bytes and `out_len` is a valid stack pointer.
        let ptr =
            unsafe { hg_call_with_handler(input.as_ptr(), len as u64, &mut out_len, echo_handler) };
        assert!(!ptr.is_null());
        assert_eq!(out_len as usize, len);
        // SAFETY: `ptr` is valid for `out_len` bytes returned by `hg_call_with_handler`.
        let roundtrip = unsafe { std::slice::from_raw_parts(ptr, out_len as usize) };
        assert_eq!(roundtrip, input.as_slice());
        // SAFETY: `ptr` and `out_len` came directly from `hg_call_with_handler`.
        unsafe { hg_free(ptr, out_len) };
    }
}
