use crate::logic::{
    asm::{
        expressions::{
            LogicAndExpression, LogicBooleanExpression, LogicIdentifier, LogicOrExpression,
            LogicTestCall, ParsedLogicArgument,
        },
        literals::{LogicLiteral, LogicLiteralValue, LogicNumberLiteral, LogicStringLiteral},
        operators::LogicBooleanBinaryOperator,
    },
    commands::AGICommandArgType,
    logic_script::{
        compile::ast_generator::ASTGenerationError,
        identifiers::{IdentifierMap, IdentifierMapping},
    },
};

fn flip_binary_operator(operator: LogicBooleanBinaryOperator) -> LogicBooleanBinaryOperator {
    match operator {
        LogicBooleanBinaryOperator::LessThan => LogicBooleanBinaryOperator::GreaterThan,
        LogicBooleanBinaryOperator::LessThanOrEqual => {
            LogicBooleanBinaryOperator::GreaterThanOrEqual
        }
        LogicBooleanBinaryOperator::GreaterThan => LogicBooleanBinaryOperator::LessThan,
        LogicBooleanBinaryOperator::GreaterThanOrEqual => {
            LogicBooleanBinaryOperator::LessThanOrEqual
        }
        LogicBooleanBinaryOperator::Equal => LogicBooleanBinaryOperator::Equal,
        LogicBooleanBinaryOperator::NotEqual => LogicBooleanBinaryOperator::NotEqual,
    }
}

#[derive(Debug, Clone)]
pub enum PrimitiveOrClause {
    TestCall(LogicTestCall<ParsedLogicArgument>),
    NotTestCall(LogicTestCall<ParsedLogicArgument>),
}

#[derive(Debug, Clone)]
pub enum PrimitiveAndClause {
    TestCall(LogicTestCall<ParsedLogicArgument>),
    NotTestCall(LogicTestCall<ParsedLogicArgument>),
    Or(Vec<PrimitiveOrClause>),
}

impl From<Vec<PrimitiveOrClause>> for PrimitiveAndClause {
    fn from(mut clauses: Vec<PrimitiveOrClause>) -> Self {
        if clauses.len() == 1 {
            clauses.remove(0).into()
        } else {
            PrimitiveAndClause::Or(clauses)
        }
    }
}

impl From<PrimitiveOrClause> for PrimitiveAndClause {
    fn from(value: PrimitiveOrClause) -> Self {
        match value {
            PrimitiveOrClause::TestCall(test_call) => PrimitiveAndClause::TestCall(test_call),
            PrimitiveOrClause::NotTestCall(test_call) => PrimitiveAndClause::NotTestCall(test_call),
        }
    }
}

impl PrimitiveAndClause {
    fn try_from_boolean_operation(
        operator: LogicBooleanBinaryOperator,
        left: &ResolvedBinaryOperand,
        right: &ResolvedBinaryOperand,
    ) -> Result<PrimitiveAndClause, ASTGenerationError> {
        match left {
            ResolvedBinaryOperand::Literal(_) => match right {
                ResolvedBinaryOperand::Literal(_) => {
                    return Err(ASTGenerationError::BooleanOperationCannotHaveTwoLiteralOperands);
                }
                ResolvedBinaryOperand::VariableIdentifier { .. } => {
                    PrimitiveAndClause::try_from_boolean_operation(
                        flip_binary_operator(operator),
                        right,
                        left,
                    )
                }
            },
            ResolvedBinaryOperand::VariableIdentifier { name, .. } => {
                let left_arg =
                    ParsedLogicArgument::Identifier(LogicIdentifier { name: name.clone() });
                let (type_suffix, right_arg) = match right {
                    ResolvedBinaryOperand::Literal(literal) => match &literal.value {
                        LogicLiteralValue::String(_) => {
                            return Err(ASTGenerationError::StringLiteralInBooleanOperation);
                        }
                        &LogicLiteralValue::Number(ref number) => (
                            "n",
                            ParsedLogicArgument::Literal(LogicLiteral {
                                value: LogicLiteralValue::Number(number.clone()),
                            }),
                        ),
                    },
                    ResolvedBinaryOperand::VariableIdentifier { name, .. } => (
                        "v",
                        ParsedLogicArgument::Identifier(LogicIdentifier { name: name.clone() }),
                    ),
                };

                Ok(match operator {
                    LogicBooleanBinaryOperator::Equal => {
                        PrimitiveAndClause::TestCall(LogicTestCall {
                            argument_list: vec![left_arg, right_arg],
                            test_name: format!("equal{type_suffix}"),
                        })
                    }
                    LogicBooleanBinaryOperator::NotEqual => {
                        PrimitiveAndClause::NotTestCall(LogicTestCall {
                            argument_list: vec![left_arg, right_arg],
                            test_name: format!("equal{type_suffix}"),
                        })
                    }
                    LogicBooleanBinaryOperator::LessThan => {
                        PrimitiveAndClause::TestCall(LogicTestCall {
                            argument_list: vec![left_arg, right_arg],
                            test_name: format!("less{type_suffix}"),
                        })
                    }
                    LogicBooleanBinaryOperator::GreaterThan => {
                        PrimitiveAndClause::TestCall(LogicTestCall {
                            argument_list: vec![left_arg, right_arg],
                            test_name: format!("greater{type_suffix}"),
                        })
                    }
                    LogicBooleanBinaryOperator::LessThanOrEqual => PrimitiveAndClause::Or(vec![
                        PrimitiveOrClause::TestCall(LogicTestCall {
                            test_name: format!("less{type_suffix}"),
                            argument_list: vec![left_arg.clone(), right_arg.clone()],
                        }),
                        PrimitiveOrClause::TestCall(LogicTestCall {
                            test_name: format!("equal{type_suffix}"),
                            argument_list: vec![left_arg, right_arg],
                        }),
                    ]),
                    LogicBooleanBinaryOperator::GreaterThanOrEqual => PrimitiveAndClause::Or(vec![
                        PrimitiveOrClause::TestCall(LogicTestCall {
                            test_name: format!("greater{type_suffix}"),
                            argument_list: vec![left_arg.clone(), right_arg.clone()],
                        }),
                        PrimitiveOrClause::TestCall(LogicTestCall {
                            test_name: format!("equal{type_suffix}"),
                            argument_list: vec![left_arg, right_arg],
                        }),
                    ]),
                })
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum PrimitiveBooleanExpression {
    TestCall(LogicTestCall<ParsedLogicArgument>),
    NotTestCall(LogicTestCall<ParsedLogicArgument>),
    Or(Vec<PrimitiveOrClause>),
    And(Vec<PrimitiveAndClause>),
}

impl From<PrimitiveOrClause> for PrimitiveBooleanExpression {
    fn from(value: PrimitiveOrClause) -> Self {
        match value {
            PrimitiveOrClause::TestCall(test_call) => {
                PrimitiveBooleanExpression::TestCall(test_call)
            }
            PrimitiveOrClause::NotTestCall(test_call) => {
                PrimitiveBooleanExpression::NotTestCall(test_call)
            }
        }
    }
}

impl From<PrimitiveAndClause> for PrimitiveBooleanExpression {
    fn from(value: PrimitiveAndClause) -> Self {
        match value {
            PrimitiveAndClause::TestCall(test_call) => {
                PrimitiveBooleanExpression::TestCall(test_call)
            }
            PrimitiveAndClause::NotTestCall(test_call) => {
                PrimitiveBooleanExpression::NotTestCall(test_call)
            }
            PrimitiveAndClause::Or(clauses) => PrimitiveBooleanExpression::Or(clauses),
        }
    }
}

impl PrimitiveBooleanExpression {
    pub fn try_from_logic_boolean_expression(
        expression: &LogicBooleanExpression<ParsedLogicArgument>,
        identifiers: &IdentifierMap,
    ) -> Result<Self, ASTGenerationError> {
        let binary_expression =
            BinaryExpression::try_from_logic_boolean_expression(expression, identifiers)?;
        Ok(binary_expression.to_primitive_boolean_expression())
    }
}

#[derive(Debug, Clone)]
pub enum BinaryExpression {
    TestCall(LogicTestCall<ParsedLogicArgument>),
    Not(Box<BinaryExpression>),
    Or(Box<BinaryExpression>, Box<BinaryExpression>),
    And(Box<BinaryExpression>, Box<BinaryExpression>),
}

impl From<PrimitiveOrClause> for BinaryExpression {
    fn from(value: PrimitiveOrClause) -> Self {
        Self::from(PrimitiveBooleanExpression::from(value))
    }
}

impl From<PrimitiveAndClause> for BinaryExpression {
    fn from(value: PrimitiveAndClause) -> Self {
        Self::from(PrimitiveBooleanExpression::from(value))
    }
}

impl From<PrimitiveBooleanExpression> for BinaryExpression {
    fn from(value: PrimitiveBooleanExpression) -> Self {
        match value {
            PrimitiveBooleanExpression::TestCall(test_call) => {
                BinaryExpression::TestCall(test_call)
            }
            PrimitiveBooleanExpression::NotTestCall(test_call) => {
                BinaryExpression::Not(Box::new(BinaryExpression::TestCall(test_call)))
            }
            PrimitiveBooleanExpression::Or(clauses) => {
                if clauses.len() == 1 {
                    Self::from(clauses[0].clone())
                } else {
                    BinaryExpression::Or(
                        Box::new(Self::from(clauses[0].clone())),
                        Box::new(Self::from(PrimitiveBooleanExpression::Or(
                            clauses[1..].to_vec(),
                        ))),
                    )
                }
            }
            PrimitiveBooleanExpression::And(clauses) => {
                if clauses.len() == 1 {
                    Self::from(clauses[0].clone())
                } else {
                    BinaryExpression::And(
                        Box::new(Self::from(clauses[0].clone())),
                        Box::new(Self::from(PrimitiveBooleanExpression::And(
                            clauses[1..].to_vec(),
                        ))),
                    )
                }
            }
        }
    }
}

impl BinaryExpression {
    pub fn try_from_logic_boolean_expression(
        expression: &LogicBooleanExpression<ParsedLogicArgument>,
        identifiers: &IdentifierMap,
    ) -> Result<Self, ASTGenerationError> {
        Ok(match expression {
            LogicBooleanExpression::TestCall(test_call) => Self::TestCall(test_call.clone()),
            LogicBooleanExpression::NotExpression(not_expression) => Self::Not(Box::new(
                Self::try_from_logic_boolean_expression(&not_expression.expression, identifiers)?,
            )),
            LogicBooleanExpression::Identifier(identifier) => Self::TestCall(LogicTestCall {
                test_name: "isset".to_string(),
                argument_list: vec![ParsedLogicArgument::Identifier(identifier.clone())],
            }),
            LogicBooleanExpression::BinaryOperation(operation) => {
                let primitive_and = PrimitiveAndClause::try_from_boolean_operation(
                    operation.operator,
                    &ResolvedBinaryOperand::from_argument(&operation.left, identifiers)?,
                    &ResolvedBinaryOperand::from_argument(&operation.right, identifiers)?,
                )?;
                Self::from(primitive_and)
            }
            LogicBooleanExpression::AndExpression(and_expression) => {
                if and_expression.clauses.len() == 1 {
                    Self::try_from_logic_boolean_expression(
                        &and_expression.clauses[0],
                        identifiers,
                    )?
                } else {
                    BinaryExpression::And(
                        Box::new(Self::try_from_logic_boolean_expression(
                            &and_expression.clauses[0],
                            identifiers,
                        )?),
                        Box::new(Self::try_from_logic_boolean_expression(
                            &LogicBooleanExpression::AndExpression(LogicAndExpression {
                                clauses: and_expression.clauses[1..].to_vec(),
                            }),
                            identifiers,
                        )?),
                    )
                }
            }
            LogicBooleanExpression::OrExpression(or_expression) => {
                if or_expression.clauses.len() == 1 {
                    Self::try_from_logic_boolean_expression(&or_expression.clauses[0], identifiers)?
                } else {
                    BinaryExpression::Or(
                        Box::new(Self::try_from_logic_boolean_expression(
                            &or_expression.clauses[0],
                            identifiers,
                        )?),
                        Box::new(Self::try_from_logic_boolean_expression(
                            &LogicBooleanExpression::OrExpression(LogicOrExpression {
                                clauses: or_expression.clauses[1..].to_vec(),
                            }),
                            identifiers,
                        )?),
                    )
                }
            }
        })
    }

    /// Converts to conjunctive normal form, the only shape AGI bytecode can express: an AND of
    /// terms, each of which is either a single (possibly negated) test or an OR of them.
    pub fn to_primitive_boolean_expression(&self) -> PrimitiveBooleanExpression {
        let mut clauses = self.to_cnf(false);

        if clauses.len() > 1 {
            return PrimitiveBooleanExpression::And(
                clauses.into_iter().map(PrimitiveAndClause::from).collect(),
            );
        }

        PrimitiveAndClause::from(clauses.remove(0)).into()
    }

    /// Returns the clauses that must all be true for this expression (or its negation, if
    /// `negated`) to be true. Each clause is true if any of its tests is. Source order is kept,
    /// because some tests (e.g. `said` and `have.key`) have side effects.
    fn to_cnf(&self, negated: bool) -> Vec<Vec<PrimitiveOrClause>> {
        match (self, negated) {
            (BinaryExpression::TestCall(test_call), false) => {
                vec![vec![PrimitiveOrClause::TestCall(test_call.clone())]]
            }
            (BinaryExpression::TestCall(test_call), true) => {
                vec![vec![PrimitiveOrClause::NotTestCall(test_call.clone())]]
            }
            (BinaryExpression::Not(inner), _) => inner.to_cnf(!negated),
            // By De Morgan's laws, negating an OR gives an AND and vice versa
            (BinaryExpression::And(left, right), false)
            | (BinaryExpression::Or(left, right), true) => {
                let mut clauses = left.to_cnf(negated);
                clauses.extend(right.to_cnf(negated));
                clauses
            }
            // OR distributes over AND: every left clause is combined with every right clause
            (BinaryExpression::Or(left, right), false)
            | (BinaryExpression::And(left, right), true) => {
                let right_clauses = right.to_cnf(negated);
                left.to_cnf(negated)
                    .iter()
                    .flat_map(|left_clause| {
                        right_clauses.iter().map(|right_clause| {
                            left_clause.iter().chain(right_clause).cloned().collect()
                        })
                    })
                    .collect()
            }
        }
    }
}

pub enum ResolvedBinaryOperand {
    Literal(LogicLiteral),
    VariableIdentifier {
        name: String,
        number: u16,
        variable_type: AGICommandArgType,
    },
}

impl ResolvedBinaryOperand {
    pub fn from_argument(
        arg: &ParsedLogicArgument,
        identifiers: &IdentifierMap,
    ) -> Result<Self, ASTGenerationError> {
        Ok(match arg {
            ParsedLogicArgument::Literal(literal) => Self::Literal(literal.clone()),
            ParsedLogicArgument::Identifier(identifier) => {
                let Some(mapping) = identifiers.get(&identifier.name) else {
                    return Err(ASTGenerationError::UnknownIdentifier(
                        identifier.name.clone(),
                    ));
                };

                match mapping {
                    IdentifierMapping::Variable {
                        name,
                        number,
                        variable_type,
                    } => ResolvedBinaryOperand::VariableIdentifier {
                        name: name.clone(),
                        number: *number,
                        variable_type: *variable_type,
                    },
                    IdentifierMapping::ConstantString { value, .. } => {
                        ResolvedBinaryOperand::Literal(LogicLiteral {
                            value: LogicLiteralValue::String(LogicStringLiteral {
                                value: value.clone(),
                            }),
                        })
                    }
                    IdentifierMapping::ConstantNumber { value, .. } => {
                        ResolvedBinaryOperand::Literal(LogicLiteral {
                            value: LogicLiteralValue::Number(LogicNumberLiteral {
                                value: *value as i32,
                            }),
                        })
                    }
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ATOMS: [&str; 3] = ["a", "b", "c"];

    fn atom(name: &str) -> BinaryExpression {
        BinaryExpression::TestCall(LogicTestCall {
            test_name: name.to_string(),
            argument_list: vec![],
        })
    }

    /// Every expression that can be built by applying one level of operators to `inner`
    fn expand(inner: &[BinaryExpression]) -> Vec<BinaryExpression> {
        let mut expressions = inner.to_vec();
        for left in inner {
            expressions.push(BinaryExpression::Not(Box::new(left.clone())));
            for right in inner {
                let (left, right) = (Box::new(left.clone()), Box::new(right.clone()));
                expressions.push(BinaryExpression::And(left.clone(), right.clone()));
                expressions.push(BinaryExpression::Or(left, right));
            }
        }
        expressions
    }

    fn atom_value(test_call: &LogicTestCall<ParsedLogicArgument>, assignment: u8) -> bool {
        let index = ATOMS
            .iter()
            .position(|a| *a == test_call.test_name)
            .unwrap();
        assignment & (1 << index) != 0
    }

    fn evaluate(expression: &BinaryExpression, assignment: u8) -> bool {
        match expression {
            BinaryExpression::TestCall(test_call) => atom_value(test_call, assignment),
            BinaryExpression::Not(inner) => !evaluate(inner, assignment),
            BinaryExpression::And(l, r) => evaluate(l, assignment) && evaluate(r, assignment),
            BinaryExpression::Or(l, r) => evaluate(l, assignment) || evaluate(r, assignment),
        }
    }

    fn evaluate_primitive(expression: &PrimitiveBooleanExpression, assignment: u8) -> bool {
        match expression {
            PrimitiveBooleanExpression::TestCall(t) => atom_value(t, assignment),
            PrimitiveBooleanExpression::NotTestCall(t) => !atom_value(t, assignment),
            PrimitiveBooleanExpression::Or(clauses) => clauses
                .iter()
                .any(|c| evaluate_primitive(&c.clone().into(), assignment)),
            PrimitiveBooleanExpression::And(clauses) => clauses
                .iter()
                .all(|c| evaluate_primitive(&c.clone().into(), assignment)),
        }
    }

    #[test]
    fn lowering_preserves_truth_table() {
        let atoms: Vec<_> = ATOMS.iter().map(|name| atom(name)).collect();

        for expression in expand(&expand(&atoms)) {
            let primitive = expression.to_primitive_boolean_expression();
            for assignment in 0..(1 << ATOMS.len()) {
                assert_eq!(
                    evaluate_primitive(&primitive, assignment),
                    evaluate(&expression, assignment),
                    "assignment {assignment:03b} of {expression:?}"
                );
            }
        }
    }

    #[test]
    fn lowering_keeps_source_order() {
        let [a, b, c] = ATOMS.map(|name| Box::new(atom(name)));
        let expression = BinaryExpression::And(a, Box::new(BinaryExpression::And(b, c)));

        let PrimitiveBooleanExpression::And(clauses) = expression.to_primitive_boolean_expression()
        else {
            panic!("Expected an And expression");
        };
        let names: Vec<_> = clauses
            .iter()
            .map(|clause| match clause {
                PrimitiveAndClause::TestCall(test_call) => test_call.test_name.as_str(),
                _ => panic!("Expected a test call"),
            })
            .collect();

        assert_eq!(names, ATOMS);
    }
}
