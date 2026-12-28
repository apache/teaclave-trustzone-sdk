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

use crate::raw;
use num_enum::{IntoPrimitive, TryFromPrimitive};

/// These are used to indicate the type of Parameter encoded inside the
/// operation structure.
#[repr(u32)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, IntoPrimitive, TryFromPrimitive)]
pub enum ParamType {
    /// The Parameter is not used.
    None = raw::TEEC_NONE,
    /// The Parameter is a TEEC_Value tagged as input.
    ValueInput = raw::TEEC_VALUE_INPUT,
    /// The Parameter is a TEEC_Value tagged as output.
    ValueOutput = raw::TEEC_VALUE_OUTPUT,
    /// The Parameter is a TEEC_Value tagged as both as input and output, i.e.,
    /// for which both the behaviors of ValueInput and ValueOutput apply.
    ValueInout = raw::TEEC_VALUE_INOUT,
    /// The Parameter is a TEEC_TempMemoryReference describing a region of
    /// memory which needs to be temporarily registered for the duration of the
    /// Operation and is tagged as input.
    MemrefTempInput = raw::TEEC_MEMREF_TEMP_INPUT,
    /// Same as MemrefTempInput, but the Memory Reference is tagged as
    /// output. The Implementation may update the size field to reflect the
    /// required output size in some use cases.
    MemrefTempOutput = raw::TEEC_MEMREF_TEMP_OUTPUT,
    /// A Temporary Memory Reference tagged as both input and output, i.e., for
    /// which both the behaviors of MemrefTempInput and MemrefTempOutput apply.
    MemrefTempInout = raw::TEEC_MEMREF_TEMP_INOUT,
    /// The Parameter is a Registered Memory Reference that refers to the
    /// entirety of its parent Shared Memory block. The parameter structure is a
    /// TEEC_MemoryReference. In this structure, the Implementation MUST read
    /// only the parent field and MAY update the size field when the operation
    /// completes.
    MemrefWhole = raw::TEEC_MEMREF_WHOLE,
    /// A Registered Memory Reference structure that refers to a partial region
    /// of its parent Shared Memory block and is tagged as input.
    MemrefPartialInput = raw::TEEC_MEMREF_PARTIAL_INPUT,
    /// A Registered Memory Reference structure that refers to a partial region
    /// of its parent Shared Memory block and is tagged as output.
    MemrefPartialOutput = raw::TEEC_MEMREF_PARTIAL_OUTPUT,
    /// The Registered Memory Reference structure that refers to a partial
    /// region of its parent Shared Memory block and is tagged as both input and
    /// output, i.e., for which both the behaviors of MemrefPartialInput and
    /// MemrefPartialOutput apply.
    MemrefPartialInout = raw::TEEC_MEMREF_PARTIAL_INOUT,
}

#[cfg(test)]
mod tests {
    use super::ParamType;
    use crate::raw;

    /// Guarantee: every valid `ParamType` variant converts to its wire value
    /// and round-trips through `TryFrom<u32>` without changing type.
    #[test]
    fn param_type_round_trips_valid_values() {
        let cases = [
            (ParamType::None, raw::TEEC_NONE),
            (ParamType::ValueInput, raw::TEEC_VALUE_INPUT),
            (ParamType::ValueOutput, raw::TEEC_VALUE_OUTPUT),
            (ParamType::ValueInout, raw::TEEC_VALUE_INOUT),
            (ParamType::MemrefTempInput, raw::TEEC_MEMREF_TEMP_INPUT),
            (ParamType::MemrefTempOutput, raw::TEEC_MEMREF_TEMP_OUTPUT),
            (ParamType::MemrefTempInout, raw::TEEC_MEMREF_TEMP_INOUT),
            (ParamType::MemrefWhole, raw::TEEC_MEMREF_WHOLE),
            (
                ParamType::MemrefPartialInput,
                raw::TEEC_MEMREF_PARTIAL_INPUT,
            ),
            (
                ParamType::MemrefPartialOutput,
                raw::TEEC_MEMREF_PARTIAL_OUTPUT,
            ),
            (
                ParamType::MemrefPartialInout,
                raw::TEEC_MEMREF_PARTIAL_INOUT,
            ),
        ];

        for (param_type, raw_value) in cases {
            assert_eq!(u32::from(param_type), raw_value);
            assert_eq!(ParamType::try_from(raw_value).unwrap(), param_type);
        }
    }

    /// Guarantee: invalid parameter type codes (including reserved nibbles)
    /// are rejected rather than silently mapped to `ParamType::None`.
    #[test]
    fn param_type_rejects_invalid_values() {
        for raw in [4_u32, 8, 9, 10, 11, 16, 0xFFFF] {
            assert!(ParamType::try_from(raw).is_err());
        }
    }
}
