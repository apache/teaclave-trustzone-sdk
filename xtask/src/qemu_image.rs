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

//! The `qemu-image` command: resolve, download and install the OP-TEE QEMU
//! nightly images.
//!
//! Image names only exist here. Shell entry points (the test harness, the dev
//! container and CI) call this command instead of rebuilding names by hand.
//!
//! ```text
//! cargo xtask qemu-image name --guest aarch64
//! cargo xtask qemu-image fetch --guest aarch64 --dest /tmp/images --extract
//! ```

use std::env;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use optee_tool_common::Arch;
use tempfile::Builder;

const BASE_URL: &str = "https://nightlies.apache.org/teaclave/teaclave-trustzone-sdk";
const DISTRO: &str = "ubuntu-24.04";
const VARIANT: &str = "expand-ta-memory";

#[derive(clap::Args)]
pub(crate) struct Args {
    #[command(subcommand)]
    command: Subcommand,
}

#[derive(clap::Subcommand)]
enum Subcommand {
    /// Print the nightly image name.
    Name(NameArgs),
    /// Download and extract an image.
    Fetch(FetchArgs),
}

#[derive(clap::Args, Clone)]
struct NameArgs {
    /// Host architecture.
    #[arg(long, value_enum, value_name = "ARCH", default_value = env::consts::ARCH)]
    host_arch: HostArch,
    /// Guest architecture.
    #[arg(long, value_enum, value_name = "GUEST", default_value_t = Arch::Aarch64)]
    guest: Arch,
    /// OP-TEE version.
    #[arg(long, value_name = "VERSION", default_value = crate::repo::optee_version())]
    version: semver::Version,
}

#[derive(clap::ValueEnum, Clone, Copy, strum::Display)]
enum HostArch {
    #[value(name = "x86_64")]
    #[strum(serialize = "x86_64")]
    X86_64,
    #[strum(serialize = "aarch64")]
    Aarch64,
}

#[derive(clap::Args)]
struct FetchArgs {
    #[command(flatten)]
    name: NameArgs,

    /// Directory that holds the downloaded tarball and optional image directory.
    #[arg(long, value_name = "DIR")]
    dest: PathBuf,

    /// Extract the image after downloading.
    #[arg(
        long,
        value_name = "BOOL",
        num_args = 0..=1,
        default_missing_value = "true",
        default_value_t = false
    )]
    extract: bool,
}

pub(crate) fn run(args: Args) -> Result<(), Box<dyn std::error::Error>> {
    match args.command {
        Subcommand::Name(args) => println!("{}", image_name(&args)),
        Subcommand::Fetch(args) => fetch(args)?,
    }
    Ok(())
}

fn archive_name(image: &str) -> String {
    format!("{image}.tar.gz")
}

fn image_name(args: &NameArgs) -> String {
    let platform = match args.guest {
        Arch::Aarch64 => "qemuv8",
        Arch::Arm => "qemu-arm32",
    };

    format!(
        "{}-optee-{}-{platform}-{DISTRO}-{VARIANT}",
        args.host_arch, args.version
    )
}

fn fetch(args: FetchArgs) -> io::Result<()> {
    let image = image_name(&args.name);
    let dest = args.dest;
    let archive = dest.join(archive_name(&image));
    let target = dest.join(&image);

    if args.extract && target.exists() {
        return Err(io::Error::other(format!(
            "image '{}' already exists; remove it before using --extract",
            target.display()
        )));
    }

    fs::create_dir_all(&dest)?;

    if archive.exists() {
        return Err(io::Error::other(format!(
            "archive '{}' already exists; remove it or use a different --dest",
            archive.display()
        )));
    }

    let url = format!("{BASE_URL}/{}", archive_name(&image));
    let tmp = Builder::new().prefix(".qemu-image.").tempdir_in(&dest)?;
    let downloaded = tmp.path().join("image.tar.gz");

    println!("Downloading {url}");
    download(&url, &downloaded)?;
    fs::rename(&downloaded, &archive)?;

    if !args.extract {
        println!("Archive available at {}", archive.display());
        return Ok(());
    }

    let tmp = Builder::new().prefix(".qemu-image.").tempdir_in(&dest)?;
    extract(&archive, tmp.path())?;
    fs::rename(tmp.path().join(&image), &target)?;

    println!("Image available at {}", target.display());
    Ok(())
}

fn download(url: &str, output: &Path) -> io::Result<()> {
    let response = ureq::get(url)
        .call()
        .map_err(|error| io::Error::other(format!("failed to download {url}: {error}")))?;
    let mut file = File::create(output)?;
    io::copy(&mut response.into_body().into_reader(), &mut file)?;
    Ok(())
}

fn extract(archive: &Path, into: &Path) -> io::Result<()> {
    let file = File::open(archive)?;
    let decoder = flate2::read::GzDecoder::new(file);
    tar::Archive::new(decoder).unpack(into)
}
