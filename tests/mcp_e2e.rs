//! End-to-end MCP protocol test against the real binary over stdio, with an
//! Obsidian source (Feishu is covered by unit tests until credentials exist).

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use serde_json::{json, Value};
use serial_test::serial;

struct Server {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<String>,
}

impl Server {
    fn start(vault: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_evoclaw-mcp-kb"))
            .arg("--vault")
            .arg(vault)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn server binary");
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(l) = line else { break };
                if tx.send(l).is_err() {
                    break;
                }
            }
        });
        Server { child, stdin, rx }
    }

    fn send(&mut self, v: Value) {
        writeln!(self.stdin, "{v}").unwrap();
        self.stdin.flush().unwrap();
    }

    fn recv_id(&self, id: i64) -> Value {
        loop {
            let line = self
                .rx
                .recv_timeout(Duration::from_secs(20))
                .expect("timed out waiting for response");
            if let Ok(v) = serde_json::from_str::<Value>(&line) {
                if v.get("id").and_then(Value::as_i64) == Some(id) {
                    return v;
                }
            }
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn write_vault() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("k8s.md"),
        "---\ntags: [devops]\n---\n# Kubernetes 部署\n用 kubectl apply 部署，滚动更新用 rollout。\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("cook.md"),
        "---\ntags: [cooking]\n---\n# 番茄炒蛋\n先炒蛋再放番茄，加糖提鲜。\n",
    )
    .unwrap();
    dir
}

#[test]
#[serial]
fn unified_search_and_read_over_stdio() {
    let vault = write_vault();
    let mut s = Server::start(vault.path());

    s.send(json!({
        "jsonrpc":"2.0","id":1,"method":"initialize",
        "params":{"protocolVersion":"2024-11-05","capabilities":{},
                  "clientInfo":{"name":"e2e","version":"0"}}
    }));
    assert!(s.recv_id(1)["result"]["capabilities"]["tools"].is_object());
    s.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));

    s.send(json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}));
    let names: Vec<String> = s.recv_id(2)["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect();
    assert!(names.contains(&"kb_search".to_string()));
    assert!(names.contains(&"kb_read".to_string()));

    // Indexing now runs in the background, so poll kb_search until the
    // cooking note becomes searchable (the tiny fixture indexes in <1s).
    let mut id = 3;
    let hits = loop {
        s.send(json!({
            "jsonrpc":"2.0","id":id,"method":"tools/call",
            "params":{"name":"kb_search","arguments":{"query":"提鲜","tags":["cooking"]}}
        }));
        let r = s.recv_id(id);
        id += 1;
        let hits: Value =
            serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        if !hits.as_array().unwrap().is_empty() {
            break hits;
        }
        assert!(id < 40, "index never became ready");
        std::thread::sleep(Duration::from_millis(200));
    };
    assert_eq!(hits.as_array().unwrap().len(), 1);
    assert_eq!(hits[0]["source"], "obsidian");
    assert_eq!(hits[0]["id"], "cook.md");

    // Read it back by source + id.
    s.send(json!({
        "jsonrpc":"2.0","id":id,"method":"tools/call",
        "params":{"name":"kb_read","arguments":{"source":"obsidian","id":"cook.md"}}
    }));
    let r = s.recv_id(id);
    id += 1;
    assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("提鲜"));

    // Unknown source is rejected.
    s.send(json!({
        "jsonrpc":"2.0","id":id,"method":"tools/call",
        "params":{"name":"kb_read","arguments":{"source":"nope","id":"x"}}
    }));
    let r = s.recv_id(id);
    id += 1;
    assert!(r["error"]["message"].as_str().unwrap().contains("unknown source"));

    // Path traversal via a crafted id is rejected.
    s.send(json!({
        "jsonrpc":"2.0","id":id,"method":"tools/call",
        "params":{"name":"kb_read","arguments":{"source":"obsidian","id":"../secret.md"}}
    }));
    let r = s.recv_id(id);
    assert!(r["error"]["message"].as_str().unwrap().contains("escape"));
}
