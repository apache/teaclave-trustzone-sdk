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

use optee_teec::{
    ConnectionMethods, Context, ErrorKind, Operation, ParamNone, ParamTmpRefInput,
    ParamTmpRefOutput, Session, Uuid,
};
use proto::mnist::{inference, train, Image};

const MAX_OUTPUT_SERIALIZE_SIZE: usize = 1024;
const MAX_MODEL_RECORD_SIZE: usize = 10 * 1024 * 1024;

pub struct TrainerTaConnector {
    sess: Session,
}

impl TrainerTaConnector {
    pub fn new(ctx: &Context, learning_rate: f64) -> optee_teec::Result<Self> {
        let bytes = learning_rate.to_le_bytes();
        let uuid = Uuid::parse_str(train::UUID).map_err(|err| {
            println!("parse uuid \"{}\" failed due to: {:?}", train::UUID, err);
            ErrorKind::BadParameters
        })?;
        let op = Operation::new(
            ParamTmpRefInput::new(bytes.as_slice()),
            ParamNone,
            ParamNone,
            ParamNone,
        );

        let (sess, _) =
            ctx.open_session_with_operation(uuid, ConnectionMethods::LoginPublic, op)?;
        Ok(Self { sess })
    }
    pub fn train(&mut self, images: &[Image], labels: &[u8]) -> optee_teec::Result<train::Output> {
        let mut buffer = vec![0_u8; MAX_OUTPUT_SERIALIZE_SIZE];
        let images = bytemuck::cast_slice(images);
        let size = {
            let op = Operation::new(
                ParamTmpRefInput::new(images),
                ParamTmpRefInput::new(labels),
                ParamTmpRefOutput::new(&mut buffer),
                ParamNone,
            );
            let (_, _, size, _) = self.sess.invoke(train::Command::Train, op)?;
            size
        };
        let result = serde_json::from_slice(&buffer[0..size]).map_err(|err| {
            println!("proto error: {err:?}");
            ErrorKind::BadFormat
        })?;
        Ok(result)
    }
    pub fn valid(&mut self, images: &[Image], labels: &[u8]) -> optee_teec::Result<train::Output> {
        let mut buffer = vec![0_u8; MAX_OUTPUT_SERIALIZE_SIZE];
        let images = bytemuck::cast_slice(images);
        let size = {
            let op = Operation::new(
                ParamTmpRefInput::new(images),
                ParamTmpRefInput::new(labels),
                ParamTmpRefOutput::new(&mut buffer),
                ParamNone,
            );
            let (_, _, size, _) = self.sess.invoke(train::Command::Valid, op)?;
            size
        };
        let result = serde_json::from_slice(&buffer[0..size]).map_err(|err| {
            println!("proto error: {err:?}");
            ErrorKind::BadFormat
        })?;
        Ok(result)
    }

    pub fn export(&mut self) -> optee_teec::Result<Vec<u8>> {
        let mut buffer = vec![0_u8; MAX_MODEL_RECORD_SIZE];
        let size = {
            let op = Operation::new(
                ParamTmpRefOutput::new(&mut buffer),
                ParamNone,
                ParamNone,
                ParamNone,
            );
            let (size, _, _, _) = self.sess.invoke(train::Command::Export, op)?;
            size
        };
        buffer.resize(size, 0);
        Ok(buffer)
    }
}

pub struct InferenceTaConnector {
    sess: Session,
}

impl InferenceTaConnector {
    pub fn new(ctx: &Context, record: &[u8]) -> optee_teec::Result<Self> {
        let uuid = Uuid::parse_str(inference::UUID).map_err(|err| {
            println!(
                "parse uuid \"{}\" failed due to: {:?}",
                inference::UUID,
                err
            );
            ErrorKind::BadParameters
        })?;
        let op = Operation::new(
            ParamTmpRefInput::new(record),
            ParamNone,
            ParamNone,
            ParamNone,
        );

        let (sess, _) =
            ctx.open_session_with_operation(uuid, ConnectionMethods::LoginPublic, op)?;
        Ok(Self { sess })
    }
    pub fn infer_batch(&mut self, images: &[Image]) -> optee_teec::Result<Vec<u8>> {
        let mut output = vec![0_u8; images.len()];
        let size = {
            let op = Operation::new(
                ParamTmpRefInput::new(bytemuck::cast_slice(images)),
                ParamTmpRefOutput::new(&mut output),
                ParamNone,
                ParamNone,
            );
            let (_, size, _, _) = self.sess.invoke(inference::Command::Infer, op)?;
            size
        };

        if output.len() != size {
            println!("mismatch response, want {}, got {}", size, output.len());
            return Err(ErrorKind::Generic.into());
        }
        Ok(output)
    }
}
