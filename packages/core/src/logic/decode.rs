use std::{collections::HashMap, fmt::Display, io::SeekFrom};

use oem_cp::{code_table::DECODING_TABLE_CP437, decode_string_complete_table};

use crate::{
    agi_version::AGIVersion,
    data_encoding::ReadHeterogeneousData,
    logic::{
        LogicCommand, LogicCondition, LogicConditionClause, LogicGoto, LogicInstruction,
        LogicMessages, LogicOr, LogicProgram, LogicTest,
        commands::{AGICommand, TestCommand},
    },
    resources::decode::{Decode, DecodingError},
    xor_encryption::{AGI_ENCRYPTION_KEY, XorCursor},
};

#[derive(Debug)]
pub enum DisassemblyError {
    InvalidOpcode(u8),
    InvalidTestOpcode(u8),
}

impl Display for DisassemblyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DisassemblyError::InvalidOpcode(opcode) => {
                write!(f, "Invalid opcode: 0x{:02X}", opcode)
            }
            DisassemblyError::InvalidTestOpcode(opcode) => {
                write!(f, "Invalid test opcode: 0x{:02X}", opcode)
            }
        }
    }
}

impl<'opt> Decode<'opt> for LogicMessages {
    /// Whether the message text is encrypted, and where the message section starts
    type Options = (bool, u16);

    fn decode<'a, Data: ReadHeterogeneousData>(
        data: &'a mut Data,
        (encrypted, text_offset): Self::Options,
    ) -> Result<Self, DecodingError>
    where
        Self: Sized,
    {
        let mut messages = LogicMessages::new();
        data.seek(SeekFrom::Start(text_offset as u64))?;

        let message_count = data.read_u8()?;
        let _end_of_messages = data.read_u16_le()?;

        let message_offsets: HashMap<u8, u16> = (0..message_count)
            .map(|i| {
                let message_offset = data.read_u16_le()?;
                Ok((i, message_offset))
            })
            .collect::<Result<_, DecodingError>>()?;

        let xor_offset = data.stream_position()? as usize;
        let mut xor_cursor = XorCursor::new(data, AGI_ENCRYPTION_KEY.as_bytes(), xor_offset);
        let message_section_reader: &mut dyn ReadHeterogeneousData =
            if encrypted { &mut xor_cursor } else { data };

        for message_index in 0..message_count {
            let message_offset = message_offsets.get(&message_index).copied().unwrap_or(0);
            if message_offset == 0 {
                continue; // Skip empty messages
            }

            message_section_reader.seek(SeekFrom::Start(
                text_offset as u64 + message_offset as u64 + 1,
            ))?;
            // Messages are in the game font's character set, code page 437
            let message = message_section_reader.read_null_terminated_bytes()?;
            messages.insert(
                message_index,
                decode_string_complete_table(&message, &DECODING_TABLE_CP437),
            );
        }

        Ok(messages)
    }
}

impl<'opt> Decode<'opt> for LogicCondition {
    type Options = u16;

    fn decode<'a, Data: ReadHeterogeneousData>(
        data: &'a mut Data,
        address: Self::Options,
    ) -> Result<Self, DecodingError>
    where
        Self: Sized,
    {
        let mut clauses = vec![];
        let mut negate_next = false;
        let mut disjunction: Option<LogicOr> = None;

        loop {
            let test_opcode = data.read_u8()?;
            match test_opcode {
                0xff => {
                    break;
                }
                0xfd => {
                    negate_next = true;
                }
                0xfc => {
                    if let Some(logic_or) = disjunction {
                        clauses.push(LogicConditionClause::Or(logic_or));
                        disjunction = None;
                    } else {
                        disjunction = Some(LogicOr {
                            or_tests: Vec::new(),
                        });
                    }
                }
                _ => {
                    let test_command = TestCommand::get(test_opcode)
                        .ok_or_else(|| DisassemblyError::InvalidTestOpcode(test_opcode))?;

                    let args = if test_command.var_args {
                        let arg_count = data.read_u8()?;
                        (0..arg_count)
                            .map(|_| data.read_u16_le())
                            .collect::<Result<Vec<_>, _>>()?
                    } else {
                        let arg_count = test_command.arg_types.len();
                        (0..arg_count)
                            .map(|_| data.read_u8().map(|v| v as u16))
                            .collect::<Result<Vec<_>, _>>()?
                    };

                    let logic_test = LogicTest {
                        test_command: test_command.clone(),
                        args,
                        negate: negate_next,
                    };
                    negate_next = false;

                    if let Some(logic_or) = &mut disjunction {
                        logic_or.or_tests.push(logic_test);
                    } else {
                        clauses.push(LogicConditionClause::Test(logic_test));
                    }
                }
            }
        }

        let skip_offset = data.read_i16_le()?;
        let instruction_end_offset = data.stream_position()? as i32 - 2;

        let condition = LogicCondition {
            address,
            clauses,
            skip_address: (instruction_end_offset + skip_offset as i32) as u16,
        };

        Ok(condition)
    }
}

impl<'opt> Decode<'opt> for LogicInstruction {
    type Options = &'opt AGIVersion;

    fn decode<'a, Data: ReadHeterogeneousData>(
        data: &'a mut Data,
        agi_version: Self::Options,
    ) -> Result<Self, DecodingError>
    where
        Self: Sized,
    {
        let address = data.stream_position()? as u16 - 2; // Adjust for the text offset header
        let opcode = data.read_u8()?;
        match opcode {
            0xff => {
                let condition = LogicCondition::decode(data, address)?;
                Ok(LogicInstruction::Condition(condition))
            }
            0xfe => {
                let jump_offset = data.read_i16_le()?;
                let instruction_end_address = data.stream_position()? as i32 - 2;
                let jump_address = (instruction_end_address + jump_offset as i32) as u16;
                Ok(LogicInstruction::Goto(LogicGoto {
                    address,
                    jump_address,
                }))
            }
            _ => {
                let agi_command = AGICommand::get(opcode, agi_version)
                    .ok_or_else(|| DisassemblyError::InvalidOpcode(opcode))?;

                let args = (0..(agi_command.arg_types.len()))
                    .map(|_| data.read_u8())
                    .collect::<Result<Vec<_>, _>>()?;

                let command = LogicCommand {
                    address,
                    agi_command: agi_command.clone(),
                    args,
                };

                Ok(LogicInstruction::Command(command))
            }
        }
    }
}

impl<'opt> Decode<'opt> for Vec<LogicInstruction> {
    type Options = (&'opt AGIVersion, u16);

    fn decode<'a, Data: ReadHeterogeneousData>(
        data: &'a mut Data,
        (agi_version, text_offset): Self::Options,
    ) -> Result<Self, DecodingError>
    where
        Self: Sized,
    {
        let mut instructions = Vec::new();
        while data.stream_position()? < text_offset as u64 {
            let instruction = LogicInstruction::decode(data, agi_version)?;
            instructions.push(instruction);
        }
        Ok(instructions)
    }
}

impl<'opt> Decode<'opt> for LogicProgram {
    /// The game's AGI version, and whether the resource was stored compressed in its volume
    type Options = (&'opt AGIVersion, bool);

    fn decode<'a, Data: ReadHeterogeneousData>(
        data: &'a mut Data,
        (agi_version, is_compressed): Self::Options,
    ) -> Result<Self, DecodingError>
    where
        Self: Sized,
    {
        let text_offset = data.read_u16_le()? + 2; // the offset doesn't include its own length
        let instructions = Vec::<LogicInstruction>::decode(data, (agi_version, text_offset))?;
        // Messages are only encrypted in resources that were stored uncompressed
        let messages = LogicMessages::decode(data, (!is_compressed, text_offset))?;

        let program = LogicProgram {
            messages,
            instructions, // Placeholder for now, as the actual decoding logic is not implemented
        };

        Ok(program)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        agi_version::AGIVersion,
        resources::{
            ResourceType, dirs::DirEntry, encode::encode_v3_logic_resource,
            resource_collection::read_v3_resource,
        },
        test_data::uriquest_resources,
    };

    #[test]
    fn test_decode() {
        let collection = uriquest_resources();
        let logic_data = collection
            .read_resource_data(ResourceType::LOGIC, 0)
            .expect("Failed to read logic resource 0");
        let logic_program = LogicProgram::decode_from_bytes(
            &logic_data.data,
            (&AGIVersion::new(2, 917), logic_data.is_compressed),
        )
        .expect("Failed to decode logic program");

        assert_eq!(logic_program.messages.len(), 45);
        assert_eq!(logic_program.messages.get(&0).unwrap(), "AGI");
    }

    fn round_trip_v3(message: &str, expect_compressed: bool) {
        let program = LogicProgram {
            instructions: vec![],
            messages: [(0, message.to_string())].into(),
        };
        let volume = encode_v3_logic_resource(&program, 0).ok().unwrap();

        let root = std::env::temp_dir().join(format!(
            "agikit-v3-logic-{}-{}",
            message.len(),
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("GAMEVOL.0"), volume).unwrap();
        let resource = read_v3_resource(
            &root,
            &DirEntry {
                resource_type: ResourceType::LOGIC,
                resource_number: 0,
                volume_number: 0,
                offset: 0,
            },
            "GAME",
        );
        std::fs::remove_dir_all(&root).unwrap();
        let resource = resource.ok().unwrap();
        assert_eq!(resource.is_compressed, expect_compressed);

        let decoded = LogicProgram::decode_from_bytes(
            &resource.data,
            (&AGIVersion::new(3, 2149), resource.is_compressed),
        )
        .ok()
        .unwrap();
        assert_eq!(decoded.messages, program.messages);
    }

    #[test]
    fn test_round_trip_code_page_437_message() {
        // Box drawing, as used by Gold Rush, and an accented letter
        let message = "\u{2553}\u{2565}\u{2500}\u{2556}\u{2551} caf\u{e9}";
        round_trip_v3(message, false);
        round_trip_v3(&message.repeat(20), true);
    }

    #[test]
    fn test_decode_code_page_437_bytes() {
        // text offset, message count, end of messages, one message offset, then the message
        let data = [0, 0, 1, 8, 0, 4, 0, 0xd6, 0xc4, 0xb7, 0];
        let program = LogicProgram::decode_from_bytes(&data, (&AGIVersion::new(3, 2149), true))
            .expect("Failed to decode logic program");
        assert_eq!(
            program.messages.get(&0).unwrap(),
            "\u{2553}\u{2500}\u{2556}"
        );
    }

    #[test]
    fn test_encode_message_outside_code_page_437() {
        let program = LogicProgram {
            instructions: vec![],
            messages: [(0, "\u{2019}".to_string())].into(),
        };
        assert!(encode_v3_logic_resource(&program, 0).is_err());
    }

    #[test]
    fn test_round_trip_compressed_v3_logic() {
        round_trip_v3(&"hello ".repeat(20), true);
    }

    #[test]
    fn test_round_trip_uncompressed_v3_logic() {
        round_trip_v3("Hi there.", false);
    }

    #[test]
    fn test_round_trip_v3_logic_that_only_compresses_when_encrypted() {
        // Encrypting this message produces a short repeating block, though it has no repeats itself
        let message: String = "0123456789!#$%&()*+,-./:;<=>?@"
            .bytes()
            .cycle()
            .zip(AGI_ENCRYPTION_KEY.bytes().cycle())
            .take(300)
            .map(|(byte, key)| (byte ^ key) as char)
            .collect();
        round_trip_v3(&message, false);
    }
}

#[cfg(feature = "js")]
mod js {
    use std::io::Cursor;

    use wasm_bindgen::{JsValue, prelude::wasm_bindgen};

    use crate::{
        agi_version::AGIVersion, buffer::Buffer, logic::LogicProgram, resources::decode::Decode,
    };

    #[wasm_bindgen(js_name = "readLogicResource")]
    pub fn read_logic_resource_js(
        resource_data: Buffer,
        agi_version: AGIVersion,
        is_compressed: bool,
    ) -> Result<LogicProgram, JsValue> {
        let data_vec = Vec::from(resource_data);
        let mut cursor = Cursor::new(data_vec);

        LogicProgram::decode(&mut cursor, (&agi_version, is_compressed))
            .map_err(|e| JsValue::from_str(format!("{:?}", e).as_str()))
    }
}
