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

fn raw_value(a: u32, b: u32) -> raw::TEEC_Parameter {
    // SAFETY: all-zero is a valid `TEEC_Parameter` union value.
    let mut param: raw::TEEC_Parameter = unsafe { std::mem::zeroed() };
    param.value = raw::TEEC_Value { a, b };
    param
}

/// Decodes a parameter whose active union member is known to be `value`.
///
/// # Safety
///
/// `raw` must contain a `TEEC_Value` in its active union member.
unsafe fn value_from_raw(raw: &raw::TEEC_Parameter) -> (u32, u32) {
    // SAFETY: guaranteed by the caller.
    let value = unsafe { raw.value };
    (value.a, value.b)
}

/// A value parameter tagged as input.
pub struct ParamValueInput {
    a: u32,
    b: u32,
}

impl ParamValueInput {
    /// Creates an input value parameter carrying `(a, b)`.
    pub const fn new(a: u32, b: u32) -> Self {
        Self { a, b }
    }
}

unsafe impl Parameter for ParamValueInput {
    type Output = ();
    type ErrorOutput = ();

    fn encode(&mut self) -> (ParamType, raw::TEEC_Parameter) {
        (ParamType::ValueInput, raw_value(self.a, self.b))
    }

    unsafe fn from_raw(&self, _raw: &raw::TEEC_Parameter) -> Self::Output {}

    unsafe fn from_raw_on_error(
        &self,
        _raw: &raw::TEEC_Parameter,
        _error: &crate::Error,
    ) -> Self::ErrorOutput {
    }
}

/// A value parameter tagged as output.
pub struct ParamValueOutput;

impl ParamValueOutput {
    /// Creates an output value parameter.
    pub const fn new() -> Self {
        Self
    }
}

impl Default for ParamValueOutput {
    fn default() -> Self {
        Self::new()
    }
}

unsafe impl Parameter for ParamValueOutput {
    type Output = (u32, u32);
    type ErrorOutput = (u32, u32);

    fn encode(&mut self) -> (ParamType, raw::TEEC_Parameter) {
        (ParamType::ValueOutput, raw_value(0, 0))
    }

    unsafe fn from_raw(&self, raw: &raw::TEEC_Parameter) -> Self::Output {
        unsafe { value_from_raw(raw) }
    }

    unsafe fn from_raw_on_error(
        &self,
        raw: &raw::TEEC_Parameter,
        _error: &crate::Error,
    ) -> Self::ErrorOutput {
        unsafe { value_from_raw(raw) }
    }
}

/// A value parameter tagged as both input and output.
pub struct ParamValueInout {
    a: u32,
    b: u32,
}

impl ParamValueInout {
    /// Creates an input/output value parameter with initial values `(a, b)`.
    pub const fn new(a: u32, b: u32) -> Self {
        Self { a, b }
    }
}

unsafe impl Parameter for ParamValueInout {
    type Output = (u32, u32);
    type ErrorOutput = (u32, u32);

    fn encode(&mut self) -> (ParamType, raw::TEEC_Parameter) {
        (ParamType::ValueInout, raw_value(self.a, self.b))
    }

    unsafe fn from_raw(&self, raw: &raw::TEEC_Parameter) -> Self::Output {
        unsafe { value_from_raw(raw) }
    }

    unsafe fn from_raw_on_error(
        &self,
        raw: &raw::TEEC_Parameter,
        _error: &crate::Error,
    ) -> Self::ErrorOutput {
        unsafe { value_from_raw(raw) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raw;

    /// Guarantee: value parameters encode their direction-specific type and
    /// union values, and output/inout parameters decode updated `(a, b)`.
    #[test]
    fn value_params_encode_and_decode() {
        let mut input = ParamValueInput::new(7, 9);
        let (ty, raw) = input.encode();
        assert_eq!(ty, ParamType::ValueInput);
        let value = unsafe { raw.value };
        assert_eq!((value.a, value.b), (7, 9));
        unsafe { input.from_raw(&raw) };

        let mut output = ParamValueOutput::new();
        let (ty, _raw) = output.encode();
        assert_eq!(ty, ParamType::ValueOutput);
        let updated = raw::TEEC_Parameter {
            value: raw::TEEC_Value { a: 42, b: 24 },
        };
        assert_eq!(unsafe { output.from_raw(&updated) }, (42, 24));
        let error = crate::ErrorKind::BadParameters.into();
        assert_eq!(
            unsafe { output.from_raw_on_error(&updated, &error) },
            (42, 24)
        );

        let mut inout = ParamValueInout::new(1, 2);
        let (ty, raw) = inout.encode();
        assert_eq!(ty, ParamType::ValueInout);
        let value = unsafe { raw.value };
        assert_eq!((value.a, value.b), (1, 2));
        let updated = raw::TEEC_Parameter {
            value: raw::TEEC_Value { a: 3, b: 4 },
        };
        assert_eq!(unsafe { inout.from_raw(&updated) }, (3, 4));
        let error = crate::ErrorKind::BadParameters.into();
        assert_eq!(unsafe { inout.from_raw_on_error(&updated, &error) }, (3, 4));
    }
}
