//! The binary VDF in which Steam keeps the programs added by the person. What is not understood
//! is refused, because the file is written again whole.

const MAP: u8 = 0;
const TEXT: u8 = 1;
const NUMBER: u8 = 2;
const END: u8 = 8;
const INVALID: &str =
    "O arquivo de atalhos da Steam tem um formato desconhecido e não foi alterado.";
/// Shortcuts have three levels.
const DEEPEST: usize = 16;

/// Texts stay as bytes: Steam does not promise UTF-8.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Value {
    Map(Vec<(Vec<u8>, Value)>),
    Text(Vec<u8>),
    Number(u32),
}

pub(super) type Entries = Vec<(Vec<u8>, Value)>;

pub(super) fn text(value: impl AsRef<[u8]>) -> Value {
    Value::Text(value.as_ref().to_vec())
}

/// Steam changed the case of some names over time.
pub(super) fn get<'a>(entries: &'a Entries, name: &str) -> Option<&'a Value> {
    let same = |key: &[u8]| key.eq_ignore_ascii_case(name.as_bytes());
    entries.iter().find(|(key, _)| same(key)).map(|(_, value)| value)
}

pub(super) fn set(entries: &mut Entries, name: &str, value: Value) {
    match entries.iter_mut().find(|(key, _)| key.eq_ignore_ascii_case(name.as_bytes())) {
        Some((_, old)) => *old = value,
        None => entries.push((name.into(), value)),
    }
}

pub(super) fn parse(bytes: &[u8]) -> Result<Entries, String> {
    let mut rest = bytes;
    let entries = map(&mut rest, 0).filter(|_| rest.is_empty()).ok_or(INVALID)?;
    if write(&entries) == bytes { Ok(entries) } else { Err(INVALID.into()) }
}

fn string(rest: &mut &[u8]) -> Option<Vec<u8>> {
    let end = rest.iter().position(|byte| *byte == 0)?;
    let value = rest[..end].to_vec();
    *rest = &rest[end + 1..];
    Some(value)
}

fn map(rest: &mut &[u8], depth: usize) -> Option<Entries> {
    let mut entries = Vec::new();
    loop {
        let (kind, after) = rest.split_first()?;
        *rest = after;
        if *kind == END {
            return Some(entries);
        }
        let name = string(rest)?;
        let value = match *kind {
            MAP if depth < DEEPEST => Value::Map(map(rest, depth + 1)?),
            TEXT => Value::Text(string(rest)?),
            NUMBER => {
                let (number, after) = rest.split_first_chunk::<4>()?;
                *rest = after;
                Value::Number(u32::from_le_bytes(*number))
            }
            _ => return None,
        };
        entries.push((name, value));
    }
}

pub(super) fn write(entries: &Entries) -> Vec<u8> {
    let mut bytes = Vec::new();
    write_map(entries, &mut bytes);
    bytes
}

fn write_map(entries: &Entries, bytes: &mut Vec<u8>) {
    for (name, value) in entries {
        bytes.push(match value {
            Value::Map(_) => MAP,
            Value::Text(_) => TEXT,
            Value::Number(_) => NUMBER,
        });
        bytes.extend(name);
        bytes.push(0);
        match value {
            Value::Map(entries) => write_map(entries, bytes),
            Value::Text(text) => {
                bytes.extend(text);
                bytes.push(0);
            }
            Value::Number(number) => bytes.extend(number.to_le_bytes()),
        }
    }
    bytes.push(END);
}
