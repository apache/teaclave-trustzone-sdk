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

set -xe

: "${IMG_DIRECTORY:?IMG_DIRECTORY must be set - directory where images will be stored}"
: "${TEACLAVE_TOOLCHAIN_BASE:?TEACLAVE_TOOLCHAIN_BASE must be set}"

# The dev container carries the working tree at <toolchain>/src. Source the
# cargo environment because this script runs during image build, where cargo is
# not on PATH yet.
if [ -f "${CARGO_HOME:-}/env" ]; then
    source "${CARGO_HOME}/env"
fi

IMG_NAME="$(cd "${TEACLAVE_TOOLCHAIN_BASE}/src" &&
    cargo xtask qemu-image name --guest aarch64)"

if [ ! -d "${IMG_DIRECTORY}/${IMG_NAME}" ]; then
    (cd "${TEACLAVE_TOOLCHAIN_BASE}/src" &&
        cargo xtask qemu-image fetch --guest aarch64 --dest "${IMG_DIRECTORY}" --extract)
fi

rm -f "${IMG_DIRECTORY}/${IMG_NAME}.tar.gz"
