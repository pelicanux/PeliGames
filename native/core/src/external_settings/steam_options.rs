#[derive(Debug)]
enum Token {
    /// A quoted string: its text (unescaped) and its byte range, quotes included.
    Text(String, std::ops::Range<usize>),
    Open(usize),
    Close(usize),
}
fn tokens(text: &str) -> Result<Vec<Token>, String> {
    let bytes = text.as_bytes();
    let mut list = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => {
                let start = index;
                let mut value = Vec::new();
                index += 1;
                loop {
                    let Some(&byte) = bytes.get(index) else {
                        return Err("localconfig.vdf incompleto.".into());
                    };
                    match byte {
                        b'\\' if index + 1 < bytes.len() => {
                            value.push(bytes[index + 1]);
                            index += 2;
                        }
                        b'"' => break,
                        _ => {
                            value.push(byte);
                            index += 1;
                        }
                    }
                }
                index += 1;
                list.push(Token::Text(
                    String::from_utf8_lossy(&value).into_owned(),
                    start..index,
                ));
            }
            b'{' => {
                list.push(Token::Open(index));
                index += 1;
            }
            b'}' => {
                list.push(Token::Close(index));
                index += 1;
            }
            b'/' if bytes.get(index + 1) == Some(&b'/') => {
                while index < bytes.len() && bytes[index] != b'\n' {
                    index += 1;
                }
            }
            _ => index += 1,
        }
    }
    Ok(list)
}
/// One `"key" { ... }` block: where its braces are and its children's token range.
struct Block {
    open: usize,
    close: usize,
    first: usize,
    end: usize,
}
/// Finds the child block `key` (case-insensitive) among the tokens `from..to`.
fn child(list: &[Token], from: usize, to: usize, key: &str) -> Option<Block> {
    let mut index = from;
    while index < to {
        let Token::Text(name, _) = &list[index] else {
            index += 1;
            continue;
        };
        match list.get(index + 1) {
            Some(Token::Open(open)) => {
                let mut depth = 0;
                let mut end = index + 1;
                for (position, token) in list.iter().enumerate().skip(index + 1) {
                    match token {
                        Token::Open(_) => depth += 1,
                        Token::Close(_) => {
                            depth -= 1;
                            if depth == 0 {
                                end = position;
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                let Token::Close(close) = list[end] else {
                    return None;
                };
                if name.eq_ignore_ascii_case(key) {
                    return Some(Block {
                        open: *open,
                        close,
                        first: index + 2,
                        end,
                    });
                }
                index = end + 1;
            }
            Some(Token::Text(..)) => index += 2,
            _ => index += 1,
        }
    }
    None
}
fn escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}
/// Tabs before the line holding byte `at`.
fn indentation(text: &str, at: usize) -> String {
    let line = text[..at].rfind('\n').map_or(0, |n| n + 1);
    text[line..at]
        .chars()
        .take_while(|c| *c == '\t' || *c == ' ')
        .collect()
}
/// Reads the launch options of `app_id` from a localconfig.vdf text.
pub(crate) fn read_launch_options(text: &str, app_id: &str) -> Result<String, String> {
    let list = tokens(text)?;
    let apps = apps_block(&list)?;
    let Some(app) = child(&list, apps.first, apps.end, app_id) else {
        return Ok(String::new());
    };
    let mut index = app.first;
    while index < app.end {
        if let (Token::Text(key, _), Some(Token::Text(value, _))) =
            (&list[index], list.get(index + 1))
        {
            if key.eq_ignore_ascii_case("LaunchOptions") {
                return Ok(value.clone());
            }
            index += 2;
        } else {
            index += 1;
        }
    }
    Ok(String::new())
}
fn apps_block(list: &[Token]) -> Result<Block, String> {
    let mut range = (0, list.len());
    for key in ["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"] {
        let block = child(list, range.0, range.1, key)
            .ok_or("A Steam ainda não registrou jogos nesta conta.")?;
        range = (block.first, block.end);
        if key == "apps" {
            return Ok(block);
        }
    }
    unreachable!()
}
/// `text` with the launch options of `app_id` set to `value`.
pub(crate) fn write_launch_options(
    text: &str,
    app_id: &str,
    value: &str,
) -> Result<String, String> {
    let list = tokens(text)?;
    let apps = apps_block(&list)?;
    let quoted = format!("\"{}\"", escape(value));
    let Some(app) = child(&list, apps.first, apps.end, app_id) else {
        // The game has no entry yet: one is added at the end of "apps".
        let inner = indentation(text, apps.close);
        let entry = format!(
            "{inner}\t\"{app_id}\"\n{inner}\t{{\n{inner}\t\t\"LaunchOptions\"\t\t{quoted}\n{inner}\t}}\n"
        );
        let line = text[..apps.close].rfind('\n').map_or(apps.close, |n| n + 1);
        return Ok(format!("{}{entry}{}", &text[..line], &text[line..]));
    };
    let mut index = app.first;
    while index < app.end {
        if let (Token::Text(key, _), Some(Token::Text(_, range))) =
            (&list[index], list.get(index + 1))
        {
            if key.eq_ignore_ascii_case("LaunchOptions") {
                return Ok(format!(
                    "{}{quoted}{}",
                    &text[..range.start],
                    &text[range.end..]
                ));
            }
            index += 2;
        } else {
            index += 1;
        }
    }
    let inner = indentation(text, app.close);
    let line = text[..app.close].rfind('\n').map_or(app.close, |n| n + 1);
    let _ = app.open;
    Ok(format!(
        "{}{inner}\t\"LaunchOptions\"\t\t{quoted}\n{}",
        &text[..line],
        &text[line..]
    ))
}
