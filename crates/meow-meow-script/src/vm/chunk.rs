//! Meowbyte chunks (meowbyte slice C): the instruction encoding, constant
//! pool, line table and a disassembler.
//!
//! Instructions are 32 bits: an 8-bit opcode in the low byte, then operands
//! `A B C` (8 bits each), `A Bx` (Bx unsigned 16) or `A sBx` (signed 16,
//! stored with a bias). `R[n]` is register `n` of the current frame, `K[n]`
//! constant `n` and `U[n]` upvalue `n` of the running closure.
use std::fmt::Write as _;
use std::sync::Arc;

use super::resolve::UpvalueDesc;
use crate::token::Unit;

pub type Instruction = u32;

/// Which operands an opcode uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Abc,
    ABx,
    AsBx,
}

macro_rules! opcodes {
    ($($name:ident = $format:ident, $mnemonic:literal;)*) => {
        #[repr(u8)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum OpCode { $($name,)* }

        impl OpCode {
            pub const ALL: &'static [OpCode] = &[$(OpCode::$name,)*];

            pub fn format(self) -> Format {
                match self { $(OpCode::$name => Format::$format,)* }
            }

            pub fn mnemonic(self) -> &'static str {
                match self { $(OpCode::$name => $mnemonic,)* }
            }
        }

        impl TryFrom<u8> for OpCode {
            type Error = u8;
            fn try_from(byte: u8) -> Result<Self, u8> {
                OpCode::ALL.get(byte as usize).copied().ok_or(byte)
            }
        }
    };
}

opcodes! {
    // R[A] = R[B]
    Move = Abc, "MOVE";
    // R[A] = K[Bx]
    LoadK = ABx, "LOADK";
    // R[A] = null
    LoadNull = Abc, "LOADNULL";
    // R[A] = (B != 0)
    LoadBool = Abc, "LOADBOOL";
    // R[A] = U[B]
    GetUpval = Abc, "GETUPVAL";
    // U[B] = R[A]
    SetUpval = Abc, "SETUPVAL";
    // R[A] = module slot Bx
    GetModule = ABx, "GETMODULE";
    // module slot Bx = R[A]
    SetModule = ABx, "SETMODULE";
    // R[A] = builtin Bx
    GetBuiltin = ABx, "GETBUILTIN";
    // R[A] = {}
    NewTable = Abc, "NEWTABLE";
    // R[A] = [R[A+1] .. R[A+B]]
    NewArray = Abc, "NEWARRAY";
    // R[A] = R[B][K[C]]
    GetField = Abc, "GETFIELD";
    // R[A][K[B]] = R[C]
    SetField = Abc, "SETFIELD";
    // R[A] = R[B][R[C]]
    GetIndex = Abc, "GETINDEX";
    // R[A][R[B]] = R[C]
    SetIndex = Abc, "SETINDEX";
    // R[A] = R[B] op R[C]
    Add = Abc, "ADD";
    Sub = Abc, "SUB";
    Mul = Abc, "MUL";
    Div = Abc, "DIV";
    Rem = Abc, "REM";
    Eq = Abc, "EQ";
    Ne = Abc, "NE";
    Lt = Abc, "LT";
    Le = Abc, "LE";
    // R[A] = -R[B] / !R[B]
    Neg = Abc, "NEG";
    Not = Abc, "NOT";
    // pc += sBx
    Jmp = AsBx, "JMP";
    // if !truthy(R[A]) pc += sBx
    JmpIfFalse = AsBx, "JMPIFFALSE";
    // if truthy(R[A]) pc += sBx
    JmpIfTrue = AsBx, "JMPIFTRUE";
    // R[A] .. R[A+C-1] = R[A](R[A+1] .. R[A+B])
    Call = Abc, "CALL";
    // return R[A] if B == 1, nothing if B == 0
    Return = Abc, "RETURN";
    // R[A] = closure over prototype Bx
    Closure = ABx, "CLOSURE";
    // close open upvalues at or above R[A]
    Close = Abc, "CLOSE";
    // R[A+1] = 0; R[A] becomes the iterated array (a copy taken now)
    IterPrep = Abc, "ITERPREP";
    // if R[A+1] < len(R[A]) { R[A+2] = R[A][R[A+1]]; R[A+1] += 1 } else pc += sBx
    IterNext = AsBx, "ITERNEXT";
    // R[A].push(R[B])
    Append = Abc, "APPEND";
    // R[A] = R[A].(R[A+1] as name)(R[A+2] .. R[A+1+B]): a method call
    Invoke = Abc, "INVOKE";
    // R[A] = record type of B fields (R[A+1+2i] name, R[A+2+2i] type tag)
    MakeRecord = Abc, "MAKERECORD";
    // runtime error with message K[Bx]
    Fail = ABx, "FAIL";
    // R[A] = first match of selector R[C] under R[B] (a component; anything
    // else queries the world)
    Query = Abc, "QUERY";
    // R[A] = the module that source specifier K[Bx] names (loaded and run once)
    ImportModule = ABx, "IMPORTMODULE";
    // R[A] = export K[C] of module R[B]
    GetExport = Abc, "GETEXPORT";
    // R[A] = a new component tree for component type K[Bx]
    Tree = ABx, "TREE";
    // tree R[A], name R[A+1], args R[A+2] .. R[A+1+B]; C: 0 constructor,
    // 1 builder call, 2 property (one value)
    TreeOp = Abc, "TREEOP";
    // a body statement's value R[B] joins tree R[A]: a tree is a child, a
    // live component is attached, a string is positional
    TreeAdd = Abc, "TREEADD";
    // tree R[A] keeps closure R[B] as its deferred body (effect profile C)
    TreeDefer = Abc, "TREEDEFER";
    // finish tree R[A]: canonical type, operation IDs, validation
    TreeEnd = Abc, "TREEEND";
    // in a session, a tree in R[A] is registered and becomes its component
    Live = Abc, "LIVE";
    // an expression statement's value R[A]: a tree is emitted (spawned),
    // a live component attached to the world root
    StmtValue = Abc, "STMTVALUE";
    // R[A] = R[B][R[C] as a field name] (a function with over 256 constants)
    GetFieldR = Abc, "GETFIELDR";
    // R[A][R[B] as a field name] = R[C]
    SetFieldR = Abc, "SETFIELDR";
    // module export R[B] (a name) keeps tree R[A] as its template (`import ast`)
    Template = Abc, "TEMPLATE";
    // R[A] = a copy of the template of export K[C] of module R[B]
    GetTemplate = Abc, "GETTEMPLATE";
    // R[A] = the live instance of top-level tree C of module R[B]
    GetPositional = Abc, "GETPOSITIONAL";
    // R[A] = a copy of top-level tree C of module R[B]
    GetPositionalAst = Abc, "GETPOSITIONALAST";
    // keyframe pass guard: skip this statement (pc += sBx) in the other
    // pass; A = 255 audio, 254 visual, else a register whose component
    // type decides
    PhaseGuard = AsBx, "PHASEGUARD";
}

/// The range of a signed jump offset.
pub const SBX_MIN: i32 = -(u16::MAX as i32 / 2);
pub const SBX_MAX: i32 = u16::MAX as i32 / 2 + 1;
const SBX_BIAS: i32 = u16::MAX as i32 / 2;

pub fn abc(op: OpCode, a: u8, b: u8, c: u8) -> Instruction {
    debug_assert_eq!(op.format(), Format::Abc, "{op:?}");
    op as u32 | (a as u32) << 8 | (b as u32) << 16 | (c as u32) << 24
}

pub fn abx(op: OpCode, a: u8, bx: u16) -> Instruction {
    debug_assert_eq!(op.format(), Format::ABx, "{op:?}");
    op as u32 | (a as u32) << 8 | (bx as u32) << 16
}

pub fn asbx(op: OpCode, a: u8, sbx: i32) -> Instruction {
    debug_assert_eq!(op.format(), Format::AsBx, "{op:?}");
    assert!((SBX_MIN..=SBX_MAX).contains(&sbx), "jump offset {sbx} out of range");
    op as u32 | (a as u32) << 8 | ((sbx + SBX_BIAS) as u32) << 16
}

/// One instruction's fields; which ones mean something depends on
/// [`OpCode::format`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decoded {
    pub op: OpCode,
    pub a: u8,
    pub b: u8,
    pub c: u8,
    pub bx: u16,
    pub sbx: i32,
}

pub fn decode(instruction: Instruction) -> Result<Decoded, u8> {
    let op = OpCode::try_from(instruction as u8)?;
    let bx = (instruction >> 16) as u16;
    Ok(Decoded {
        op,
        a: (instruction >> 8) as u8,
        b: (instruction >> 16) as u8,
        c: (instruction >> 24) as u8,
        bx,
        sbx: bx as i32 - SBX_BIAS,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub enum Constant {
    Number(f64),
    String(Box<str>),
    Dimension(f64, Unit),
    /// A name nothing declares, evaluated as a symbolic identifier.
    Symbol(Box<str>),
    TypeTag(crate::types::TypeTag),
}

/// A compiled function: its code, constants, line table, the upvalues its
/// closures capture and the prototypes of the functions it creates.
#[derive(Debug, Clone, Default)]
pub struct Proto {
    pub name: String,
    pub params: u8,
    /// Registers a frame needs: locals plus the compiler's temporaries.
    pub max_registers: u8,
    pub upvalues: Vec<UpvalueDesc>,
    pub code: Vec<Instruction>,
    /// The source line of each instruction (parallel to `code`; 0 = none).
    pub lines: Vec<u32>,
    pub constants: Vec<Constant>,
    pub protos: Vec<Arc<Proto>>,
    /// Effect profiles of deferred component bodies (`TREEDEFER`'s C).
    pub effect_profiles: Vec<crate::KeyframeEffectProfile>,
}

impl Proto {
    pub fn new(name: impl Into<String>, params: u8) -> Self {
        Self {
            name: name.into(),
            params,
            ..Self::default()
        }
    }

    /// Append an instruction from source line `line`; returns its index.
    pub fn emit(&mut self, instruction: Instruction, line: u32) -> usize {
        self.code.push(instruction);
        self.lines.push(line);
        self.code.len() - 1
    }

    /// The index of `constant`, adding it once.
    pub fn constant(&mut self, constant: Constant) -> u16 {
        let found = self.constants.iter().position(|existing| match (existing, &constant) {
            // Compare bits so 0.0 and -0.0 (and NaN) stay distinct.
            (Constant::Number(a), Constant::Number(b)) => a.to_bits() == b.to_bits(),
            (a, b) => a == b,
        });
        let index = found.unwrap_or_else(|| {
            self.constants.push(constant);
            self.constants.len() - 1
        });
        u16::try_from(index).expect("more than 65535 constants in one function")
    }

    /// Point the jump at `at` to land on `target`.
    pub fn patch_jump(&mut self, at: usize, target: usize) {
        let decoded = decode(self.code[at]).expect("valid instruction");
        let offset = target as i32 - (at as i32 + 1);
        self.code[at] = asbx(decoded.op, decoded.a, offset);
    }

    pub fn line_of(&self, pc: usize) -> Option<u32> {
        self.lines.get(pc).copied().filter(|line| *line != 0)
    }
}

/// The 1-based source line where `span` starts.
pub fn line_of_span(span: &crate::ast::Span, source: &str) -> u32 {
    span.line_column(source).0 as u32
}

/// A readable listing of `proto` and the functions it creates.
pub fn disassemble(proto: &Proto) -> String {
    let mut out = String::new();
    disassemble_into(proto, &mut out, 0);
    out
}

fn disassemble_into(proto: &Proto, out: &mut String, depth: usize) {
    let indent = "  ".repeat(depth);
    let _ = writeln!(
        out,
        "{indent}function {} (params {}, registers {}, upvalues {})",
        proto.name,
        proto.params,
        proto.max_registers,
        proto.upvalues.len()
    );
    for (index, upvalue) in proto.upvalues.iter().enumerate() {
        let source = if upvalue.from_parent_local { "local r" } else { "upvalue u" };
        let _ = writeln!(out, "{indent}  upvalue u{index}: {} ({source}{})", upvalue.name, upvalue.index);
    }
    for (pc, instruction) in proto.code.iter().enumerate() {
        let line = proto.line_of(pc).map_or_else(|| "-".to_string(), |line| line.to_string());
        let text = match decode(*instruction) {
            Ok(decoded) => operands(proto, pc, decoded),
            Err(byte) => format!("<invalid opcode {byte}>"),
        };
        let _ = writeln!(out, "{indent}  {pc:>4} [{line:>3}] {text}");
    }
    for child in &proto.protos {
        disassemble_into(child, out, depth + 1);
    }
}

fn operands(proto: &Proto, pc: usize, d: Decoded) -> String {
    let constant = |index: u16| match proto.constants.get(index as usize) {
        Some(Constant::Number(n)) => format!("{n:?}"),
        Some(Constant::String(s)) => format!("{s:?}"),
        Some(Constant::Dimension(n, unit)) => format!("{n:?}{unit:?}"),
        Some(Constant::Symbol(s)) => format!("#{s}"),
        Some(Constant::TypeTag(tag)) => format!("<{}>", tag.name()),
        None => "?".into(),
    };
    let name = d.op.mnemonic();
    match d.op {
        OpCode::LoadK => format!("{name:<11} r{} k{} ; {}", d.a, d.bx, constant(d.bx)),
        OpCode::GetModule | OpCode::SetModule => format!("{name:<11} r{} m{}", d.a, d.bx),
        OpCode::GetBuiltin => format!("{name:<11} r{} b{}", d.a, d.bx),
        OpCode::Closure => format!("{name:<11} r{} p{}", d.a, d.bx),
        OpCode::Fail | OpCode::ImportModule => format!("{name:<11} r{} k{} ; {}", d.a, d.bx, constant(d.bx)),
        OpCode::GetExport => format!("{name:<11} r{} r{} k{} ; {}", d.a, d.b, d.c, constant(d.c as u16)),
        OpCode::Tree => format!("{name:<11} r{} k{} ; {}", d.a, d.bx, constant(d.bx)),
        OpCode::TreeEnd | OpCode::Live | OpCode::StmtValue => format!("{name:<11} r{}", d.a),
        OpCode::TreeAdd => format!("{name:<11} r{} r{}", d.a, d.b),
        OpCode::TreeOp | OpCode::TreeDefer => format!("{name:<11} r{} {} {}", d.a, d.b, d.c),
        OpCode::PhaseGuard => format!("{name:<11} {} {:+} ; to {}", d.a, d.sbx, pc as i32 + 1 + d.sbx),
        OpCode::Append => format!("{name:<11} r{} r{}", d.a, d.b),
        OpCode::Invoke | OpCode::MakeRecord => format!("{name:<11} r{} {}", d.a, d.b),
        OpCode::GetUpval | OpCode::SetUpval => format!("{name:<11} r{} u{}", d.a, d.b),
        OpCode::GetField => format!("{name:<11} r{} r{} k{} ; {}", d.a, d.b, d.c, constant(d.c as u16)),
        OpCode::SetField => format!("{name:<11} r{} k{} r{} ; {}", d.a, d.b, d.c, constant(d.b as u16)),
        OpCode::LoadNull | OpCode::NewTable | OpCode::Close | OpCode::IterPrep => {
            format!("{name:<11} r{}", d.a)
        }
        OpCode::LoadBool => format!("{name:<11} r{} {}", d.a, d.b != 0),
        OpCode::Move | OpCode::Neg | OpCode::Not => format!("{name:<11} r{} r{}", d.a, d.b),
        OpCode::NewArray => format!("{name:<11} r{} {}", d.a, d.b),
        OpCode::Call => format!("{name:<11} r{} {} {}", d.a, d.b, d.c),
        OpCode::Return => format!("{name:<11} r{} {}", d.a, d.b),
        OpCode::Jmp => format!("{name:<11} {:+} ; to {}", d.sbx, pc as i32 + 1 + d.sbx),
        OpCode::JmpIfFalse | OpCode::JmpIfTrue | OpCode::IterNext => {
            format!("{name:<11} r{} {:+} ; to {}", d.a, d.sbx, pc as i32 + 1 + d.sbx)
        }
        _ => format!("{name:<11} r{} r{} r{}", d.a, d.b, d.c),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_opcode_round_trips_its_operands() {
        for &op in OpCode::ALL {
            let (instruction, expect) = match op.format() {
                Format::Abc => (abc(op, 1, 254, 255), (1, 254, 255, None)),
                Format::ABx => (abx(op, 7, 65535), (7, 255, 255, Some(65535))),
                Format::AsBx => (asbx(op, 3, -1200), (3, 0, 0, None)),
            };
            let d = decode(instruction).unwrap();
            assert_eq!(d.op, op);
            assert_eq!(d.a, expect.0);
            match op.format() {
                Format::Abc => assert_eq!((d.b, d.c), (expect.1, expect.2)),
                Format::ABx => assert_eq!(Some(d.bx), expect.3),
                Format::AsBx => assert_eq!(d.sbx, -1200),
            }
        }
    }

    #[test]
    fn jump_offsets_cover_their_range() {
        for sbx in [SBX_MIN, -1, 0, 1, SBX_MAX] {
            assert_eq!(decode(asbx(OpCode::Jmp, 0, sbx)).unwrap().sbx, sbx);
        }
        assert_eq!(decode(255), Err(255));
    }

    #[test]
    fn constants_are_shared_and_jumps_patch() {
        let mut proto = Proto::new("f", 0);
        assert_eq!(proto.constant(Constant::Number(1.0)), 0);
        assert_eq!(proto.constant(Constant::String("a".into())), 1);
        assert_eq!(proto.constant(Constant::Number(1.0)), 0);
        assert_eq!(proto.constant(Constant::Number(-0.0)), 2);
        let jump = proto.emit(asbx(OpCode::Jmp, 0, 0), 1);
        proto.emit(abc(OpCode::LoadNull, 0, 0, 0), 2);
        proto.emit(abc(OpCode::LoadNull, 1, 0, 0), 3);
        proto.patch_jump(jump, 3);
        assert_eq!(decode(proto.code[jump]).unwrap().sbx, 2);
    }

    #[test]
    fn disassembly_lists_instructions_lines_and_children() {
        let mut child = Proto::new("inner", 0);
        child.upvalues.push(UpvalueDesc { name: "n".into(), from_parent_local: true, index: 0 });
        child.emit(abc(OpCode::GetUpval, 0, 0, 0), 4);
        child.emit(abc(OpCode::Return, 0, 1, 0), 4);
        let mut proto = Proto::new("counter", 0);
        proto.max_registers = 2;
        let one = proto.constant(Constant::Number(1.0));
        proto.emit(abx(OpCode::LoadK, 0, one), 2);
        proto.emit(abx(OpCode::Closure, 1, 0), 3);
        proto.emit(abc(OpCode::Return, 1, 1, 0), 3);
        proto.protos.push(Arc::new(child));
        let expected = "\
function counter (params 0, registers 2, upvalues 0)
     0 [  2] LOADK       r0 k0 ; 1.0
     1 [  3] CLOSURE     r1 p0
     2 [  3] RETURN      r1 1
  function inner (params 0, registers 0, upvalues 1)
    upvalue u0: n (local r0)
       0 [  4] GETUPVAL    r0 u0
       1 [  4] RETURN      r0 1
";
        assert_eq!(disassemble(&proto), expected);
    }

    #[test]
    fn statement_spans_give_instruction_lines() {
        let source = "let a = 1\n\nlet b = a";
        let tokens = crate::MeowMeowTokenizer::new(source).tokenize().unwrap();
        let program = crate::MeowMeowParser::new(tokens).parse_program_block().unwrap();
        let lines: Vec<_> = (0..program.statements.len())
            .map(|i| line_of_span(program.span_of(i).unwrap(), source))
            .collect();
        assert_eq!(lines, [1, 3]);
    }
}
