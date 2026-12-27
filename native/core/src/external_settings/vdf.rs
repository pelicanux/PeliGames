use serde_json::{Map, Value};
pub(crate) fn vdf(text: &str) -> Result<Value, String> {
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut tokens = Vec::new();
    while i < bytes.len() {
        if bytes[i].is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if bytes[i..].starts_with(b"//") {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if matches!(bytes[i], b'{' | b'}') {
            tokens.push((bytes[i] as char).to_string());
            i += 1;
            continue;
        }
        if bytes[i] != b'"' {
            return Err("Formato VDF não suportado; a configuração foi preservada.".into());
        }
        i += 1;
        let mut value = Vec::new();
        let mut closed = false;
        while i < bytes.len() {
            if bytes[i] == b'"' {
                i += 1;
                closed = true;
                break;
            }
            if bytes[i] == b'\\' && i + 1 < bytes.len() && matches!(bytes[i + 1], b'"' | b'\\') {
                i += 1;
            }
            value.push(bytes[i]);
            i += 1;
        }
        if !closed {
            return Err("Texto VDF incompleto.".into());
        }
        tokens.push(format!(
            "s{}",
            String::from_utf8(value).map_err(|_| "Texto VDF inválido.")?
        ));
    }
    fn map(tokens: &[String], i: &mut usize, depth: usize, nested: bool) -> Result<Value, String> {
        if depth > 64 {
            return Err("VDF profundo demais.".into());
        }
        let mut result = Map::new();
        while *i < tokens.len() {
            if tokens[*i] == "}" {
                if !nested {
                    return Err("VDF inválido.".into());
                }
                *i += 1;
                return Ok(Value::Object(result));
            }
            let key = tokens[*i]
                .strip_prefix('s')
                .ok_or("Chave VDF inválida.")?
                .to_string();
            *i += 1;
            let token = tokens.get(*i).ok_or("Valor VDF ausente.")?;
            *i += 1;
            let value = if token == "{" {
                map(tokens, i, depth + 1, true)?
            } else {
                Value::String(token.strip_prefix('s').ok_or("Valor VDF inválido.")?.into())
            };
            if result.keys().any(|k| k.eq_ignore_ascii_case(&key)) {
                return Err("Chave VDF duplicada.".into());
            }
            result.insert(key, value);
        }
        if nested {
            return Err("Bloco VDF incompleto.".into());
        }
        Ok(Value::Object(result))
    }
    map(&tokens, &mut 0, 0, false)
}
