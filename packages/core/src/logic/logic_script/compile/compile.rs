use std::collections::{HashMap, HashSet, hash_map::Entry};

use petgraph::{
    Direction,
    graph::NodeIndex,
    visit::{Dfs, Walker},
};

use crate::{
    agi_version::AGIVersion,
    logic::logic_script::statements::LogicScriptStatementBody,
    logic::{
        LogicCommand, LogicCondition, LogicGoto, LogicInstruction, LogicProgram,
        analysis::{
            ast::{LogicASTNodeMetadata, LogicCommandNode},
            basic_block_graph::{
                BasicBlock, BasicBlockEdgeType, BasicBlockGraph, SinglePathBasicBlock,
            },
            dominator_tree::{DominationAnalysis, ImmediatePostDominator},
            optimization::{DirectedNeighborEdgeUtils, Optimizable},
        },
        asm::{LogicLabel, expressions::ParsedLogicArgument},
        commands::AGICommand,
        logic_script::{
            codegen::statement_graph::LogicScriptStatementGraph,
            compile::{
                ast_generator::LogicScriptASTGenerator,
                diagnostics::LogicScriptDiagnostic,
                errors::CompilationError,
                post_compilation_passes::{
                    PostCompilationPass, RemoveRedundantGotoInstructionsPass,
                    make_conditionals_self_contained, remove_unreachable_instructions,
                },
                preprocess::{parse_logic_script_raw, preprocess_logic_script},
                primitive_statements::LogicScriptPrimitiveStatement,
            },
        },
    },
    object_list::ObjectList,
    resources::file_provider::FileProvider,
    word_list::WordList,
};

#[derive(Debug, Clone)]
enum CompiledBlock {
    SinglePath {
        #[allow(unused)]
        basic_block_id: NodeIndex,
        instructions: Vec<LogicInstruction>,
        next_id: Option<NodeIndex>,
    },
    Conditional {
        #[allow(unused)]
        basic_block_id: NodeIndex,
        condition: LogicCondition,
        skip_id: NodeIndex,
        then_id: Option<NodeIndex>,
    },
}

pub struct LogicCompiler {
    basic_block_graph: BasicBlockGraph,
    labels: HashMap<u16, LogicLabel>,
    agi_version: AGIVersion,
    domination_analysis: DominationAnalysis,
    compiled_blocks: HashMap<NodeIndex, CompiledBlock>,
    stitched_blocks: HashMap<NodeIndex, Vec<LogicInstruction>>,
    instructions_by_address: HashMap<u16, LogicInstruction>,
}

impl LogicCompiler {
    pub fn new(basic_block_graph: BasicBlockGraph, agi_version: &AGIVersion) -> Self {
        let domination_analysis =
            DominationAnalysis::from_graph(&basic_block_graph.graph, basic_block_graph.root_id());
        Self {
            basic_block_graph,
            labels: HashMap::new(),
            agi_version: agi_version.clone(),
            domination_analysis,
            compiled_blocks: HashMap::new(),
            stitched_blocks: HashMap::new(),
            instructions_by_address: HashMap::new(),
        }
    }

    pub fn compile(mut self) -> Result<(Vec<LogicInstruction>, Vec<LogicLabel>), CompilationError> {
        let basic_block_ids = Dfs::new(
            &self.basic_block_graph.graph,
            self.basic_block_graph.root_block_id,
        )
        .iter(&self.basic_block_graph.graph)
        .collect::<Vec<_>>();

        for block_id in basic_block_ids.into_iter() {
            self.compile_block(block_id)?;
        }

        let mut instructions = self.stitch_blocks(self.basic_block_graph.root_block_id)?;
        for mut pass in self.post_compilation_passes() {
            pass.run_until_done(&mut instructions);
        }

        Ok((instructions, self.labels.values().cloned().collect()))
    }

    pub fn post_compilation_passes(&self) -> Vec<Box<dyn PostCompilationPass>> {
        vec![
            Box::new(remove_unreachable_instructions),
            // TODO add an option to disable this pass
            Box::new(make_conditionals_self_contained),
            Box::new(RemoveRedundantGotoInstructionsPass::new()),
        ]
    }

    fn store_instruction(
        &mut self,
        instruction: LogicInstruction,
    ) -> Result<LogicInstruction, CompilationError> {
        let entry = self.instructions_by_address.entry(instruction.address());
        match entry {
            Entry::Occupied(_) => Err(CompilationError::ConflictingInstructionForAddress(
                instruction.address(),
            )),
            Entry::Vacant(vacant_entry) => {
                vacant_entry.insert(instruction.clone());
                Ok(instruction)
            }
        }
    }

    fn find_free_address(&self) -> u16 {
        self.instructions_by_address
            .keys()
            .max()
            .map(|max_address| max_address + 1)
            .unwrap_or(0)
    }

    fn find_block_address(&self, block_id: NodeIndex) -> Result<u16, CompilationError> {
        let Some(block) = self.compiled_blocks.get(&block_id) else {
            return Err(CompilationError::BlockHasNotBeenCompiled(block_id));
        };

        match block {
            CompiledBlock::SinglePath {
                instructions,
                next_id,
                ..
            } => {
                if let Some(first_instruction) = instructions.first() {
                    return Ok(first_instruction.address());
                }

                if let Some(stitched_block) = self.stitched_blocks.get(&block_id)
                    && let Some(first_instruction) = stitched_block.first()
                {
                    return Ok(first_instruction.address());
                }
                if let Some(next_id) = next_id {
                    return self.find_block_address(*next_id);
                } else {
                    return Err(CompilationError::CannotFindAddressForEmptyBlock(block_id));
                }
            }
            CompiledBlock::Conditional { .. } => self
                .stitched_blocks
                .get(&block_id)
                .and_then(|instructions| instructions.first())
                .map(|instruction| instruction.address())
                .ok_or(CompilationError::CannotFindAddressForEmptyBlock(block_id)),
        }
    }

    fn find_or_build_label_for_address(&mut self, address: u16) -> LogicLabel {
        let entry = self.labels.entry(address);
        match entry {
            Entry::Occupied(entry) => entry.get().clone(),
            Entry::Vacant(entry) => entry
                .insert(LogicLabel {
                    address,
                    label: format!("GeneratedLabel{address}"),
                })
                .clone(),
        }
    }

    fn stitch_blocks(
        &mut self,
        block_id: NodeIndex,
    ) -> Result<Vec<LogicInstruction>, CompilationError> {
        let block = self.compiled_blocks.get(&block_id).unwrap().clone();

        if let Some(_) = self.stitched_blocks.get(&block_id) {
            let block_address = self.find_block_address(block_id)?;
            self.find_or_build_label_for_address(block_address);
            let goto_instruction = LogicInstruction::Goto(LogicGoto {
                address: self.find_free_address(),
                jump_address: block_address,
            });
            let goto_instruction = self.store_instruction(goto_instruction)?;
            return Ok(vec![goto_instruction]);
        }

        let instructions = match block {
            CompiledBlock::SinglePath {
                instructions,
                next_id,
                ..
            } => {
                let mut instructions = instructions.clone();
                self.stitched_blocks.insert(block_id, instructions.clone());
                if let Some(next_id) = next_id {
                    instructions.extend(self.stitch_blocks(next_id)?);
                }
                instructions
            }
            CompiledBlock::Conditional {
                condition,
                skip_id,
                then_id,
                ..
            } => {
                let condition = LogicCondition {
                    address: self.find_free_address(),
                    ..condition
                };
                let if_instruction =
                    self.store_instruction(LogicInstruction::Condition(condition.clone()))?;
                self.stitched_blocks.insert(block_id, vec![if_instruction]);

                let skip_instructions = self.stitch_blocks(skip_id)?;
                let skip_address = self.find_block_address(skip_id)?;
                self.find_or_build_label_for_address(skip_address);

                let condition = LogicCondition {
                    skip_address,
                    ..condition
                };
                let if_instruction = LogicInstruction::Condition(condition.clone());
                self.instructions_by_address
                    .insert(condition.address, if_instruction.clone());

                let mut instructions = vec![if_instruction];
                if let Some(then_id) = then_id {
                    instructions.extend(self.stitch_blocks(then_id)?);
                }
                instructions.extend(skip_instructions);

                instructions
            }
        };

        self.stitched_blocks.insert(block_id, instructions.clone());
        Ok(instructions)
    }

    fn compile_command_node(
        &mut self,
        command_node: LogicCommandNode,
    ) -> Result<LogicInstruction, CompilationError> {
        let instruction = LogicInstruction::Command(LogicCommand {
            agi_command: command_node.command.agi_command,
            address: command_node.command.address,
            args: command_node.command.args,
        });

        self.store_instruction(instruction)
    }

    fn generate_else_virtual_return(
        &mut self,
        block_id: NodeIndex,
    ) -> Result<NodeIndex, CompilationError> {
        let command = LogicCommand {
            address: self.find_free_address(),
            agi_command: AGICommand::by_name("return", &self.agi_version)
                .unwrap()
                .clone(),
            args: vec![],
        };
        self.store_instruction(LogicInstruction::Command(command.clone()))?;
        let node = LogicCommandNode {
            metadata: LogicASTNodeMetadata {
                instruction_address: Some(command.address),
            },
            command: command,
            label: None,
        };
        let block = SinglePathBasicBlock {
            label: None,
            commands: vec![node],
        };
        let return_block_id = self
            .basic_block_graph
            .graph
            .add_node(BasicBlock::SinglePath(block));
        self.basic_block_graph.graph.add_edge(
            block_id,
            return_block_id,
            BasicBlockEdgeType::IfElse,
        );
        Ok(return_block_id)
    }

    fn block_instructions(&self, block_id: NodeIndex) -> Vec<LogicInstruction> {
        match self.basic_block_graph.graph.node_weight(block_id) {
            Some(BasicBlock::SinglePath(block)) => block
                .commands
                .iter()
                .filter_map(|node| {
                    self.instructions_by_address
                        .get(&node.command.address)
                        .cloned()
                })
                .collect(),
            _ => vec![],
        }
    }

    fn next_block_id(&self, block_id: NodeIndex) -> Option<NodeIndex> {
        self.basic_block_graph
            .graph
            .directed_neighbor_node_id_of_type(
                block_id,
                Direction::Outgoing,
                BasicBlockEdgeType::Next,
            )
    }

    /// Whether this block is part of a loop that contains no instructions, such as
    /// `Label: goto(Label);`
    fn is_in_empty_loop(&self, block_id: NodeIndex) -> bool {
        let mut visited = HashSet::new();
        let mut current = block_id;
        while let Some(BasicBlock::SinglePath(block)) =
            self.basic_block_graph.graph.node_weight(current)
            && block.commands.is_empty()
            && visited.insert(current)
        {
            match self.next_block_id(current) {
                Some(next) if next == block_id => return true,
                Some(next) => current = next,
                None => break,
            }
        }
        false
    }

    fn compile_block(&mut self, block_id: NodeIndex) -> Result<(), CompilationError> {
        if let Some(_) = self.compiled_blocks.get(&block_id) {
            return Ok(());
        }

        let block = self
            .basic_block_graph
            .graph
            .node_weight(block_id)
            .unwrap()
            .clone();

        let compiled_block = match block {
            BasicBlock::SinglePath(_) if self.is_in_empty_loop(block_id) => {
                // there's nothing else to jump to, so jump to the jump itself
                let address = self.find_free_address();
                let goto = self.store_instruction(LogicInstruction::Goto(LogicGoto {
                    address,
                    jump_address: address,
                }))?;
                self.find_or_build_label_for_address(address);

                CompiledBlock::SinglePath {
                    basic_block_id: block_id,
                    instructions: vec![goto],
                    next_id: None,
                }
            }
            BasicBlock::SinglePath(block) => {
                let instructions = block
                    .commands
                    .iter()
                    .cloned()
                    .map(|command_node| self.compile_command_node(command_node))
                    .collect::<Result<Vec<_>, _>>()?;

                CompiledBlock::SinglePath {
                    basic_block_id: block_id,
                    instructions,
                    next_id: self.next_block_id(block_id),
                }
            }
            BasicBlock::Conditional(block) => {
                let skip_id = if let Some(else_id) = self
                    .basic_block_graph
                    .graph
                    .directed_neighbor_node_id_of_type(
                        block_id,
                        Direction::Outgoing,
                        BasicBlockEdgeType::IfElse,
                    ) {
                    else_id
                } else {
                    // only an if at the very end of the script has no else branch. An if inside
                    // an endless loop has no post dominator either, but it always has one.
                    match self.domination_analysis.immediate_post_dominator(block_id) {
                        Some(ImmediatePostDominator::Node(node_index)) => node_index,
                        Some(ImmediatePostDominator::VirtualRoot) => {
                            let return_block_id = self.generate_else_virtual_return(block_id)?;
                            self.compiled_blocks.insert(
                                return_block_id,
                                CompiledBlock::SinglePath {
                                    basic_block_id: return_block_id,
                                    instructions: self.block_instructions(return_block_id),
                                    next_id: None,
                                },
                            );
                            return_block_id
                        }
                        None => return Err(CompilationError::CannotFindNextBlockAfterIf(block_id)),
                    }
                };

                CompiledBlock::Conditional {
                    basic_block_id: block_id,
                    condition: LogicCondition {
                        // assigned when the block is stitched
                        address: 0,
                        clauses: block.conditions,
                        skip_address: 0,
                    },
                    skip_id,
                    then_id: self
                        .basic_block_graph
                        .graph
                        .directed_neighbor_node_id_of_type(
                            block_id,
                            Direction::Outgoing,
                            BasicBlockEdgeType::IfThen,
                        ),
                }
            }
        };

        self.compiled_blocks.insert(block_id, compiled_block);
        Ok(())
    }
}

pub fn compile_logic_script<FP: FileProvider>(
    source_code: &str,
    script_path: &str,
    word_list: &WordList,
    object_list: &ObjectList,
    agi_version: &AGIVersion,
    file_provider: &FP,
) -> Result<
    (
        LogicProgram,
        Vec<LogicScriptDiagnostic<ParsedLogicArgument>>,
    ),
    CompilationError,
> {
    let raw_program = parse_logic_script_raw(source_code, agi_version)?;
    let (preprocessed_program, identifier_map) = preprocess_logic_script(
        raw_program.as_slice(),
        script_path,
        agi_version,
        file_provider,
    )?;

    // Convert the statements directly: the statement graph's to_statements() is for the
    // decompiler, which has to reconstruct structure that the source already has
    let statements = preprocessed_program
        .iter()
        .map(|stmt| stmt.value.to_parsed())
        .collect::<Vec<_>>();
    let directives = statements
        .iter()
        .filter_map(|stmt| match &stmt.body {
            LogicScriptStatementBody::Directive(directive) => Some(directive.directive.clone()),
            _ => None,
        })
        .collect();
    let identifiers = identifier_map;
    let primitive_statements =
        LogicScriptPrimitiveStatement::from_statements(&statements, &identifiers);
    let primitive_statement_graph = LogicScriptStatementGraph::try_from_statements(
        primitive_statements.as_slice(),
        identifiers.clone(),
    )?;

    let ast_generator = LogicScriptASTGenerator::new(
        primitive_statement_graph,
        identifiers,
        directives,
        word_list.clone(),
        object_list.clone(),
        agi_version.clone(),
    );
    let (ast, _label_map, messages) = ast_generator.generate()?;
    let basic_block_graph = BasicBlockGraph::from_ast(&ast);
    let (instructions, _labels) = LogicCompiler::new(basic_block_graph, agi_version).compile()?;

    Ok((
        LogicProgram {
            instructions,
            messages,
        },
        vec![],
    ))
}

#[cfg(test)]
mod tests {
    use crate::{
        logic::{
            LogicConditionClause, LogicInstruction,
            logic_script::compile::compile::compile_logic_script,
        },
        resources::{encode::Encode, file_provider::FileProvider},
        test_data::uriquest,
    };

    #[test]
    fn smoke_test() {
        let uriquest = uriquest();
        let (compiled, _diagnostics) = compile_logic_script(
            uriquest
                .read_file_utf8("src/logic/0.agilogic")
                .unwrap()
                .as_str(),
            "src/logic/0.agilogic",
            &uriquest.decode_word_list().unwrap(),
            &uriquest.decode_object_list().unwrap(),
            &uriquest.config.agi_version,
            &uriquest,
        )
        .unwrap();

        compiled.encode_to_vec(false).unwrap();
    }

    #[test]
    fn compiles_less_or_equal_and_greater_or_equal() {
        let uriquest = uriquest();
        for (condition, expected) in [
            ("v1 <= 5", ["lessn", "equaln"]),
            ("v1 >= v2", ["greaterv", "equalv"]),
            ("5 <= v1", ["greatern", "equaln"]),
        ] {
            let (compiled, _diagnostics) = compile_logic_script(
                &format!("if ({condition}) {{}}\nreturn();\n"),
                "src/logic/0.agilogic",
                &uriquest.decode_word_list().unwrap(),
                &uriquest.decode_object_list().unwrap(),
                &uriquest.config.agi_version,
                &uriquest,
            )
            .unwrap();

            let LogicInstruction::Condition(instruction) = &compiled.instructions[0] else {
                panic!("expected a condition");
            };
            let LogicConditionClause::Or(clause) = &instruction.clauses[0] else {
                panic!("expected an or clause");
            };
            let names = clause
                .or_tests
                .iter()
                .map(|test| test.test_command.name.as_str())
                .collect::<Vec<_>>();
            assert_eq!(names, expected, "{condition}");
        }
    }

    #[test]
    fn numbers_messages_the_way_the_decompiler_reads_them() {
        let uriquest = uriquest();
        let (compiled, _diagnostics) = compile_logic_script(
            "print(\"new\");\nprint(m1);\nreturn();\n#message 1 \"first\"\n",
            "src/logic/0.agilogic",
            &uriquest.decode_word_list().unwrap(),
            &uriquest.decode_object_list().unwrap(),
            &uriquest.config.agi_version,
            &uriquest,
        )
        .unwrap();

        // message 1 is at index 0, and the message added for the literal follows it
        assert_eq!(compiled.messages.get(&0).unwrap(), "first");
        assert_eq!(compiled.messages.get(&1).unwrap(), "new");

        let args = compiled
            .instructions
            .iter()
            .filter_map(|instruction| match instruction {
                LogicInstruction::Command(command) if command.agi_command.name == "print" => {
                    Some(command.args[0])
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(args, vec![2, 1]);
    }

    #[test]
    fn compiles_words_missing_from_the_word_list() {
        let uriquest = uriquest();
        let (compiled, _diagnostics) = compile_logic_script(
            "if (said(w1014, w65535)) { return(); }\nreturn();\n",
            "src/logic/0.agilogic",
            &uriquest.decode_word_list().unwrap(),
            &uriquest.decode_object_list().unwrap(),
            &uriquest.config.agi_version,
            &uriquest,
        )
        .unwrap();

        let LogicInstruction::Condition(condition) = &compiled.instructions[0] else {
            panic!("expected a condition");
        };
        let LogicConditionClause::Test(test) = &condition.clauses[0] else {
            panic!("expected a test");
        };
        assert_eq!(test.args, vec![1014, 65535]);
    }
}
