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

use super::Operation;
use crate::{Error, Parameter, Result, raw};
use std::fmt;

/// A TEE client error with best-effort parameter outputs attached.
///
/// When an operation-bearing call fails, the TEE client library may still
/// write back output parameters (for example a required size for
/// `ShortBuffer`, or a TA-written error message). Those best-effort decoded
/// outputs are carried in [`OperationError::outputs`].
pub struct OperationError<A: Parameter, B: Parameter, C: Parameter, D: Parameter> {
    /// The underlying error returned by the TEE client API.
    pub error: Error,
    /// Best-effort decoded output for each parameter slot.
    pub outputs: (
        A::ErrorOutput,
        B::ErrorOutput,
        C::ErrorOutput,
        D::ErrorOutput,
    ),
}

impl<A: Parameter, B: Parameter, C: Parameter, D: Parameter> fmt::Debug
    for OperationError<A, B, C, D>
where
    (
        A::ErrorOutput,
        B::ErrorOutput,
        C::ErrorOutput,
        D::ErrorOutput,
    ): fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OperationError")
            .field("error", &self.error)
            .field("outputs", &self.outputs)
            .finish()
    }
}

impl<A: Parameter, B: Parameter, C: Parameter, D: Parameter> From<OperationError<A, B, C, D>>
    for Error
{
    /// Discards [`OperationError::outputs`], keeping only the underlying error.
    fn from(err: OperationError<A, B, C, D>) -> Self {
        err.error
    }
}

impl<A: Parameter, B: Parameter, C: Parameter, D: Parameter> fmt::Display
    for OperationError<A, B, C, D>
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.error, f)
    }
}

impl<A: Parameter, B: Parameter, C: Parameter, D: Parameter> std::error::Error
    for OperationError<A, B, C, D>
where
    (
        A::ErrorOutput,
        B::ErrorOutput,
        C::ErrorOutput,
        D::ErrorOutput,
    ): fmt::Debug,
{
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// Decoded outputs of an operation on success.
pub type OperationOutputs<A, B, C, D> = (
    <A as Parameter>::Output,
    <B as Parameter>::Output,
    <C as Parameter>::Output,
    <D as Parameter>::Output,
);

/// Result of an operation-bearing call, with error-time parameter outputs
/// attached on failure.
pub type OperationResult<A, B, C, D> =
    core::result::Result<OperationOutputs<A, B, C, D>, OperationError<A, B, C, D>>;

/// Decodes the raw parameter slots for a successful operation-bearing call.
pub fn decode_success<A: Parameter, B: Parameter, C: Parameter, D: Parameter>(
    operation: &Operation<A, B, C, D>,
    raw_params: &[raw::TEEC_Parameter; 4],
) -> OperationOutputs<A, B, C, D> {
    // SAFETY: each raw parameter slot was encoded from the corresponding
    // operation parameter and successfully post-processed by the TEE
    // operation.
    unsafe {
        (
            operation.params.0.from_raw(&raw_params[0]),
            operation.params.1.from_raw(&raw_params[1]),
            operation.params.2.from_raw(&raw_params[2]),
            operation.params.3.from_raw(&raw_params[3]),
        )
    }
}

/// Decodes the raw parameter slots for a failed operation-bearing call.
pub fn decode_error<A: Parameter, B: Parameter, C: Parameter, D: Parameter>(
    operation: &Operation<A, B, C, D>,
    raw_params: &[raw::TEEC_Parameter; 4],
    error: Error,
) -> OperationError<A, B, C, D> {
    // SAFETY: each raw parameter slot was encoded from the corresponding
    // operation parameter and is either post-processed by libteec or still
    // holds the original encoded value when the TEE operation did not run.
    let outputs = unsafe {
        (
            operation.params.0.from_raw_on_error(&raw_params[0], &error),
            operation.params.1.from_raw_on_error(&raw_params[1], &error),
            operation.params.2.from_raw_on_error(&raw_params[2], &error),
            operation.params.3.from_raw_on_error(&raw_params[3], &error),
        )
    };
    OperationError { error, outputs }
}

/// Decodes the raw parameter slots after an operation-bearing call,
/// preserving best-effort outputs on error.
pub fn decode<A: Parameter, B: Parameter, C: Parameter, D: Parameter>(
    operation: &Operation<A, B, C, D>,
    raw_params: &[raw::TEEC_Parameter; 4],
    result: Result<()>,
) -> OperationResult<A, B, C, D> {
    match result {
        Ok(()) => Ok(decode_success(operation, raw_params)),
        Err(error) => Err(decode_error(operation, raw_params, error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ErrorKind, Operation, ParamNone, ParamTmpRefOutput, ParamValueInout, ParamValueOutput,
        ReportedSize,
    };

    fn sample_operation(
        buf: &mut [u8],
    ) -> Operation<ParamValueInout, ParamTmpRefOutput<'_>, ParamValueOutput, ParamNone> {
        Operation::new(
            ParamValueInout::new(1, 2),
            ParamTmpRefOutput::new(buf),
            ParamValueOutput::new(),
            ParamNone::new(),
        )
    }

    fn sample_params(size: usize) -> [raw::TEEC_Parameter; 4] {
        [
            raw::TEEC_Parameter {
                value: raw::TEEC_Value { a: 3, b: 4 },
            },
            raw::TEEC_Parameter {
                tmpref: raw::TEEC_TempMemoryReference {
                    buffer: std::ptr::null_mut(),
                    size,
                },
            },
            raw::TEEC_Parameter {
                value: raw::TEEC_Value { a: 5, b: 6 },
            },
            raw::TEEC_Parameter {
                value: raw::TEEC_Value { a: 0, b: 0 },
            },
        ]
    }

    /// Guarantee: successful decoding returns each slot's `Output`, including
    /// the raw updated memref size.
    #[test]
    fn decode_success_returns_outputs() {
        let mut buf = [0_u8; 4];
        let operation = sample_operation(&mut buf);
        let params = sample_params(2);
        let decoded = decode(&operation, &params, Ok(())).expect("decode should succeed");
        assert_eq!(decoded, ((3, 4), 2, (5, 6), ()));
    }

    /// Guarantee: error decoding preserves the error and best-effort
    /// `ErrorOutput` values.
    #[test]
    fn decode_error_returns_error_outputs() {
        let mut buf = [0_u8; 4];
        let operation = sample_operation(&mut buf);
        let params = sample_params(2);
        let error: Error = ErrorKind::ShortBuffer.into();
        let decoded = decode(&operation, &params, Err(error)).unwrap_err();
        assert_eq!(decoded.error.kind(), ErrorKind::ShortBuffer);
        assert_eq!(decoded.outputs.1, ReportedSize(2));
    }

    /// Guarantee: `OperationError` exposes its underlying error through
    /// `source()` and converts to `Error` while preserving the error kind.
    #[test]
    fn operation_error_converts_to_error() {
        let error: Error = ErrorKind::ShortBuffer.into();
        let wrapped = OperationError::<ParamNone, ParamNone, ParamNone, ParamNone> {
            error,
            outputs: ((), (), (), ()),
        };
        let source =
            std::error::Error::source(&wrapped).expect("OperationError should expose its source");
        assert_eq!(
            source.downcast_ref::<Error>().map(Error::kind),
            Some(ErrorKind::ShortBuffer)
        );
        assert_eq!(Error::from(wrapped).kind(), ErrorKind::ShortBuffer);
    }
}
