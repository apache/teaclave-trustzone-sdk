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

//! Repository maintenance tasks.
//!
//! Run these from the repository root; `.cargo/config.toml` defines the
//! `cargo xtask` alias.
//!
//! ```text
//! cargo xtask generate-bindings all
//! cargo xtask generate-bindings utee
//! cargo xtask generate-bindings teec
//! cargo xtask version show
//! cargo xtask version bump 0.11.0 --optee 4.12.0
//! cargo xtask qemu-image name --guest aarch64
//! cargo xtask qemu-image fetch --guest aarch64 --dest /tmp/images
//! cargo xtask examples build
//! cargo xtask examples lint --std
//! cargo xtask examples build --std --host-arch arm
//! cargo xtask examples install
//! ```

mod examples;
mod generate_bindings;
mod qemu_image;
mod repo;
mod version;

use std::error::Error;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "xtask", about = "Repository maintenance tasks")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Regenerate the committed bindings of the `*-sys` crates.
    GenerateBindings(generate_bindings::Args),
    /// Resolve, download and install the OP-TEE QEMU nightly images.
    QemuImage(qemu_image::Args),
    /// Build, lint, install and clean the examples.
    Examples(examples::Args),
    /// Show or update the repository's version numbers.
    Version(version::Args),
}

fn main() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();
    match cli.command {
        Command::GenerateBindings(args) => generate_bindings::run(args),
        Command::QemuImage(args) => qemu_image::run(args),
        Command::Examples(args) => examples::run(args),
        Command::Version(args) => version::run(args),
    }
}
