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

use optee_teec::{Context, Operation, ParamTmpRefInput, ParamTmpRefOutput, Result, Session, Uuid};
use optee_teec::{ParamNone, ParamValueOutput};
use proto::diffie_hellman::{Command, KEY_SIZE, UUID};

fn generate_key(session: &mut Session) -> Result<(Vec<u8>, Vec<u8>)> {
    // Pass in the prime and base
    let prime_base_vec = [
        0xB6, 0x73, 0x91, 0xB5, 0xD6, 0xBC, 0x95, 0x73, 0x0D, 0x53, 0x64, 0x13, 0xB0, 0x51, 0xC6,
        0xB4, 0xEB, 0x9D, 0x74, 0x57, 0x8D, 0x65, 0x3A, 0x4B, 0x7A, 0xB2, 0x93, 0x27, 0xA6, 0xC1,
        0xBC, 0xAB, 5,
    ];
    // Vector for generated keys
    let mut public_key = [0u8; KEY_SIZE];
    let mut private_key = [0u8; KEY_SIZE];

    let (public_size, private_size) = {
        let operation = Operation::new(
            ParamTmpRefInput::new(&prime_base_vec),
            // Save public and private key size
            ParamValueOutput::new(),
            ParamTmpRefOutput::new(&mut public_key),
            ParamTmpRefOutput::new(&mut private_key),
        );
        let (_, (public_size, private_size), _, _) =
            session.invoke(Command::GenerateKey, operation)?;
        (public_size as usize, private_size as usize)
    };
    let mut public_res = vec![0u8; public_size];
    let mut private_res = vec![0u8; private_size];
    public_res.copy_from_slice(&public_key[..public_size]);
    private_res.copy_from_slice(&private_key[..private_size]);

    Ok((public_res, private_res))
}

fn derive_key(key0_pub: &Vec<u8>, session: &mut Session) -> Result<()> {
    let mut shared_key = [0u8; KEY_SIZE];
    let key_size = {
        let operation = Operation::new(
            ParamTmpRefInput::new(key0_pub.as_slice()),
            ParamTmpRefOutput::new(&mut shared_key),
            ParamValueOutput::new(),
            ParamNone,
        );
        let (_, _, (key_size, _), _) = session.invoke(Command::DeriveKey, operation)?;
        key_size as usize
    };
    let mut derive_res = vec![0u8; key_size];
    derive_res.copy_from_slice(&shared_key[..key_size]);
    println!("Derived share key as {:?}", derive_res);
    Ok(())
}

fn main() -> Result<()> {
    let ctx = Context::new()?;
    let uuid = Uuid::parse_str(UUID)?;
    let mut session = ctx.open_session(uuid)?;

    let (key0_public, key0_private) = generate_key(&mut session)?;
    let (key1_public, key1_private) = generate_key(&mut session)?;
    println!(
        "get key 0 pair as public: {:?}, private: {:?}",
        key0_public, key0_private
    );
    println!(
        "get key 1 pair as public: {:?}, private: {:?}",
        key1_public, key1_private
    );
    derive_key(&key0_public, &mut session)?;

    println!("Success");
    Ok(())
}
