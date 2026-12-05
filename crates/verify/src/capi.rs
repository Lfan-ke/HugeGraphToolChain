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

/// Executes a request envelope via the C ABI bridge.
///
/// # Safety
///
/// - `out_len` must be a valid writable pointer to `u64` (or null, in which case null is returned).
/// - When `request_len > 0` and `request` is non-null, `request` must be readable for `request_len` bytes.
/// - Any non-null returned pointer must be released exactly once via [`hg_free`] with the length written to `*out_len`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hg_call(
    request: *const u8,
    request_len: u64,
    out_len: *mut u64,
) -> *mut u8 {
    // SAFETY: Caller upholds the C-ABI pointer contract documented on `hg_call`.
    unsafe { hg_call_with_handler(request, request_len, out_len, crate::call) }
}

/// Executes a request envelope using a custom handler (shared by tests and formal verification).
///
/// # Safety
///
/// Same preconditions as [`hg_call`].
pub unsafe fn hg_call_with_handler(
    request: *const u8,
    request_len: u64,
    out_len: *mut u64,
    handler: fn(&[u8]) -> Vec<u8>,
) -> *mut u8 {
    if out_len.is_null() {
        return ptr::null_mut();
    }

    let len_usize = match usize::try_from(request_len) {
        Ok(n) if n <= isize::MAX as usize => n,
        _ => {
            // SAFETY: `out_len` was checked non-null and caller guarantees it is writable.
            unsafe { *out_len = 0 };
            return ptr::null_mut();
        }
    };

    let input = if request.is_null() || len_usize == 0 {
        &[][..]
    } else {
        // SAFETY: `request` is non-null, `len_usize <= isize::MAX`, and caller guarantees readability.
        unsafe { slice::from_raw_parts(request, len_usize) }
    };

    let response = handler(input);
    let resp_len = response.len() as u64;
    let boxed = response.into_boxed_slice();
    // SAFETY: `out_len` was checked non-null and caller guarantees it is writable.
    unsafe { *out_len = resp_len };
    Box::into_raw(boxed) as *mut u8
}

/// Releases a buffer returned by [`hg_call`] or [`hg_call_with_handler`].
///
/// # Safety
///
/// `buffer` must be either null or a pointer returned by [`hg_call`] with the exact `len`
/// written to `*out_len`, and must not be freed more than once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hg_free(buffer: *mut u8, len: u64) {
    if buffer.is_null() {
        return;
    }
    let Ok(len_usize) = usize::try_from(len) else {
        return;
    };
    let slice_ptr = ptr::slice_from_raw_parts_mut(buffer, len_usize);
    // SAFETY: `slice_ptr` reconstructs the exact `Box<[u8]>` leaked by `Box::into_raw`.
    let _ = unsafe { Box::from_raw(slice_ptr) };
}
