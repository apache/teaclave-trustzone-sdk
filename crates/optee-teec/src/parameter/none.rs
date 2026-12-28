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

/// A parameter carrying no data.
pub struct ParamNone;

impl ParamNone {
    /// Creates a none parameter.
    pub const fn new() -> Self {
        ParamNone
    }
}

impl Default for ParamNone {
    fn default() -> Self {
        Self::new()
    }
}

unsafe impl Parameter for ParamNone {
    type Output = ();
    type ErrorOutput = ();

    fn encode(&mut self) -> (ParamType, raw::TEEC_Parameter) {
        // SAFETY: all-zero is a valid `TEEC_Parameter` union value.
        (ParamType::None, unsafe { std::mem::zeroed() })
    }

    unsafe fn from_raw(&self, _raw: &raw::TEEC_Parameter) -> Self::Output {}

    unsafe fn from_raw_on_error(
        &self,
        _raw: &raw::TEEC_Parameter,
        _error: &crate::Error,
    ) -> Self::ErrorOutput {
    }
}

#[cfg(test)]
mod tests {
    use super::{ParamNone, ParamType, Parameter};

    /// Guarantee: `ParamNone` encodes as `ParamType::None` and its infallible
    /// decoder succeeds without reading parameter data.
    #[test]
    fn param_none_encodes_and_decodes() {
        let mut param = ParamNone::new();
        let (ty, raw) = param.encode();
        assert_eq!(ty, ParamType::None);
        let value = unsafe { raw.value };
        assert_eq!((value.a, value.b), (0, 0));
        unsafe { param.from_raw(&raw) };
        let error = crate::ErrorKind::BadParameters.into();
        unsafe { param.from_raw_on_error(&raw, &error) };
    }
}
