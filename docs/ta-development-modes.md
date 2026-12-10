---
permalink: /trustzone-sdk-docs/ta-development-modes.md
---

# TA Development Modes

## Comparison

### `no-std`

- **Pros**:
  - Reuses standard Rust tier-1 toolchain targets (`aarch64-unknown-linux-gnu`, 
    `arm-unknown-linux-gnueabihf`).
  - Significant performance improvements.
  - Substantial reduction in binary size.
  
- **Cons**:
  - Limited support for third-party crates. In the no-std mode, Trusted
    Applications (TAs) are unable to utilize crates dependent on the standard
    library (std).

### `std`

- **Pros**:
  - Enables the utilization of more third-party crates, including those
    requiring `std`, such as `rustls`, which are essential for functionality.
  
- **Cons**:
  - Requires the pinned nightly toolchain declared in the repository-root
    `rust-toolchain.toml`, plus the patched `std`/`libc` sources initialized
    by `setup_std_dependencies.sh` (built via `cargo -Z build-std` for the
    custom OP-TEE targets). The pinned nightly might not meet the MSRV
    requirements of some crates; check `rust-toolchain.toml` for the exact
    version before choosing dependencies.

## Supported Examples

- **Common**: See
  [Overview of OP-TEE Rust Examples](https://teaclave.apache.org/trustzone-sdk-docs/overview-of-optee-rust-examples/).

- **`no-std`**: Excludes `test_tls_client`, `test_tls_server`, `test_secure_db_abstraction`.

- **`std`**: Excludes `test_mnist_rs`.
