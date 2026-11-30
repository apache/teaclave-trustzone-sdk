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

use optee_utee::Time;
use rustls::crypto::CryptoProvider;
use rustls::pki_types::UnixTime;
use rustls::time_provider::TimeProvider;
use std::time::Duration;

/// getrandom 0.4 custom backend entry point for OP-TEE.
///
/// Enabled by the `getrandom-backend` feature. getrandom 0.4 has no built-in
/// OP-TEE backend, so the build selects its `custom` backend with
/// `--cfg getrandom_backend="custom"`. getrandom then calls this symbol to
/// fill its buffers, and this provider supplies it directly so TAs do not
/// need their own forwarding wrapper.
/// Reference: https://docs.rs/getrandom/0.4.3/getrandom/#custom-backend
///
/// # Safety
///
/// `dest` must be valid for writes of `len` bytes.
#[cfg(feature = "getrandom-backend")]
#[unsafe(no_mangle)]
pub unsafe extern "Rust" fn __getrandom_v03_custom(
    dest: *mut u8,
    len: usize,
) -> Result<(), getrandom::Error> {
    // SAFETY: The caller guarantees that `dest` is valid for writes of
    // `len` bytes. TEE_GenerateRandom fills the whole buffer without
    // reading it.
    unsafe {
        optee_utee::raw::TEE_GenerateRandom(dest.cast(), len);
    }
    Ok(())
}

/// CryptoProvider from rustls-rustcrypto, with the rng backend for OP-TEE in getrandom crate
pub fn optee_crypto_provider() -> CryptoProvider {
    rustls_rustcrypto::provider()
}

/// Custom TimeProvider implementation using OP-TEE UTEE API
#[derive(Debug)]
pub struct ReeTimeProvider;

impl TimeProvider for ReeTimeProvider {
    fn current_time(&self) -> Option<UnixTime> {
        // Get time from OP-TEE REE (Rich Execution Environment)
        // In normal operation, the value returned should correspond to the real time,
        // but it should not be considered as trusted, as it may be tampered by the user or the REE software.
        // reference: GPD_TEE_Internal_API_Specification
        let time = Time::ree_now();

        // Convert OP-TEE time to Unix timestamp
        // OP-TEE time seconds field represents seconds since some epoch
        // We need to treat it as Unix timestamp (seconds since Jan 1, 1970)
        Some(UnixTime::since_unix_epoch(Duration::from_millis(
            time.total_millis(),
        )))
    }
}

pub fn optee_time_provider() -> ReeTimeProvider {
    ReeTimeProvider
}
