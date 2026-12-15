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

# OP-TEE compatibility shim.
#
# The upstream OP-TEE buildroot package (optee_rust_examples_ext.mk)
# builds examples by invoking:
#
#   make -C optee_rust install O=$(TARGET_DIR)
#
# with TARGET_HOST/TARGET_TA and CROSS_COMPILE_HOST/CROSS_COMPILE_TA in
# the environment. Keep this minimal shim so that `test_in_optee_repo`
# and OP-TEE users continue to work; build/install logic lives in
# `cargo xtask examples`.

TARGET ?= aarch64-unknown-linux-gnu
TARGET_HOST ?= $(TARGET)
TARGET_TA ?= $(TARGET)

IS_STD :=
ifneq ($(STD),)
IS_STD := y
endif
ifneq ($(filter %-unknown-optee,$(TARGET_TA)),)
IS_STD := y
endif

TA_ARCH := $(if $(filter arm%,$(TARGET_TA)),arm,aarch64)
HOST_ARCH := $(if $(filter arm%,$(TARGET_HOST)),arm,aarch64)
OUT_DIR := $(if $(O),$(O),$(CURDIR)/out)
STD_FLAG := $(if $(IS_STD),--std)

.PHONY: install
install:
	@cargo xtask examples install \
		$(STD_FLAG) \
		--ta-arch $(TA_ARCH) \
		--host-arch $(HOST_ARCH) \
		--out-dir "$(OUT_DIR)" \
		$(if $(bindir),--bindir "$(bindir)") \
		$(if $(libdir),--libdir "$(libdir)") \
		$(if $(CROSS_COMPILE_TA),--ta-cross-compile "$(CROSS_COMPILE_TA)") \
		$(if $(CROSS_COMPILE_HOST),--host-cross-compile "$(CROSS_COMPILE_HOST)")
