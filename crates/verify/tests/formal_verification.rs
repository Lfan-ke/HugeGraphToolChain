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

fn echo_handler(input: &[u8]) -> Vec<u8> {
    input.to_vec()
}

#[test]
fn bolero_null_out_len_fails_closed() {
    bolero::check!()
        .with_generator(bolero::produce::<Vec<u8>>().with().len(0usize..=16))
        .for_each(|input| {
            // SAFETY: `out_len` is null; `hg_call_with_handler` must return null without dereferencing.
            let out = unsafe {
                hg_call_with_handler(
                    input.as_ptr(),
                    input.len() as u64,
                    ptr::null_mut(),
                    echo_handler,
                )
            };
            assert!(out.is_null());
        });
}

#[test]
fn bolero_oversized_len_zeroes_out_len() {
    let min_bad = (isize::MAX as u64).saturating_add(1);
    bolero::check!()
        .with_generator(min_bad..=u64::MAX)
        .for_each(|&bad_len| {
            let buf = [1u8];
            let mut out_len: u64 = 77;
            // SAFETY: `out_len` is a valid writable stack pointer; oversized `request_len` must fail closed.
            let out =
                unsafe { hg_call_with_handler(buf.as_ptr(), bad_len, &mut out_len, echo_handler) };
            assert!(out.is_null());
            assert_eq!(out_len, 0);
        });
}

#[test]
fn bolero_roundtrip_alloc_and_free_preserves_bytes() {
    bolero::check!()
        .with_generator(bolero::produce::<Vec<u8>>().with().len(0usize..=16))
        .for_each(|input| {
            let mut out_len: u64 = 0;
            // SAFETY: `input` is valid for `input.len()` bytes and `out_len` is writable.
            let out = unsafe {
                hg_call_with_handler(
                    input.as_ptr(),
                    input.len() as u64,
                    &mut out_len,
                    echo_handler,
                )
            };
            assert!(!out.is_null());
            assert_eq!(out_len as usize, input.len());
            // SAFETY: `out` is valid for `out_len` bytes until `hg_free`.
            let got = unsafe { slice::from_raw_parts(out, out_len as usize) };
            assert_eq!(got, input.as_slice());
            // SAFETY: `out` and `out_len` were returned by `hg_call_with_handler` and freed once.
            unsafe { hg_free(out, out_len) };
        });
}

#[test]
fn bolero_free_null_is_safe_for_any_len() {
    bolero::check!().with_type::<u64>().for_each(|&len| {
        // SAFETY: freeing null is defined as a safe no-op regardless of `len`.
        unsafe { hg_free(ptr::null_mut(), len) };
    });
}

#[cfg(not(kani))]
#[test]
fn loom_concurrent_ffi_buffer_handoff_frees_once() {
    use loom::sync::Arc;
    use loom::sync::atomic::{AtomicBool, Ordering};
    use loom::thread;

    loom::model(|| {
        let freed = Arc::new(AtomicBool::new(false));
        let payload = b"{\"op\":\"version\"}";
        let mut out_len: u64 = 0;
        // SAFETY: `payload` is valid for its length and `out_len` is writable.
        let ptr_addr = unsafe {
            hg_call_with_handler(
                payload.as_ptr(),
                payload.len() as u64,
                &mut out_len,
                echo_handler,
            )
        } as usize;

        let freed_worker = Arc::clone(&freed);
        let worker = thread::spawn(move || {
            if !freed_worker.swap(true, Ordering::AcqRel) {
                // SAFETY: `AtomicBool::swap` guarantees exactly one thread frees `ptr_addr`.
                unsafe { hg_free(ptr_addr as *mut u8, out_len) };
            }
        });

        if !freed.swap(true, Ordering::AcqRel) {
            // SAFETY: `AtomicBool::swap` guarantees exactly one thread frees `ptr_addr`.
            unsafe { hg_free(ptr_addr as *mut u8, out_len) };
        }
        worker.join().unwrap();
        assert!(freed.load(Ordering::Acquire));
    });
}

#[cfg(not(kani))]
#[test]
fn loom_singleflight_token_refresh_executes_login_once() {
    use loom::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
    use loom::sync::{Arc, Mutex};
    use loom::thread;

    loom::model(|| {
        let token_epoch = Arc::new(AtomicU64::new(0));
        let refresh_lock = Arc::new(Mutex::new(()));
        let login_calls = Arc::new(AtomicUsize::new(0));

        let spawn_caller =
            |epoch: Arc<AtomicU64>, lock: Arc<Mutex<()>>, calls: Arc<AtomicUsize>| {
                thread::spawn(move || {
                    let seen = epoch.load(Ordering::Acquire);
                    if seen == 0 {
                        let _guard = lock.lock().unwrap();
                        if epoch.load(Ordering::Acquire) == 0 {
                            calls.fetch_add(1, Ordering::SeqCst);
                            epoch.store(1, Ordering::Release);
                        }
                    }
                    assert_eq!(epoch.load(Ordering::Acquire), 1);
                })
            };

        let t1 = spawn_caller(
            Arc::clone(&token_epoch),
            Arc::clone(&refresh_lock),
            Arc::clone(&login_calls),
        );
        let t2 = spawn_caller(
            Arc::clone(&token_epoch),
            Arc::clone(&refresh_lock),
            Arc::clone(&login_calls),
        );
        t1.join().unwrap();
        t2.join().unwrap();
        assert_eq!(login_calls.load(Ordering::SeqCst), 1);
    });
}

#[cfg(not(kani))]
proptest::proptest! {
    #[test]
    fn proptest_hg_call_never_panics_and_emits_json(bytes in proptest::collection::vec(proptest::arbitrary::any::<u8>(), 0..128)) {
        let mut out_len: u64 = 0;
        // SAFETY: `bytes` is valid for `bytes.len()` bytes and `out_len` is writable.
        let out = unsafe {
            hugegraph_ffi::capi::hg_call(bytes.as_ptr(), bytes.len() as u64, &mut out_len)
        };
        assert!(!out.is_null());
        // SAFETY: `out` is valid for `out_len` bytes returned by `hg_call`.
        let slice = unsafe { slice::from_raw_parts(out, out_len as usize) };
        let parsed: serde_json::Value = serde_json::from_slice(slice).unwrap();
        assert!(parsed.is_object());
        // SAFETY: `out` and `out_len` came from `hg_call` and are freed once.
        unsafe { hg_free(out, out_len) };
    }
}
