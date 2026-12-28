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

use super::{ParamType, Parameter};
use crate::raw;

/// The size field of a temporary memory reference after a failed invocation.
///
/// This value is not validated against the original buffer length: a
/// `ShortBuffer` error may report a required size larger than the supplied
/// buffer, and if the TEE did not run it may still be the caller-supplied
/// buffer length.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct ReportedSize(pub usize);

fn encode_tmpref(
    buffer: *mut u8,
    size: usize,
    param_type: ParamType,
) -> (ParamType, raw::TEEC_Parameter) {
    let tmpref = raw::TEEC_TempMemoryReference {
        buffer: buffer as *mut _,
        size,
    };
    (param_type, raw::TEEC_Parameter { tmpref })
}

/// Reads the temp-memory-reference size from a parameter slot.
///
/// # Safety
///
/// `raw` must contain a `TEEC_TempMemoryReference` in its active union member.
unsafe fn tmpref_size(raw: &raw::TEEC_Parameter) -> usize {
    // SAFETY: guaranteed by the caller.
    unsafe { raw.tmpref.size }
}

/// A temporary memory reference tagged as input.
///
/// The parameter borrows `buffer` for the lifetime of the parameter and any
/// `Operation` that contains it. Input memory references are read-only for
/// the TEE; the TEE must not write through the buffer pointer even though
/// `TEEC_TempMemoryReference::buffer` is modeled as `*mut c_void` by the C
/// ABI.
pub struct ParamTmpRefInput<'a> {
    buffer: &'a [u8],
}

impl<'a> ParamTmpRefInput<'a> {
    /// Creates an input temporary memory reference over `buffer`.
    pub fn new(buffer: &'a [u8]) -> Self {
        Self { buffer }
    }
}

unsafe impl Parameter for ParamTmpRefInput<'_> {
    type Output = ();
    type ErrorOutput = ();

    fn encode(&mut self) -> (ParamType, raw::TEEC_Parameter) {
        // The C ABI models `buffer` as `*mut c_void`, but this is an input
        // memref: per the `Parameter` safety contract the TEE must only read
        // through this pointer and must not write to the borrowed slice.
        encode_tmpref(
            self.buffer.as_ptr() as *mut u8,
            self.buffer.len(),
            ParamType::MemrefTempInput,
        )
    }

    unsafe fn from_raw(&self, _raw: &raw::TEEC_Parameter) -> Self::Output {}

    unsafe fn from_raw_on_error(
        &self,
        _raw: &raw::TEEC_Parameter,
        _error: &crate::Error,
    ) -> Self::ErrorOutput {
    }
}

/// A temporary memory reference tagged as output.
///
/// The success output is the updated size reported by the TEE. The buffer
/// itself remains owned by the caller and can be read after the
/// parameter/operation borrow ends. The size is a trusted TEE output; callers
/// may still validate it against the buffer length defensively if desired.
pub struct ParamTmpRefOutput<'a> {
    buffer: &'a mut [u8],
}

impl<'a> ParamTmpRefOutput<'a> {
    /// Creates an output temporary memory reference over `buffer`.
    pub fn new(buffer: &'a mut [u8]) -> Self {
        Self { buffer }
    }
}

unsafe impl Parameter for ParamTmpRefOutput<'_> {
    type Output = usize;
    type ErrorOutput = ReportedSize;

    fn encode(&mut self) -> (ParamType, raw::TEEC_Parameter) {
        encode_tmpref(
            self.buffer.as_mut_ptr(),
            self.buffer.len(),
            ParamType::MemrefTempOutput,
        )
    }

    unsafe fn from_raw(&self, raw: &raw::TEEC_Parameter) -> Self::Output {
        unsafe { tmpref_size(raw) }
    }

    unsafe fn from_raw_on_error(
        &self,
        raw: &raw::TEEC_Parameter,
        _error: &crate::Error,
    ) -> Self::ErrorOutput {
        ReportedSize(unsafe { tmpref_size(raw) })
    }
}

/// A temporary memory reference tagged as both input and output.
///
/// The success output is the updated size reported by the TEE. The size is a
/// trusted TEE output; callers may still validate it against the buffer length
/// defensively if desired.
pub struct ParamTmpRefInout<'a> {
    buffer: &'a mut [u8],
}

impl<'a> ParamTmpRefInout<'a> {
    /// Creates an input/output temporary memory reference over `buffer`.
    pub fn new(buffer: &'a mut [u8]) -> Self {
        Self { buffer }
    }
}

unsafe impl Parameter for ParamTmpRefInout<'_> {
    type Output = usize;
    type ErrorOutput = ReportedSize;

    fn encode(&mut self) -> (ParamType, raw::TEEC_Parameter) {
        encode_tmpref(
            self.buffer.as_mut_ptr(),
            self.buffer.len(),
            ParamType::MemrefTempInout,
        )
    }

    unsafe fn from_raw(&self, raw: &raw::TEEC_Parameter) -> Self::Output {
        unsafe { tmpref_size(raw) }
    }

    unsafe fn from_raw_on_error(
        &self,
        raw: &raw::TEEC_Parameter,
        _error: &crate::Error,
    ) -> Self::ErrorOutput {
        ReportedSize(unsafe { tmpref_size(raw) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ErrorKind, raw};

    /// Guarantee: temporary memory references encode the correct direction tag
    /// and buffer pointer/size, and output/inout decoders return the raw
    /// updated size while error decoders preserve it as `ReportedSize`.
    #[test]
    fn tmpref_params_encode_and_decode() {
        let input_buf = [1_u8, 2, 3, 4];
        let mut input = ParamTmpRefInput::new(&input_buf);
        let (ty, raw) = input.encode();
        assert_eq!(ty, ParamType::MemrefTempInput);
        let tmpref = unsafe { raw.tmpref };
        assert_eq!(tmpref.buffer as *const u8, input_buf.as_ptr());
        assert_eq!(tmpref.size, input_buf.len());
        unsafe { input.from_raw(&raw) };
        let error = ErrorKind::BadParameters.into();
        unsafe { input.from_raw_on_error(&raw, &error) };

        let mut output_buf = [0_u8; 8];
        let output_ptr = output_buf.as_mut_ptr();
        let output_len = output_buf.len();
        let mut output = ParamTmpRefOutput::new(&mut output_buf);
        let (ty, raw) = output.encode();
        assert_eq!(ty, ParamType::MemrefTempOutput);
        let tmpref = unsafe { raw.tmpref };
        assert_eq!(tmpref.buffer as *mut u8, output_ptr);
        assert_eq!(tmpref.size, output_len);

        let updated = raw::TEEC_Parameter {
            tmpref: raw::TEEC_TempMemoryReference {
                buffer: tmpref.buffer,
                size: 5,
            },
        };
        assert_eq!(unsafe { output.from_raw(&updated) }, 5);
        let oversized = raw::TEEC_Parameter {
            tmpref: raw::TEEC_TempMemoryReference {
                buffer: tmpref.buffer,
                size: output_len + 1,
            },
        };
        assert_eq!(unsafe { output.from_raw(&oversized) }, output_len + 1);
        assert_eq!(
            unsafe { output.from_raw_on_error(&oversized, &error) },
            ReportedSize(output_len + 1)
        );

        let mut inout_buf = [0_u8; 4];
        let mut inout = ParamTmpRefInout::new(&mut inout_buf);
        let (ty, raw) = inout.encode();
        assert_eq!(ty, ParamType::MemrefTempInout);
        let tmpref = unsafe { raw.tmpref };
        let updated = raw::TEEC_Parameter {
            tmpref: raw::TEEC_TempMemoryReference {
                buffer: tmpref.buffer,
                size: 2,
            },
        };
        assert_eq!(unsafe { inout.from_raw(&updated) }, 2);
        assert_eq!(
            unsafe { inout.from_raw_on_error(&updated, &error) },
            ReportedSize(2)
        );
    }
}
