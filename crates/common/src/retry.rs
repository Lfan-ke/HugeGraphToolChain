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

use std::future::Future;
use std::time::Duration;

use crate::error::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    pub max_attempts: usize,
    pub initial_backoff: Duration,
    pub max_backoff: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_attempts: 3,
            initial_backoff: Duration::from_millis(100),
            max_backoff: Duration::from_secs(5),
        }
    }
}

impl RetryPolicy {
    pub fn backoff_for_attempt(&self, attempt_index: usize) -> Duration {
        let shift = u32::try_from(attempt_index).unwrap_or(31).min(31);
        let factor = 1u32.checked_shl(shift).unwrap_or(u32::MAX);
        self.initial_backoff
            .saturating_mul(factor)
            .min(self.max_backoff)
    }

    pub async fn run<T, Op, Sleep>(&self, mut op: Op, mut sleep: Sleep) -> Result<T, Error>
    where
        Op: AsyncFnMut(usize) -> Result<T, Error>,
        Sleep: AsyncFnMut(Duration),
    {
        let attempts = self.max_attempts.max(1);
        for idx in 0..attempts {
            match op(idx).await {
                Ok(val) => return Ok(val),
                Err(err) if err.is_retryable() && idx + 1 < attempts => {
                    sleep(self.backoff_for_attempt(idx)).await;
                }
                Err(err) => return Err(err),
            }
        }
        unreachable!("attempts >= 1 guarantees loop returns")
    }

    pub async fn run_boxed<T, F, Fut, S, SFut>(&self, mut op: F, mut sleep: S) -> Result<T, Error>
    where
        F: FnMut(usize) -> Fut,
        Fut: Future<Output = Result<T, Error>>,
        S: FnMut(Duration) -> SFut,
        SFut: Future<Output = ()>,
    {
        self.run(async |idx| op(idx).await, async |d| sleep(d).await)
            .await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::error::ErrorKind;

    #[test]
    fn retries_retryable_errors_then_succeeds() {
        let policy = RetryPolicy {
            max_attempts: 3,
            initial_backoff: Duration::from_millis(10),
            max_backoff: Duration::from_millis(50),
        };
        let calls = AtomicUsize::new(0);
        let sleeps = AtomicUsize::new(0);

        let res = futures::executor::block_on(policy.run(
            async |_| {
                let n = calls.fetch_add(1, Ordering::SeqCst);
                if n < 2 {
                    Err(Error::new(ErrorKind::Timeout, "transient"))
                } else {
                    Ok(42)
                }
            },
            async |_| {
                sleeps.fetch_add(1, Ordering::SeqCst);
            },
        ));
        assert_eq!(res.unwrap(), 42);
        assert_eq!(calls.load(Ordering::SeqCst), 3);
        assert_eq!(sleeps.load(Ordering::SeqCst), 2);
    }
}
