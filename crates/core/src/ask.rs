//! Asking Claude Code or Codex: what they are started with, and what they answer.
use crate::config::Asker;
use serde_json::Value;

const MANNER: &str = "You are answering in a small chat panel on the desktop. Answer briefly and in plain text, without tables or headings, unless you are asked for more. You cannot see or change files on this computer.";

/// The command line, always the same words: what the user asks goes in by another way. `session`: the talk to go on with.
pub fn args(who: Asker, session: Option<&str>) -> Vec<String> {
    // It comes from their own answers, but it does stand on a command line.
    let session = session.filter(|s| !s.is_empty() && s.len() <= 64 && !s.starts_with('-') && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
    let v: Vec<&str> = match who {
        // Nothing but searching the web, and none of the user's own additions to Claude Code.
        Asker::Claude => {
            let mut v =
                vec!["-p", "--output-format", "stream-json", "--verbose", "--include-partial-messages", "--safe-mode", "--strict-mcp-config", "--tools", "WebSearch", "--allowedTools", "WebSearch"];
            v.extend(["--permission-prompts", "none", "--append-system-prompt", MANNER]);
            if let Some(s) = session {
                v.extend(["--resume", s]);
            }
            v
        }
        Asker::Codex => {
            let mut v = vec!["exec", "--json", "--sandbox", "read-only", "--skip-git-repo-check"];
            if let Some(s) = session {
                v.extend(["resume", s]);
            }
            v.push("-");
            v
        }
    };
    v.into_iter().map(String::from).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// Under which name the talk can go on.
    Session(String),
    /// The next part of the answer.
    More(String),
    /// Something else begins: the web is searched.
    Looking,
    Wrong(String),
}

/// One line of what they write. `begun`: there is some answer already.
pub fn read(who: Asker, line: &str, begun: bool) -> Vec<Said> {
    let Ok(v) = serde_json::from_str::<Value>(line.trim()) else { return vec![] };
    let s = |x: &Value| x.as_str().filter(|s| !s.is_empty()).map(String::from);
    let mut out = vec![];
    let kind = v["type"].as_str().unwrap_or("");
    match who {
        Asker::Claude => match kind {
            "system" if v["subtype"] == "init" => out.extend(s(&v["session_id"]).map(Said::Session)),
            "stream_event" => {
                let e = &v["event"];
                match e["type"].as_str().unwrap_or("") {
                    "content_block_delta" => out.extend(s(&e["delta"]["text"]).map(Said::More)),
                    "content_block_start" if e["content_block"]["type"] == "text" && begun => out.push(Said::More("\n\n".into())),
                    "content_block_start" if e["content_block"]["type"].as_str().is_some_and(|t| t.contains("tool_use")) => out.push(Said::Looking),
                    _ => {}
                }
            }
            "result" => {
                out.extend(s(&v["session_id"]).map(Said::Session));
                let bad = v["is_error"] == true || v["subtype"].as_str().is_some_and(|t| t != "success");
                match s(&v["result"]) {
                    t if bad => out.push(Said::Wrong(t.unwrap_or_else(|| "It ended without an answer".into()))),
                    // The answer was not told bit by bit.
                    Some(t) if !begun => out.push(Said::More(t)),
                    _ => {}
                }
            }
            _ => {}
        },
        Asker::Codex => match kind {
            "thread.started" => out.extend(s(&v["thread_id"]).map(Said::Session)),
            "item.started" if v["item"]["type"] == "web_search" => out.push(Said::Looking),
            "item.completed" if v["item"]["type"] == "agent_message" => {
                if let Some(t) = s(&v["item"]["text"]) {
                    out.push(Said::More(if begun { format!("\n\n{t}") } else { t }));
                }
            }
            "turn.failed" => out.push(Said::Wrong(s(&v["error"]["message"]).unwrap_or_else(|| "It ended without an answer".into()))),
            "error" => out.extend(s(&v["message"]).map(Said::Wrong)),
            _ => {}
        },
    }
    out
}

/// An answer without the signs that only make sense to programs.
pub fn plain(text: &str) -> String {
    let mut code = false;
    let mut out: Vec<String> = vec![];
    for l in text.trim().lines() {
        if l.trim_start().starts_with("```") {
            code ^= true;
            continue;
        }
        if code {
            out.push(l.to_string());
            continue;
        }
        let t = l.trim_start();
        let pad = &l[..l.len() - t.len()];
        let t = if t.starts_with('#') { t.trim_start_matches('#').trim_start() } else { t };
        let t = match t.strip_prefix("- ").or(t.strip_prefix("* ")) {
            Some(r) => format!("• {r}"),
            None => t.to_string(),
        };
        out.push(format!("{pad}{}", t.replace("**", "").replace('`', "")));
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_harmless_name_goes_on() {
        let has = |s: Option<&str>| args(Asker::Claude, s).contains(&"--resume".to_string());
        assert!(has(Some("5f2c-ab")) && !has(None) && !has(Some("")) && !has(Some("--danger")) && !has(Some("a b")) && !has(Some("a&calc")));
        assert_eq!(args(Asker::Codex, Some("ab-1")).join(" "), "exec --json --sandbox read-only --skip-git-repo-check resume ab-1 -");
        // Codex is started by a script of the command prompt, which gives these a meaning.
        assert!(args(Asker::Codex, None).iter().all(|a| !a.contains(['&', '|', '<', '>', '^', '%', '"', ' '])));
    }
    #[test]
    fn claude_answers_bit_by_bit() {
        let r = |l: &str, b: bool| read(Asker::Claude, l, b);
        assert_eq!(r(r#"{"type":"system","subtype":"init","session_id":"s1"}"#, false), [Said::Session("s1".into())]);
        assert_eq!(r(r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"Hi"}}}"#, false), [Said::More("Hi".into())]);
        assert_eq!(r(r#"{"type":"stream_event","event":{"type":"content_block_start","content_block":{"type":"tool_use"}}}"#, true), [Said::Looking]);
        assert_eq!(r(r#"{"type":"stream_event","event":{"type":"content_block_start","content_block":{"type":"text","text":""}}}"#, true), [Said::More("\n\n".into())]);
        assert_eq!(r(r#"{"type":"result","subtype":"success","is_error":false,"result":"Hi","session_id":"s1"}"#, true), [Said::Session("s1".into())]);
        assert_eq!(r(r#"{"type":"result","subtype":"success","is_error":false,"result":"Hi"}"#, false), [Said::More("Hi".into())]);
        assert_eq!(r(r#"{"type":"result","is_error":true,"result":"Not logged in"}"#, false), [Said::Wrong("Not logged in".into())]);
        assert_eq!((r("", false), r("noise", false), r("{}", false)), (vec![], vec![], vec![]));
    }
    #[test]
    fn codex_answers_at_once() {
        let r = |l: &str, b: bool| read(Asker::Codex, l, b);
        assert_eq!(r(r#"{"type":"thread.started","thread_id":"t1"}"#, false), [Said::Session("t1".into())]);
        assert_eq!(r(r#"{"type":"item.completed","item":{"type":"agent_message","text":"Hi"}}"#, false), [Said::More("Hi".into())]);
        assert_eq!(r(r#"{"type":"item.completed","item":{"type":"reasoning","text":"Hm"}}"#, false), []);
        assert_eq!(r(r#"{"type":"turn.failed","error":{"message":"No"}}"#, false), [Said::Wrong("No".into())]);
    }
    #[test]
    fn signs_are_taken_out() {
        assert_eq!(plain("## Title\n**Bold** and `code`\n- one\n  * two\n```rust\nlet a = b ** c;\n```\n"), "Title\nBold and code\n• one\n  • two\nlet a = b ** c;");
        assert_eq!(plain("#"), "");
    }
}
