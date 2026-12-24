//! A small language server: errors and failed proofs as you type, and
//! explanations of intent states and library parts on hover.

use muni_compiler::diag::{line_col, Diagnostic, Severity};
use muni_compiler::{check, library, IntentState};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{self, BufRead, Write};

/// Larger messages are refused rather than buffered.
const MAX_MESSAGE: usize = 64 << 20;

pub fn serve(mut input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut docs: HashMap<String, String> = HashMap::new();
    while let Some(m) = read_message(&mut input)? {
        let id = m.get("id").cloned();
        let params = &m["params"];
        let uri = params["textDocument"]["uri"].as_str().unwrap_or("").to_string();
        let result = match m["method"].as_str().unwrap_or("") {
            "exit" => return Ok(()),
            "initialize" => json!({
                "capabilities": { "textDocumentSync": 1, "hoverProvider": true },
                "serverInfo": { "name": "muni", "version": env!("CARGO_PKG_VERSION") },
            }),
            "textDocument/didOpen" => {
                let text = params["textDocument"]["text"].as_str().unwrap_or("").to_string();
                publish(&mut output, &uri, &text)?;
                docs.insert(uri, text);
                continue;
            }
            "textDocument/didChange" => {
                // Full sync: the last change holds the whole text.
                if let Some(text) = params["contentChanges"].as_array().and_then(|c| c.last()?["text"].as_str()) {
                    publish(&mut output, &uri, text)?;
                    docs.insert(uri, text.to_string());
                }
                continue;
            }
            "textDocument/didClose" => {
                docs.remove(&uri);
                continue;
            }
            "textDocument/hover" => {
                docs.get(&uri).and_then(|t| hover(t, &params["position"])).unwrap_or(Value::Null)
            }
            "shutdown" => Value::Null,
            method => {
                if let Some(id) = id {
                    let error = json!({ "code": -32601, "message": format!("no such method: {method}") });
                    send(&mut output, &json!({ "jsonrpc": "2.0", "id": id, "error": error }))?;
                }
                continue;
            }
        };
        if let Some(id) = id {
            send(&mut output, &json!({ "jsonrpc": "2.0", "id": id, "result": result }))?;
        }
    }
    Ok(())
}

fn read_message(input: &mut impl BufRead) -> io::Result<Option<Value>> {
    let bad = |m: &str| io::Error::new(io::ErrorKind::InvalidData, m.to_string());
    let mut length = None;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse::<usize>().ok();
            }
        }
    }
    let length = length.ok_or_else(|| bad("a message has no Content-Length"))?;
    if length > MAX_MESSAGE {
        return Err(bad("a message is too large"));
    }
    let mut body = vec![0; length];
    input.read_exact(&mut body)?;
    serde_json::from_slice(&body).map(Some).map_err(|e| bad(&e.to_string()))
}

fn send(output: &mut impl Write, message: &Value) -> io::Result<()> {
    let body = message.to_string();
    write!(output, "Content-Length: {}\r\n\r\n{body}", body.len())?;
    output.flush()
}

fn publish(output: &mut impl Write, uri: &str, text: &str) -> io::Result<()> {
    let diagnostics: Vec<Value> = check(text).diagnostics.iter().map(|d| diagnostic(text, d)).collect();
    send(
        output,
        &json!({
            "jsonrpc": "2.0",
            "method": "textDocument/publishDiagnostics",
            "params": { "uri": uri, "diagnostics": diagnostics },
        }),
    )
}

fn diagnostic(text: &str, d: &Diagnostic) -> Value {
    let mut message = d.message.clone();
    for n in &d.notes {
        message.push_str(&format!("\n{n}"));
    }
    if let Some(h) = &d.help {
        message.push_str(&format!("\nhelp: {h}"));
    }
    let severity = if d.severity == Severity::Error { 1 } else { 2 };
    json!({
        "range": { "start": position(text, d.span.start), "end": position(text, d.span.end) },
        "severity": severity,
        "source": "muni",
        "message": message,
    })
}

/// The protocol counts columns in UTF-16 units.
fn position(text: &str, offset: usize) -> Value {
    let (line, col) = line_col(text, offset);
    let units: usize =
        text.lines().nth(line).unwrap_or("").chars().take(col).map(char::len_utf16).sum();
    json!({ "line": line, "character": units })
}

fn hover(text: &str, position: &Value) -> Option<Value> {
    let line = text.lines().nth(position["line"].as_u64()? as usize)?;
    let mut units = position["character"].as_u64()? as usize;
    let mut at = line.len();
    for (i, c) in line.char_indices() {
        if units < c.len_utf16() {
            at = i;
            break;
        }
        units -= c.len_utf16();
    }
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '.';
    let start = line[..at].rfind(|c| !word(c)).map_or(0, |i| i + line[i..].chars().next().map_or(1, char::len_utf8));
    let end = line[at..].find(|c| !word(c)).map_or(line.len(), |i| at + i);
    let word = &line[start..end];
    let text = match IntentState::parse(word) {
        Some(state) => format!("**{state}**: {}", state.meaning()),
        None => {
            let part = library::entries().into_iter().find(|e| e.path == word)?;
            format!("```muni\n{}\n```", part.source)
        }
    };
    Some(json!({ "contents": { "kind": "markdown", "value": text } }))
}
