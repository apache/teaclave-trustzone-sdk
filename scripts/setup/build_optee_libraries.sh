#!/bin/bash

# Licensed to the Apache Software Foundation (ASF) under one
# or more contributor license agreements.  See the NOTICE file
# distributed with this work for additional information
# regarding copyright ownership.  The ASF licenses this file
# to you under the Apache License, Version 2.0 (the
# "License"); you may not use this file except in compliance
# with the License.  You may obtain a copy of the License at
#
#   http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing,
# software distributed under the License is distributed on an
# "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
# KIND, either express or implied.  See the License for the
# specific language governing permissions and limitations
# under the License.

set -e

# This script is only used while building the dev image, where the repository
# lives at <toolchain>/src.
: "${OPTEE_DIR:?OPTEE_DIR must be set - directory where OPTEE will be built}"
: "${TEACLAVE_TOOLCHAIN_BASE:?TEACLAVE_TOOLCHAIN_BASE must be set}"

OPTEE_VERSION="$(cat "${TEACLAVE_TOOLCHAIN_BASE}/src/optee-version.txt")"

# Create OPTEE directory if it doesn't exist
mkdir -p "$OPTEE_DIR"

# set toolchain
export CROSS_COMPILE32="${CROSS_COMPILE32:-arm-linux-gnueabihf-}"
export CROSS_COMPILE64="${CROSS_COMPILE64:-aarch64-linux-gnu-}"

# A 32-bit client has to run in a 32-bit OP-TEE, so use the AArch32 QEMU
# platform for that configuration.
if [ "${ARCH_HOST:-}" = "arm" ] && [ "${ARCH_TA:-}" = "arm" ]; then
    OPTEE_PLATFORM=${OPTEE_PLATFORM:-vexpress-qemu_virt}
else
    OPTEE_PLATFORM=${OPTEE_PLATFORM:-vexpress-qemu_armv8a}
fi

# build optee_os and optee_client for qemu
git clone https://github.com/OP-TEE/optee_os.git -b $OPTEE_VERSION $OPTEE_DIR/optee_os
(cd $OPTEE_DIR/optee_os && make PLATFORM=$OPTEE_PLATFORM -j$(nproc))

git clone https://github.com/OP-TEE/optee_client.git -b $OPTEE_VERSION $OPTEE_DIR/optee_client
(cd $OPTEE_DIR/optee_client && make -j$(nproc) WITH_TEEACL=0 DESTDIR=$PWD/export_arm32 CROSS_COMPILE=$CROSS_COMPILE32)
(cd $OPTEE_DIR/optee_client && make clean && make -j$(nproc) WITH_TEEACL=0 DESTDIR=$PWD/export_arm64 CROSS_COMPILE=$CROSS_COMPILE64)
