# MokaIR

MokaIR is mokapot's register-based, scalar SSA representation of a JVM method, exposing semantic operations and control flow without the operand stack or local slots.

## Construction

`MokaIRMethod::from_method` lifts a method with a body, emitting only blocks reachable from entry.
The IR owns its graph and source map and borrows JVM metadata and operands from the declaring class.
Keep the class alive while using the IR.
Malformed or unsupported bytecode, or invalid frame state, returns `MokaIRBuildError`; there is no partial method.
The error exposes a flat `kind` and an optional bytecode `pc`; method-entry and synthetic-state failures have no PC.

## Blocks

A method is an unordered set of maximal basic blocks addressed by opaque `BlockId`s.
The `entry` field identifies the entry block and its arguments.
Each block has a `kind` (`Code`, or a `LandingPad` defining the caught exception), entry-bound `parameters`, ordered `operations`, and exactly one `terminator`.

A terminator's ordered `Successor` arms are the authoritative control-flow edges.
An arm is a block edge carrying a target, arguments, and a `ControlTransfer` — unconditional, conditional (`BranchGuard`), or exceptional (a `None` catch type is catch-all) — or an unwind exit.
Parallel arms stay distinct, preserving switch cases and handler precedence.

## Values

Every operand is one method-local `ValueId`, defined by the receiver, a method parameter, a landing pad's caught exception, a block parameter, or an operation.
`Operation::Definition` produces a value; `Operation::Effect` (a write or a void call) only orders effects.

A `BlockParameter` is bound on entry from the arguments of each incoming arm, which line up with the target's parameters; `entry` supplies the entry block's arguments likewise.
Loop-carried arguments make the graph cyclic, and a parameter forwarding a single value is eliminated, so parameters mark genuine joins.

Instructions are addressed structurally, not by identity: an `InstructionLocation` (block parameter, operation, or terminator) resolved through `instruction`.
`BlockId` and `ValueId` are opaque and method-local.

## Exceptions

A fallible definition or effect ends its block with a `Try`: an unguarded normal arm, then exceptional arms in exception-table order, then a trailing unwind arm unless a handler catches all.
The operation's value is available only on the normal arm; exceptional arms see pre-operation locals.
Every return may unwind, so `Return` and `Throw` have only exceptional arms.
Each handler context begins with a landing-pad block defining its caught exception.
Legacy `jsr`/`ret` subroutines are unmodeled: any occurrence, reachable or not, is rejected.

## Source provenance

`source_map` is a sparse, bidirectional relation, not a bijection: `instructions_at(pc)` yields the IR locations of a JVM instruction, `origin_of(location)` the program counter of an IR location, and either may be empty.
Erased stack/local operations may have no IR node; block parameters, landing pads, and unwind arms may have no origin.
For coverage, mark the locations of each covered program counter, and never infer coverage for a location with no origin.

## Path conditions

The `mokapot::ir::condition` module defines branch guards and the `Literal`, `Predicate`, and `PredicateOperand` types they use.
`PathCondition::analyze`, in `mokapot::analysis::path_condition`, computes a disjunction of conjunctions of literals for each reachable block.
The returned predicates borrow JVM constants from the declaring class and can outlive the IR.
Constant SSA definitions are substituted into guards before propagation, so known integer and null tests can be resolved and equivalent tests can share a literal.
`is_contradiction` reports `⊥`; blocks reachable only under a contradiction are omitted.
`analyze_with_budget` accepts a `SolvingBudget` for semantic minimization.
