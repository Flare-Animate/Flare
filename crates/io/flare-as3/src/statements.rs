//! Recover simple structured bodies. Abandon the whole attempt on any unknown
//! instruction, bad stack, exception handler or unstructured branch. Never execute ABC.
use crate::names::{Names, is_identifier, quoted};
use crate::outline::Signature;
use swf::avm2::types::Op;
use swf::extensions::ReadSwfExt;

fn arguments(stack: &mut Vec<String>, count: u32) -> Option<String> {
    let first = stack.len().checked_sub(count as usize)?;
    Some(stack.split_off(first).join(", "))
}

fn property(receiver: String, name: String) -> Option<String> {
    if receiver == format!("@{name}") {
        Some(name)
    } else if receiver.starts_with('@') {
        None
    } else {
        Some(format!("{receiver}.{name}"))
    }
}

pub(super) fn recover(names: &Names<'_>, sig: &Signature) -> Option<Vec<String>> {
    let abc = names.abc;
    let body = abc
        .method_bodies
        .get(abc.methods.get(sig.method as usize)?.body?.0 as usize)?;
    let code = &body.code;
    if !body.exceptions.is_empty() || code.len() > 16384 {
        return None;
    }
    let mut reader = swf::avm2::read::Reader::new(code);
    let mut stack: Vec<String> = Vec::new();
    let mut ends: Vec<usize> = Vec::new();
    let mut lines = Vec::new();
    let mut returned = false;
    let mut bytes = 0usize;
    let name = |index| {
        let s = names.multiname(index);
        (s.len() <= 256 && is_identifier(&s)).then_some(s)
    };
    while reader.pos(code) < code.len() {
        let at = reader.pos(code);
        if returned || ends.last().is_some_and(|&end| end < at) {
            return None;
        }
        while ends.last() == Some(&at) {
            if !stack.is_empty() {
                return None;
            }
            ends.pop();
            lines.push(format!("{}}}", "    ".repeat(ends.len())));
        }
        let op = reader.read_op().ok()?;
        let depth = ends.len();
        let mut statement = None;
        let value = match op {
            Op::Debug { .. }
            | Op::DebugLine { .. }
            | Op::DebugFile { .. }
            | Op::Nop
            | Op::Label => continue,
            Op::GetLocal { index: 0 } => "this".into(),
            Op::GetLocal { index } => {
                let param = sig.params.get(index.checked_sub(1)? as usize)?;
                let s = param
                    .name
                    .clone()
                    .unwrap_or_else(|| format!("param{index}"));
                if !is_identifier(&s) || s.len() > 256 {
                    return None;
                }
                s
            }
            Op::PushScope if stack.len() == 1 && stack.pop()?.as_str() == "this" => continue,
            Op::PushString { value } => {
                let raw = abc
                    .constant_pool
                    .strings
                    .get(value.0.checked_sub(1)? as usize)?;
                let s = std::str::from_utf8(raw).ok()?;
                if s.chars().count() > 400 || s.contains(['\u{2028}', '\u{2029}']) {
                    return None;
                }
                quoted(s)
            }
            Op::PushByte { value } => (value as i8).to_string(),
            Op::PushShort { value } => value.to_string(),
            Op::PushInt { value } => abc
                .constant_pool
                .ints
                .get(value.0.checked_sub(1)? as usize)?
                .to_string(),
            Op::PushUint { value } => abc
                .constant_pool
                .uints
                .get(value.0.checked_sub(1)? as usize)?
                .to_string(),
            Op::PushDouble { value } => crate::names::number(
                *abc.constant_pool
                    .doubles
                    .get(value.0.checked_sub(1)? as usize)?,
            ),
            Op::PushTrue => "true".into(),
            Op::PushFalse => "false".into(),
            Op::PushNull => "null".into(),
            Op::PushUndefined => "undefined".into(),
            Op::FindPropStrict { index } => format!("@{}", name(index.0)?),
            Op::GetLex { index } => name(index.0)?,
            Op::GetProperty { index } => property(stack.pop()?, name(index.0)?)?,
            Op::SetProperty { index } | Op::InitProperty { index } => {
                let rhs = stack.pop()?;
                let lhs = property(stack.pop()?, name(index.0)?)?;
                statement = Some(format!("{lhs} = {rhs};"));
                String::new()
            }
            Op::ConstructSuper { num_args } => {
                let args = arguments(&mut stack, num_args)?;
                if stack.pop()? != "this" {
                    return None;
                }
                statement = Some(format!("super({args});"));
                String::new()
            }
            Op::CallPropVoid { index, num_args }
            | Op::CallProperty { index, num_args }
            | Op::ConstructProp { index, num_args } => {
                let args = arguments(&mut stack, num_args)?;
                let callee = property(stack.pop()?, name(index.0)?)?;
                let call = format!("{callee}({args})");
                match op {
                    Op::CallPropVoid { .. } => {
                        statement = Some(format!("{call};"));
                        String::new()
                    }
                    Op::ConstructProp { .. } => format!("new {call}"),
                    _ => call,
                }
            }
            Op::Add
            | Op::Subtract
            | Op::Multiply
            | Op::Divide
            | Op::Modulo
            | Op::Equals
            | Op::StrictEquals
            | Op::LessThan
            | Op::GreaterThan => {
                let rhs = stack.pop()?;
                let lhs = stack.pop()?;
                let sign = match op {
                    Op::Add => "+",
                    Op::Subtract => "-",
                    Op::Multiply => "*",
                    Op::Divide => "/",
                    Op::Modulo => "%",
                    Op::Equals => "==",
                    Op::StrictEquals => "===",
                    Op::LessThan => "<",
                    _ => ">",
                };
                format!("({lhs} {sign} {rhs})")
            }
            Op::IfStrictNe { offset }
            | Op::IfStrictEq { offset }
            | Op::IfEq { offset }
            | Op::IfNe { offset }
            | Op::IfTrue { offset }
            | Op::IfFalse { offset } => {
                let end = reader
                    .pos(code)
                    .checked_add(usize::try_from(offset).ok()?)?;
                if depth >= 24 || offset == 0 || end > ends.last().copied().unwrap_or(code.len()) {
                    return None;
                }
                let rhs = stack.pop()?;
                let cond = match op {
                    Op::IfFalse { .. } => rhs,
                    Op::IfTrue { .. } => format!("!({rhs})"),
                    _ => {
                        let sign = match op {
                            Op::IfStrictNe { .. } => "===",
                            Op::IfStrictEq { .. } => "!==",
                            Op::IfEq { .. } => "!=",
                            _ => "==",
                        };
                        format!("{} {sign} {rhs}", stack.pop()?)
                    }
                };
                ends.push(end);
                statement = Some(format!("if ({cond}) {{"));
                String::new()
            }
            Op::ReturnValue | Op::ReturnVoid | Op::Throw => {
                returned = depth == 0;
                statement = Some(match op {
                    Op::ReturnValue => format!("return {};", stack.pop()?),
                    Op::Throw => format!("throw {};", stack.pop()?),
                    _ => "return;".into(),
                });
                String::new()
            }
            _ => return None,
        };
        if let Some(line) = statement {
            if !stack.is_empty() {
                return None;
            }
            bytes += line.len() + 4 * depth;
            lines.push(format!("{}{line}", "    ".repeat(depth)));
        } else {
            bytes += value.len();
            stack.push(value);
        }
        if stack.len() > 128 || bytes > 262144 {
            return None;
        }
    }
    (returned && ends.is_empty() && stack.is_empty()).then_some(lines)
}

#[cfg(all(test, feature = "fixtures"))]
#[path = "statements_tests.rs"]
mod tests;
