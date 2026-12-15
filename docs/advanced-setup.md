---
permalink: /trustzone-sdk-docs/advanced-setup.md
---

# Advanced Setup: Customize Your Build Environment

## Platforms

To get started with Teaclave TrustZone SDK, you could choose either [QEMU for
Armv8-A](#develop-with-qemuv8) (QEMUv8) or [other
platforms](#develop-on-other-platforms) ([platforms OP-TEE
supported](https://optee.readthedocs.io/en/latest/general/platforms.html)) as
your development environment.

### Develop with QEMUv8

The OP-TEE libraries are needed when building Rust applications, so you should
finish the [Quick start with the OP-TEE Repo for
QEMUv8](#quick-start-with-the-op-tee-repo-for-qemuv8) part first. Then
initialize the building environment in Teaclave TrustZone SDK, build Rust
applications and copy them into the target's filesystem.

Teaclave TrustZone SDK is located in `[YOUR_OPTEE_DIR]/optee_rust/`. Teaclave
TrustZone SDK in OP-TEE repo is pinned to the release version. Alternatively,
you can try the develop version using `git pull`:

```sh
cd [YOUR_OPTEE_DIR]/optee_rust/
git pull github main
```

### Develop on Other Platforms

If you are building trusted applications for other platforms ([platforms OP-TEE
supported](https://optee.readthedocs.io/en/latest/general/platforms.html)). QEMU
and the filesystem in the OP-TEE repo are not needed.  You can follow these
steps to clone the project and build applications independently from the
complete OP-TEE repo. In this case, the necessary OP-TEE libraries are
initialized in the setup process.

1. The complete list of prerequisites can be found here: [OP-TEE
Prerequisites](https://optee.readthedocs.io/en/latest/building/prerequisites.html).

   ```sh
   # install dependencies
   sudo apt-get install android-tools-adb android-tools-fastboot autoconf \
   automake bc bison build-essential ccache cscope curl device-tree-compiler \
   expect flex ftp-upload gdisk iasl libattr1-dev libc6:i386 libcap-dev \
   libfdt-dev libftdi-dev libglib2.0-dev libhidapi-dev libncurses5-dev \
   libpixman-1-dev libssl-dev libstdc++6:i386 libtool libz1:i386 make \
   mtools netcat python-crypto python3-crypto python-pyelftools \
   python3-pycryptodome python3-pyelftools python-serial python3-serial \
   rsync unzip uuid-dev xdg-utils xterm xz-utils zlib1g-dev
   ```

   Alternatively, you can use a docker container built with our
   [Dockerfile](../Dockerfile).

2. After installing dependencies or building the Docker image, fetch the source
   code from the official GitHub repository:
   
   ```sh
   git clone https://github.com/apache/teaclave-trustzone-sdk.git
   cd teaclave-trustzone-sdk
   ```

## Setup Building Environment

Currently, we support building on both `aarch64` and `x86_64` host machines, and
 they share the same steps.

1. Install the Rust environment and toolchains:

   ```sh
   ./setup.sh
   ```

2. Build OP-TEE libraries

   By default, the `OPTEE_DIR` is 
   `teaclave-trustzone-sdk/optee/`. OP-TEE submodules 
   (`optee_os` and `optee_client` for QEMUv8) will be initialized 
   automatically by executing:

   ```sh
   ./build_optee_libraries.sh optee/
   ```

3. Before building applications, set up the configuration:

   a. By default, the target platform is `aarch64` for both CA and TA. To
   build for `arm`, pass `--ta-arch arm` (TA) and/or `--host-arch arm` (CA) to
   `cargo xtask examples`. The shorthands below still drive
   `source environment` and the QEMU test scripts:

   ```sh
   export ARCH_HOST=arm
   export ARCH_TA=arm
   ```

   Re-sourcing `environment` refreshes `TARGET_*` when they still hold the
   triple this script last derived from `ARCH_*` / `STD`. An explicit
   `TARGET_TA` / `TARGET_HOST` is kept. To throw away a pinned triple and
   derive again:

   ```sh
   unset TARGET_TA TARGET_HOST
   source environment
   ```

   b. By default, the build is for `no-std` TA. If you want to enable 
   `std` TA, set the `STD` variable:

   ```sh
   export STD=y
   ```

4. Run this script to set up all toolchain and library paths:

   ```sh
   source environment
   ```

## Build Examples

Run this command to build all Rust examples:

``` sh
cargo xtask examples build          # no-std (default)
cargo xtask examples build --std    # std TAs
```

To run formatting and clippy checks on the examples:

``` sh
cargo xtask examples lint
cargo xtask examples lint --std
```

Or build a single example (CA and TA) with cargo-optee:

```sh
cargo-optee build ta -p hello_world-rs-ta --manifest-path examples/ta/Cargo.toml
cargo-optee build ca -p hello_world-rs --manifest-path examples/ca/Cargo.toml
```

The CA crate is `examples/ca/<name>/` and the TA crate is
`examples/ta/<name>/`; running cargo-optee inside either crate
directory without `-p` builds just that crate.

Besides, you can collect the example CAs and TAs for the selected mode to
`/teaclave-trustzone-sdk/out`:

```sh
cargo xtask examples install          # no-std set
cargo xtask examples install --std    # std set
```

The two sets are mutually exclusive; common examples use the selected mode.
Installing both into the same output directory overwrites the common binaries,
so use a separate `--out-dir` if you need to keep both.

## Run Rust Applications

Considering the platform has been chosen
([QEMUv8](#run-rust-applications-in-qemuv8) or
[other](#run-rust-applications-on-other-platforms)), the ways to run the Rust
applications are different.

### Run Rust Applications in QEMUv8

1. The shared folder is needed to share CAs and TAs with the QEMU guest system.
Recompile QEMU in OP-TEE to enable QEMU VirtFS:

```sh
(cd $OPTEE_DIR/build && make QEMU_VIRTFS_ENABLE=y qemu)
```

2. Copy all the Rust examples or your own applications to the shared folder:

```sh
mkdir shared_folder
cargo xtask examples install
cp -r [YOUR_OPTEE_DIR]/optee_rust/out/* shared_folder/
```

3. Run QEMU:

```sh
(cd $OPTEE_DIR/build && make run-only QEMU_VIRTFS_ENABLE=y \
QEMU_VIRTFS_HOST_DIR=$(pwd)/shared_folder)
```

4. After the QEMU has been booted, you need to mount the shared folder in the
QEMU guest system (username: root), in order to access the compiled CA/TA from
QEMU. Run the command as follows in the QEMU guest terminal:

```sh
mkdir shared && mount -t 9p -o trans=virtio host shared
```

5. Then run CA and TA as [this
documentation](https://optee.readthedocs.io/en/latest/building/optee_with_rust.html)
describes.

### Run Rust Applications on Other Platforms

Copy the applications to your platform and run. 
