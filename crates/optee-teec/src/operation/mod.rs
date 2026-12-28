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

mod result;

pub use self::result::{
    OperationError, OperationOutputs, OperationResult, decode, decode_error, decode_success,
};

use crate::{Parameter, raw};

/// The payload of an open-session or invoke-command operation.
///
/// `Operation` stores the typed parameter descriptors. The libteec-internal
/// `TEEC_Operation` fields (`started` and `imp`) are managed internally when
/// the raw operation is built and are not exposed to callers.
pub struct Operation<A, B, C, D> {
    params: (A, B, C, D),
}

impl<A: Parameter, B: Parameter, C: Parameter, D: Parameter> Operation<A, B, C, D> {
    /// Creates an operation with the given parameters.
    pub fn new(p0: A, p1: B, p2: C, p3: D) -> Operation<A, B, C, D> {
        Operation {
            params: (p0, p1, p2, p3),
        }
    }

    /// Encodes the parameters into a fresh raw `TEEC_Operation` with its ABI
    /// bookkeeping fields zeroed.
    pub(crate) fn build_raw(&mut self) -> raw::TEEC_Operation {
        let (t0, r0) = self.params.0.encode();
        let (t1, r1) = self.params.1.encode();
        let (t2, r2) = self.params.2.encode();
        let (t3, r3) = self.params.3.encode();

        // SAFETY: all-zero is a valid `TEEC_Operation` with zeroed ABI
        // bookkeeping fields.
        let mut raw_op: raw::TEEC_Operation = unsafe { std::mem::zeroed() };
        raw_op.paramTypes = raw::TEEC_PARAM_TYPES(t0.into(), t1.into(), t2.into(), t3.into());
        raw_op.params = [r0, r1, r2, r3];
        raw_op
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ParamNone, ParamTmpRefOutput, ParamValueInout, ParamValueOutput};

    /// Guarantee: `build_raw` initializes `started == 0` and zeroes `imp`.
    #[test]
    fn build_raw_zeroes_abi_fields() {
        let mut op = Operation::new(
            ParamValueInout::new(1, 2),
            ParamNone::new(),
            ParamNone::new(),
            ParamNone::new(),
        );
        let raw_op = op.build_raw();
        assert_eq!(raw_op.started, 0);
        assert!(raw_op.imp.session.is_null());
    }

    /// Guarantee: `build_raw` encodes parameter types and union values in a
    /// fresh raw operation with its ABI bookkeeping fields zeroed.
    #[test]
    fn build_raw_encodes_params() {
        let mut buf = [0_u8; 4];
        let buf_ptr = buf.as_mut_ptr();
        let buf_len = buf.len();
        let mut op = Operation::new(
            ParamValueInout::new(1, 2),
            ParamTmpRefOutput::new(&mut buf),
            ParamValueOutput::new(),
            ParamNone::new(),
        );

        let raw_op = op.build_raw();
        assert_eq!(raw_op.started, 0);
        assert_eq!(raw_op.paramTypes, 0x263);

        let value = unsafe { raw_op.params[0].value };
        assert_eq!((value.a, value.b), (1, 2));
        let tmpref = unsafe { raw_op.params[1].tmpref };
        assert_eq!(tmpref.buffer as *mut u8, buf_ptr);
        assert_eq!(tmpref.size, buf_len);
    }
}
