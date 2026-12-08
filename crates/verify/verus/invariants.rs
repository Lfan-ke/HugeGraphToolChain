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

use vstd::prelude::*;

verus! {

pub open spec fn saturating_mul_spec(a: u64, b: u64) -> u64 {
    let prod: int = (a as int) * (b as int);
    if prod > (u64::MAX as int) {
        u64::MAX
    } else {
        prod as u64
    }
}

pub open spec fn pow2_spec(shift: u32) -> u64
    decreases shift
{
    if shift == 0 {
        1u64
    } else {
        saturating_mul_spec(pow2_spec((shift - 1) as u32), 2u64)
    }
}

pub open spec fn backoff_spec(initial_ms: u64, max_ms: u64, attempt: u32) -> u64 {
    let capped: u32 = if attempt > 31 { 31 } else { attempt };
    let scaled: u64 = saturating_mul_spec(initial_ms, pow2_spec(capped));
    if scaled < max_ms { scaled } else { max_ms }
}

pub proof fn lemma_pow2_positive(shift: u32)
    ensures
        pow2_spec(shift) >= 1,
    decreases shift
{
    if shift > 0 {
        lemma_pow2_positive((shift - 1) as u32);
    }
}

pub proof fn lemma_pow2_monotonic(s1: u32, s2: u32)
    requires
        s1 <= s2,
    ensures
        pow2_spec(s1) <= pow2_spec(s2),
    decreases s2 - s1
{
    if s1 < s2 {
        lemma_pow2_monotonic(s1, (s2 - 1) as u32);
    }
}

pub proof fn lemma_backoff_bounds(initial_ms: u64, max_ms: u64, attempt: u32)
    requires
        initial_ms <= max_ms,
    ensures
        backoff_spec(initial_ms, max_ms, attempt) <= max_ms,
        attempt == 0 ==> backoff_spec(initial_ms, max_ms, attempt) == initial_ms,
{
    let capped: u32 = if attempt > 31 { 31 } else { attempt };
    lemma_pow2_positive(capped);
}

pub proof fn lemma_backoff_monotonic(initial_ms: u64, max_ms: u64, a1: u32, a2: u32)
    requires
        initial_ms <= max_ms,
        a1 <= a2,
    ensures
        backoff_spec(initial_ms, max_ms, a1) <= backoff_spec(initial_ms, max_ms, a2),
{
    let c1: u32 = if a1 > 31 { 31 } else { a1 };
    let c2: u32 = if a2 > 31 { 31 } else { a2 };
    assert(c1 <= c2);
    lemma_pow2_monotonic(c1, c2);
    assert((initial_ms as int) * (pow2_spec(c1) as int) <= (initial_ms as int) * (pow2_spec(c2) as int)) by (nonlinear_arith)
        requires
            pow2_spec(c1) <= pow2_spec(c2),
            initial_ms >= 0;
}

pub proof fn lemma_pow2_upper(shift: u32)
    requires
        shift <= 31,
    ensures
        pow2_spec(shift) <= (1u64 << shift),
    decreases shift
{
    if shift == 0 {
        assert((1u64 << 0u32) == 1u64) by (bit_vector);
    } else {
        let prev: u32 = (shift - 1) as u32;
        lemma_pow2_upper(prev);
        let p: u64 = pow2_spec(prev);
        assert(p <= 0x4000_0000u64 && (p as int) * 2 <= (1u64 << shift)) by (bit_vector)
            requires
                prev < 31,
                shift == (prev + 1) as u32,
                p <= (1u64 << prev);
    }
}

pub fn pow2_u64(shift: u32) -> (res: u64)
    requires
        shift <= 31,
    ensures
        res == pow2_spec(shift),
        res >= 1,
{
    let mut acc: u64 = 1;
    let mut i: u32 = 0;
    while i < shift
        invariant
            0 <= i <= shift,
            shift <= 31,
            acc == pow2_spec(i),
            acc >= 1,
        decreases shift - i
    {
        proof {
            lemma_pow2_upper(i);
            assert(acc <= 0x4000_0000u64) by (bit_vector)
                requires
                    i < 31,
                    acc <= (1u64 << i);
        }
        assert(acc <= 0x4000_0000u64);
        acc = acc * 2;
        i = i + 1;
        assert(saturating_mul_spec(pow2_spec((i - 1) as u32), 2u64) == acc);
    }
    acc
}

pub fn backoff_millis(initial_ms: u64, max_ms: u64, attempt: u32) -> (res: u64)
    requires
        initial_ms <= max_ms,
    ensures
        res == backoff_spec(initial_ms, max_ms, attempt),
        res <= max_ms,
        attempt == 0 ==> res == initial_ms,
{
    let capped: u32 = if attempt > 31 { 31 } else { attempt };
    let factor: u64 = pow2_u64(capped);
    let scaled: u64 = match initial_ms.checked_mul(factor) {
        Some(v) => {
            assert(v == saturating_mul_spec(initial_ms, factor));
            v
        }
        None => {
            assert((initial_ms as int) * (factor as int) > (u64::MAX as int));
            u64::MAX
        }
    };
    if scaled < max_ms { scaled } else { max_ms }
}

#[derive(PartialEq, Eq)]
pub enum FramerMode {
    Normal,
    PendingCr,
}

pub struct FramerState {
    pub mode: FramerMode,
    pub line_no: u64,
    pub cur_len: usize,
    pub max_record_bytes: usize,
}

impl FramerState {
    pub open spec fn wf(&self) -> bool {
        self.line_no >= 1
            && self.cur_len <= self.max_record_bytes
            && self.max_record_bytes > 0
    }
}

pub fn step_byte(state: FramerState, byte: u8) -> (res: Result<(FramerState, bool), ()>)
    requires
        state.wf(),
        state.line_no < u64::MAX,
    ensures
        match res {
            Ok((next, emitted)) => {
                next.wf()
                    && (emitted ==> next.line_no == state.line_no + 1 && next.cur_len == 0)
                    && (!emitted ==> next.line_no == state.line_no)
                    && (matches!(state.mode, FramerMode::PendingCr) && byte == 10u8
                        ==> !emitted && matches!(next.mode, FramerMode::Normal))
            }
            Err(_) => true,
        }
{
    if matches!(state.mode, FramerMode::PendingCr) && byte == 10u8 {
        return Ok((
            FramerState {
                mode: FramerMode::Normal,
                line_no: state.line_no,
                cur_len: state.cur_len,
                max_record_bytes: state.max_record_bytes,
            },
            false,
        ));
    }

    if byte == 10u8 {
        return Ok((
            FramerState {
                mode: FramerMode::Normal,
                line_no: state.line_no + 1,
                cur_len: 0,
                max_record_bytes: state.max_record_bytes,
            },
            true,
        ));
    }

    if byte == 13u8 {
        return Ok((
            FramerState {
                mode: FramerMode::PendingCr,
                line_no: state.line_no + 1,
                cur_len: 0,
                max_record_bytes: state.max_record_bytes,
            },
            true,
        ));
    }

    if state.cur_len >= state.max_record_bytes {
        return Err(());
    }

    Ok((
        FramerState {
            mode: FramerMode::Normal,
            line_no: state.line_no,
            cur_len: state.cur_len + 1,
            max_record_bytes: state.max_record_bytes,
        },
        false,
    ))
}

pub fn is_restricted_ipv4_octets(a: u8, b: u8, _c: u8, _d: u8) -> (blocked: bool)
    ensures
        (a == 127) ==> blocked,
        (a == 10) ==> blocked,
        (a == 172 && b >= 16 && b <= 31) ==> blocked,
        (a == 192 && b == 168) ==> blocked,
        (a == 169 && b == 254) ==> blocked,
        (a == 100 && b >= 64 && b <= 127) ==> blocked,
        (a == 0) ==> blocked,
        (a >= 224) ==> blocked,
        (a == 8 && b == 8) ==> !blocked,
{
    a == 0
        || a == 10
        || a == 127
        || (a == 172 && b >= 16 && b <= 31)
        || (a == 192 && b == 168)
        || (a == 169 && b == 254)
        || (a == 100 && b >= 64 && b <= 127)
        || a >= 224
}

pub fn is_restricted_ipv6_head(seg0: u16) -> (blocked: bool)
    ensures
        ((seg0 & 0xfe00u16) == 0xfc00u16) ==> blocked,
        ((seg0 & 0xffc0u16) == 0xfe80u16) ==> blocked,
        (seg0 >= 0xff00u16) ==> blocked,
{
    (seg0 & 0xfe00u16) == 0xfc00u16
        || (seg0 & 0xffc0u16) == 0xfe80u16
        || seg0 >= 0xff00u16
}

pub fn check_budget(depth: usize, max_depth: usize, len: usize, max_len: usize) -> (ok: bool)
    ensures
        ok <==> (depth <= max_depth && len <= max_len),
{
    depth <= max_depth && len <= max_len
}

pub fn descend_depth(depth: usize, max_depth: usize) -> (res: Result<usize, ()>)
    requires
        depth <= max_depth,
        max_depth < usize::MAX,
    ensures
        match res {
            Ok(next) => next == depth + 1 && next <= max_depth && (max_depth - next) < (max_depth - depth),
            Err(_) => depth == max_depth,
        }
{
    if depth == max_depth {
        Err(())
    } else {
        Ok(depth + 1)
    }
}

pub fn walk_depth(depth: usize, max_depth: usize) -> (reached: usize)
    requires
        depth <= max_depth,
        max_depth < usize::MAX,
    ensures
        reached <= max_depth,
    decreases max_depth - depth
{
    match descend_depth(depth, max_depth) {
        Ok(next) => walk_depth(next, max_depth),
        Err(_) => depth,
    }
}

fn main() {}

}
