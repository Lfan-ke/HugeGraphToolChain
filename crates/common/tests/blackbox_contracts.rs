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

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use hugegraph_common::{
    Clock, CompressionCodec, Error, ErrorKind, FakeClock, RelPath, RetryPolicy, SecretString,
    SystemClock, blake3_hex, fingerprint_file, parse_properties, write_atomic,
};

#[test]
fn error_carries_diagnostic_context_and_retry_semantics() {
    let err = Error::new(ErrorKind::Validation, "bad age")
        .with_file("person.csv")
        .with_field("age")
        .with_value("abc")
        .with_status(400)
        .with_server_code(1001);
    let rendered = err.to_string();
    assert!(rendered.contains("person.csv"));
    assert!(rendered.contains("age"));
    assert!(rendered.contains("abc"));
    assert!(rendered.contains("400"));
    assert!(rendered.contains("1001"));
    assert!(!err.is_retryable());

    assert!(Error::new(ErrorKind::RateLimited, "429").is_retryable());
    assert!(
        Error::new(ErrorKind::Server, "503")
            .with_status(503)
            .is_retryable()
    );
}

#[test]
fn secret_string_redacts_in_debug_display_and_json() {
    let secret = SecretString::new("top-secret-password");
    assert_eq!(format!("{secret:?}"), "SecretString([REDACTED])");
    assert_eq!(format!("{secret}"), "[REDACTED]");
    let json = serde_json::to_string(&secret).unwrap();
    assert_eq!(json, "\"[REDACTED]\"");
    assert_eq!(secret.expose(), "top-secret-password");
}

#[test]
fn fake_clock_and_retry_backoff_cap() {
    let clock = FakeClock::new(1_000);
    clock.advance(Duration::from_millis(250));
    assert_eq!(clock.now_millis(), 1_250);
    assert_eq!(clock.monotonic_ms(), 1_250);
    assert_eq!(clock.now(), UNIX_EPOCH + Duration::from_millis(1_250));

    let sys = SystemClock;
    let t0 = sys.monotonic_ms();
    let t1 = sys.monotonic_ms();
    assert!(t1 >= t0);
    assert!(sys.now() > UNIX_EPOCH);

    let policy = RetryPolicy {
        max_attempts: 5,
        initial_backoff: Duration::from_millis(50),
        max_backoff: Duration::from_millis(120),
    };
    assert_eq!(policy.backoff_for_attempt(0), Duration::from_millis(50));
    assert_eq!(policy.backoff_for_attempt(1), Duration::from_millis(100));
    assert_eq!(policy.backoff_for_attempt(2), Duration::from_millis(120));

    let calls = AtomicUsize::new(0);
    let err = futures::executor::block_on(policy.run(
        async |_| {
            calls.fetch_add(1, Ordering::SeqCst);
            Err::<(), _>(Error::new(ErrorKind::Validation, "non-retryable"))
        },
        async |_| {},
    ))
    .unwrap_err();
    assert_eq!(err.kind, ErrorKind::Validation);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn atomic_fs_compression_relpath_and_properties() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("nested").join("data.bin");
    let raw = b"hugegraph-common-blackbox";
    let gz = CompressionCodec::Gzip.compress(raw).unwrap();
    write_atomic(&target, &gz).unwrap();

    let fp = fingerprint_file(&target).unwrap();
    assert_eq!(fp, blake3_hex(&gz));
    assert_eq!(
        CompressionCodec::Gzip
            .decompress(&std::fs::read(&target).unwrap())
            .unwrap(),
        raw
    );

    assert!(RelPath::parse("a/b/c.json").is_ok());
    assert!(RelPath::parse("a/../b").is_err());
    assert!(RelPath::parse("/abs/path").is_err());

    let props = parse_properties("k1=v1\nk2: v2\nk3=hello\\u0021\n").unwrap();
    assert_eq!(props["k1"], "v1");
    assert_eq!(props["k2"], "v2");
    assert_eq!(props["k3"], "hello!");
}

#[test]
fn cancelled_error_is_not_retryable_and_zstd_roundtrips() {
    let cancelled = Error::new(ErrorKind::Cancelled, "interrupted");
    assert!(!cancelled.is_retryable());
    assert!(CompressionCodec::None.compress(b"abc").unwrap() == b"abc");
    assert!(CompressionCodec::Gzip.decompress(b"not-gzip").is_err());

    #[cfg(feature = "zstd")]
    {
        let compressed = CompressionCodec::Zstd.compress(b"zstd-payload").unwrap();
        let restored = CompressionCodec::Zstd.decompress(&compressed).unwrap();
        assert_eq!(restored, b"zstd-payload");
        assert!(CompressionCodec::Zstd.decompress(b"bad-zstd").is_err());
    }

    let policy = RetryPolicy {
        max_attempts: 3,
        initial_backoff: Duration::from_millis(1),
        max_backoff: Duration::from_millis(2),
    };
    let attempts = AtomicUsize::new(0);
    let ok = futures::executor::block_on(policy.run(
        async |_| {
            let n = attempts.fetch_add(1, Ordering::SeqCst);
            if n == 0 {
                Err(Error::new(ErrorKind::RateLimited, "429"))
            } else {
                Ok("ok")
            }
        },
        async |_| {},
    ))
    .unwrap();
    assert_eq!(ok, "ok");
    assert_eq!(attempts.load(Ordering::SeqCst), 2);

    let fp_dir = std::env::temp_dir().join(format!("ospp-common-atomic-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&fp_dir);
    let nested = fp_dir.join("sub").join("data.txt");
    hugegraph_common::write_atomic(&nested, b"hello-atomic").unwrap();
    hugegraph_common::write_atomic(&nested, b"hello-atomic-2").unwrap();
    let fp = hugegraph_common::fingerprint_file(&nested).unwrap();
    assert_eq!(fp, hugegraph_common::blake3_hex(b"hello-atomic-2"));
    assert!(hugegraph_common::fingerprint_file(fp_dir.join("missing.txt")).is_err());

    let sec = hugegraph_common::SecretString::new("top-secret");
    assert_eq!(sec.expose(), "top-secret");
    assert_eq!(format!("{sec}"), "[REDACTED]");
    assert_eq!(format!("{sec:?}"), "SecretString([REDACTED])");
    let _ = hugegraph_common::CompressionCodec::None
        .compress(b"abc")
        .unwrap();
    let _ = hugegraph_common::CompressionCodec::None
        .decompress(b"abc")
        .unwrap();

    let _ = std::fs::remove_dir_all(&fp_dir);
}
