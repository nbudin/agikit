use std::{collections::HashMap, sync::LazyLock};

use logic_command_macros::{include_agi_commands, include_test_commands};
use serde::{Deserialize, Serialize};
use strum_macros::{AsRefStr, EnumString};
#[cfg(feature = "js")]
use wasm_bindgen::prelude::wasm_bindgen;

use crate::agi_version::{AGIPlatform, AGIVersion};

#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumString, AsRefStr, Serialize, Deserialize)]
pub enum AGICommandArgType {
    Number,
    Variable,
    Flag,
    Message,
    Object,
    Item,
    String,
    Word,
    CtrlCode,
}

#[cfg_attr(feature = "js", wasm_bindgen(skip_typescript))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AGICommand {
    pub opcode: u8,
    #[cfg_attr(feature = "js", wasm_bindgen(getter_with_clone))]
    pub name: String,
    #[cfg_attr(feature = "js", wasm_bindgen(skip))]
    pub arg_types: Vec<AGICommandArgType>,
}

impl AGICommand {
    pub fn get(opcode: u8, agi_version: &AGIVersion) -> Option<&'static Self> {
        if opcode > 177 && agi_version < &AGIVersion::new(3, 2086) {
            return None;
        } else if opcode > 175 && agi_version < &AGIVersion::new(2, 936) {
            return None;
        } else if opcode > 173 && agi_version < &AGIVersion::new(2, 917) {
            return None;
        } else if opcode > 169 && agi_version < &AGIVersion::new(2, 440) {
            return None;
        } else if opcode > 161 && agi_version < &AGIVersion::new(2, 272) {
            return None;
        } else if opcode > 155 && agi_version < &AGIVersion::new(2, 89) {
            return None;
        }

        if opcode == 134 && agi_version == &AGIVersion::new(2, 89) {
            todo!("Opcode 134 with no args");
        }

        if (opcode == 151 || opcode == 152) && agi_version < &AGIVersion::new(2, 400) {
            todo!("print.at and print.at.v with only the first 2 args");
        }

        if agi_version.platform == AGIPlatform::Apple2GS
            && let Some(command) = APPLE2GS_COMMANDS.get(&opcode)
        {
            return Some(command);
        }

        if opcode == 176 && agi_version < &AGIVersion::new(2, 2086) {
            todo!("hide.mouse with a single number arg");
        }

        AGI_COMMANDS.get(&opcode)
    }

    pub fn by_name(name: &str, agi_version: &AGIVersion) -> Option<&'static Self> {
        AGI_COMMAND_OPCODES_BY_NAME
            .get(name)
            .and_then(|opcode| Self::get(*opcode, agi_version))
    }
}

#[cfg_attr(feature = "js", wasm_bindgen(skip_typescript))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestCommand {
    pub opcode: u8,
    #[cfg_attr(feature = "js", wasm_bindgen(getter_with_clone))]
    pub name: String,
    #[cfg_attr(feature = "js", wasm_bindgen(skip))]
    pub arg_types: Vec<AGICommandArgType>,
    #[cfg_attr(feature = "js", wasm_bindgen(js_name = "varArgs"))]
    #[serde(default)]
    pub var_args: bool,
}

impl TestCommand {
    pub fn get(opcode: u8) -> Option<&'static Self> {
        TEST_COMMANDS.get(&opcode)
    }

    pub fn by_name(name: &str) -> Option<&'static Self> {
        TEST_COMMAND_OPCODES_BY_NAME
            .get(name)
            .and_then(|opcode| Self::get(*opcode))
    }
}

pub static AGI_COMMANDS: LazyLock<HashMap<u8, AGICommand>> = LazyLock::new(|| {
    let commands: Vec<AGICommand> = include_agi_commands!("src/logic/agi_commands.json");
    commands.into_iter().map(|cmd| (cmd.opcode, cmd)).collect()
});

/// The commands whose arguments differ in the Apple IIgs interpreter
static APPLE2GS_COMMANDS: LazyLock<HashMap<u8, AGICommand>> = LazyLock::new(|| {
    // hide.mouse and show.mouse
    [176, 178]
        .into_iter()
        .map(|opcode| {
            let command = AGICommand {
                arg_types: vec![AGICommandArgType::Number],
                ..AGI_COMMANDS[&opcode].clone()
            };
            (opcode, command)
        })
        .collect()
});

pub static AGI_COMMAND_OPCODES_BY_NAME: LazyLock<HashMap<String, u8>> = LazyLock::new(|| {
    AGI_COMMANDS
        .iter()
        .map(|(opcode, cmd)| (cmd.name.clone(), *opcode))
        .collect()
});

pub static TEST_COMMANDS: LazyLock<HashMap<u8, TestCommand>> = LazyLock::new(|| {
    let commands: Vec<TestCommand> = include_test_commands!("src/logic/test_commands.json");
    commands.into_iter().map(|cmd| (cmd.opcode, cmd)).collect()
});

pub static TEST_COMMAND_OPCODES_BY_NAME: LazyLock<HashMap<String, u8>> = LazyLock::new(|| {
    TEST_COMMANDS
        .iter()
        .map(|(opcode, cmd)| (cmd.name.clone(), *opcode))
        .collect()
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_agi_commands() {
        assert!(!AGI_COMMANDS.is_empty());
        assert_eq!(AGI_COMMANDS.get(&1).unwrap().name, "increment");
    }

    #[test]
    fn test_test_commands() {
        assert!(!TEST_COMMANDS.is_empty());
        assert_eq!(TEST_COMMANDS.get(&1).unwrap().name, "equaln");
    }

    #[test]
    fn mouse_commands_take_an_argument_on_apple2gs() {
        let dos = AGIVersion::new(3, 2149);
        let apple2gs = AGIVersion {
            platform: AGIPlatform::Apple2GS,
            ..dos
        };

        for name in ["hide.mouse", "show.mouse"] {
            assert_eq!(AGICommand::by_name(name, &dos).unwrap().arg_types, vec![]);
            assert_eq!(
                AGICommand::by_name(name, &apple2gs).unwrap().arg_types,
                vec![AGICommandArgType::Number]
            );
        }
    }
}

#[cfg(feature = "js")]
pub mod js {
    use std::collections::HashMap;

    use tsify::serde_wasm_bindgen;
    use wasm_bindgen::{JsValue, prelude::wasm_bindgen};

    use crate::{
        agi_version::AGIVersion,
        logic::commands::{AGI_COMMANDS, AGICommand, TEST_COMMANDS, TestCommand},
    };

    #[wasm_bindgen(typescript_custom_section)]
    const TS_APPEND_CONTENT: &'static str = r#"
export enum AGICommandArgType {
  Number = 'Number',
  Variable = 'Variable',
  Flag = 'Flag',
  Message = 'Message',
  Object = 'Object',
  Item = 'Item',
  String = 'String',
  Word = 'Word',
  CtrlCode = 'CtrlCode',
}

export class AGICommand {
  private constructor();
  free(): void;
  opcode: number;
  name: string;
  argTypes: AGICommandArgType[];
}

export class TestCommand {
  private constructor();
  free(): void;
  opcode: number;
  name: string;
  varArgs: boolean;
  argTypes: AGICommandArgType[];
}
"#;

    #[cfg_attr(feature = "js", wasm_bindgen)]
    impl AGICommand {
        #[cfg_attr(
            feature = "js",
            wasm_bindgen(getter, js_name = "argTypes", skip_typescript)
        )]
        pub fn js_args(&self) -> Vec<JsValue> {
            self.arg_types
                .iter()
                .map(|arg| JsValue::from_str(arg.as_ref()))
                .collect()
        }
    }

    #[cfg_attr(feature = "js", wasm_bindgen(js_name = "getAGICommand"))]
    pub fn js_get_agi_command(opcode: u8, agi_version: &AGIVersion) -> Option<AGICommand> {
        AGICommand::get(opcode, agi_version).cloned()
    }

    #[cfg_attr(feature = "js", wasm_bindgen)]
    impl TestCommand {
        #[cfg_attr(
            feature = "js",
            wasm_bindgen(getter, js_name = "argTypes", skip_typescript)
        )]
        pub fn js_args(&self) -> Vec<JsValue> {
            self.arg_types
                .iter()
                .map(|arg| JsValue::from_str(arg.as_ref()))
                .collect()
        }
    }

    #[cfg_attr(feature = "js", wasm_bindgen(js_name = "getTestCommand"))]
    pub fn js_get_test_command(opcode: u8) -> Option<TestCommand> {
        TestCommand::get(opcode).cloned()
    }

    #[cfg_attr(feature = "js", wasm_bindgen(js_name = "getAGICommands"))]
    pub fn get_agi_commands() -> Vec<AGICommand> {
        AGI_COMMANDS.values().cloned().collect()
    }

    #[cfg_attr(feature = "js", wasm_bindgen(js_name = "getTestCommands"))]
    pub fn get_test_commands() -> Vec<TestCommand> {
        TEST_COMMANDS.values().cloned().collect()
    }

    #[cfg_attr(feature = "js", wasm_bindgen(js_name = "getAGICommandsByName"))]
    pub fn get_agi_commands_by_name() -> Result<JsValue, serde_wasm_bindgen::Error> {
        let commands_by_name: HashMap<String, AGICommand> = AGI_COMMANDS
            .values()
            .map(|cmd| (cmd.name.clone(), cmd.clone()))
            .collect();

        serde_wasm_bindgen::to_value(&commands_by_name)
    }

    #[cfg_attr(feature = "js", wasm_bindgen(js_name = "getTestCommandsByName"))]
    pub fn get_test_commands_by_name() -> Result<JsValue, serde_wasm_bindgen::Error> {
        let commands_by_name: HashMap<String, TestCommand> = TEST_COMMANDS
            .values()
            .map(|cmd| (cmd.name.clone(), cmd.clone()))
            .collect();

        serde_wasm_bindgen::to_value(&commands_by_name)
    }
}
