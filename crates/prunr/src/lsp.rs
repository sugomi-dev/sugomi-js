//! `prunr lsp`: a language server over stdio, for editors. It runs the check when the editor
//! opens or saves a file and publishes each finding as a diagnostic at its file and line, under
//! the same `sugomi.json` as `prunr check` (rules, ignored files and baseline included). On a
//! finding's line, it offers to fix it as `prunr fix` would, or to ignore it with a comment, and
//! the hover says why it is reported (`prunr why`).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use lsp_server::{Connection, ErrorCode, Message, Notification, Request, Response};

use crate::checks::Finding;
use crate::cli::Analysis;
use serde_json::{Value, json};

/// Serves the editor on stdin and stdout until it exits.
pub fn run(root: &Path) -> Result<u8, String> {
    let (connection, threads) = Connection::stdio();
    serve(&connection, root)?;
    drop(connection);
    threads.join().map_err(error)?;
    Ok(0)
}

/// Serves the editor on `connection`, with `cwd` as the project when it names no folder.
pub fn serve(connection: &Connection, cwd: &Path) -> Result<(), String> {
    let capabilities = json!({
        "textDocumentSync": { "openClose": true, "save": true, "change": 0 },
        "codeActionProvider": true,
        "hoverProvider": true,
    });
    let params = connection.initialize(capabilities).map_err(error)?;
    let root = root_of(&params).unwrap_or_else(|| cwd.to_path_buf());
    let mut published = BTreeSet::new();
    let mut server = Server {
        connection,
        root: &root,
        published: &mut published,
        last: None,
    };
    server.publish();
    for message in &connection.receiver {
        match message {
            Message::Request(request) => {
                if connection.handle_shutdown(&request).map_err(error)? {
                    return Ok(());
                }
                server.answer(request);
            }
            Message::Notification(notification)
                if ["textDocument/didOpen", "textDocument/didSave"]
                    .contains(&notification.method.as_str()) =>
            {
                server.publish();
            }
            _ => {}
        }
    }
    Ok(())
}

fn error(e: impl std::fmt::Debug) -> String {
    format!("{e:?}")
}

struct Server<'a> {
    connection: &'a Connection,
    root: &'a Path,
    /// The files that have diagnostics in the editor, to clear once they have none.
    published: &'a mut BTreeSet<String>,
    /// The last check: its graph, and each finding it published with its file and line.
    last: Option<(Analysis, Vec<Located>)>,
}

/// A finding at its file and line (from 0), as the editor shows it.
type Located = (String, u32, Finding);

impl Server<'_> {
    fn send(&self, message: Message) {
        let _ = self.connection.sender.send(message);
    }

    fn notify(&self, method: &str, params: Value) {
        self.send(Notification::new(method.into(), params).into());
    }

    /// Answers a request: the quick fixes or the hover of a line, nothing for the rest.
    fn answer(&self, request: Request) {
        let params = &request.params;
        let file = path(params["textDocument"]["uri"].as_str().unwrap_or_default())
            .and_then(|path| Some(path.strip_prefix(self.root).ok()?.to_path_buf()))
            .map(|path| path.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        let result = match request.method.as_str() {
            "textDocument/codeAction" => {
                let lines = params["range"]["start"]["line"]
                    .as_u64()
                    .unwrap_or_default()
                    ..=params["range"]["end"]["line"].as_u64().unwrap_or_default();
                let actions = self
                    .at(&file, |line| lines.contains(&u64::from(line)))
                    .into_iter()
                    .flat_map(|(analysis, line, finding)| {
                        self.actions(analysis, &file, line, finding)
                    });
                Value::Array(actions.collect())
            }
            "textDocument/hover" => {
                let line = params["position"]["line"].as_u64().unwrap_or_default();
                let why = self
                    .at(&file, |at| u64::from(at) == line)
                    .into_iter()
                    .find_map(|(analysis, _, finding)| why(analysis, finding));
                match why {
                    Some(text) => json!({
                        "contents": { "kind": "markdown", "value": format!("```\n{}\n```", text.trim_end()) }
                    }),
                    None => Value::Null,
                }
            }
            method => {
                let message = format!("prunr does not handle {method}");
                let code = ErrorCode::MethodNotFound as i32;
                return self.send(Response::new_err(request.id, code, message).into());
            }
        };
        self.send(Response::new_ok(request.id, result).into());
    }

    /// The findings the last check published in `file`, on the lines `line` accepts.
    fn at(&self, file: &str, line: impl Fn(u32) -> bool) -> Vec<(&Analysis, u32, &Finding)> {
        let Some((analysis, located)) = &self.last else {
            return Vec::new();
        };
        located
            .iter()
            .filter(|(at, l, _)| at == file && line(*l))
            .map(|(_, l, finding)| (analysis, *l, finding))
            .collect()
    }

    /// The quick fixes of a finding at `line` of `file`: what `prunr fix` would change, and a
    /// comment that ignores it.
    fn actions(&self, analysis: &Analysis, file: &str, line: u32, finding: &Finding) -> Vec<Value> {
        let mut actions = Vec::new();
        let plan = crate::fix::plan(&analysis.project, std::slice::from_ref(finding), false);
        if !plan.fixed.is_empty() {
            let deletes = plan
                .delete
                .iter()
                .map(|file| json!({ "kind": "delete", "uri": uri(&self.root.join(file)) }));
            let rewrites = plan
                .files
                .iter()
                .chain(&plan.manifests)
                .map(|(file, text)| {
                    let path = self.root.join(file);
                    let lines = std::fs::read_to_string(&path)
                        .unwrap_or_default()
                        .lines()
                        .count();
                    let end = json!({ "line": lines, "character": 0 });
                    let range = json!({ "start": { "line": 0, "character": 0 }, "end": end });
                    document_edit(&path, range, text)
                });
            let detail = crate::report::line(finding);
            let detail = detail
                .split_once(' ')
                .map_or("", |(_, rest)| rest.trim_start());
            actions.push(json!({
                "title": format!("Fix with prunr: {detail}"),
                "kind": "quickfix",
                "edit": { "documentChanges": deletes.chain(rewrites).collect::<Vec<_>>() }
            }));
        }
        let comment = match finding {
            Finding::UnusedExport { .. } | Finding::UnusedType { .. } => "sugomi-ignore-next-line",
            Finding::UnusedFile { .. } => "sugomi-ignore-file",
            _ => return actions,
        };
        let path = self.root.join(file);
        let source = std::fs::read_to_string(&path).unwrap_or_default();
        let text = source.lines().nth(line as usize).unwrap_or_default();
        let indent = &text[..text.len() - text.trim_start().len()];
        let at = json!({ "line": line, "character": 0 });
        let range = json!({ "start": at, "end": at });
        actions.push(json!({
            "title": format!("Ignore with {comment}"),
            "kind": "quickfix",
            "edit": { "documentChanges": [document_edit(&path, range, &format!("{indent}// {comment}\n"))] }
        }));
        actions
    }

    /// Runs the check and publishes the diagnostics of every file, an empty list for those
    /// that no longer have any. A check that cannot run is a message in the editor.
    fn publish(&mut self) {
        let analysis = match crate::cli::analysis(self.root, &Default::default(), false) {
            Ok(analysis) => analysis,
            Err(message) => {
                // What the last check found may be fixed already: no quick fix comes from it.
                self.last = None;
                let message = format!("prunr: {message}");
                return self.notify(
                    "window/showMessage",
                    json!({ "type": 1, "message": message }),
                );
            }
        };
        let fresh = crate::baseline::diff(analysis.findings.clone(), &analysis.known).fresh;
        let rules = &analysis.config.rules;
        let mut files: std::collections::BTreeMap<String, Vec<Value>> = self
            .published
            .iter()
            .map(|file| (file.clone(), Vec::new()))
            .collect();
        let located = crate::report::located(&fresh, &[], &analysis.project, rules);
        for (finding, (kind, text, file, line, warning)) in fresh.iter().zip(located) {
            let line = line.map_or(0, |line| line - 1);
            let source = std::fs::read_to_string(self.root.join(&file)).unwrap_or_default();
            let mut diagnostic = json!({
                "severity": if warning { 2 } else { 1 },
                "code": kind,
                "source": "prunr",
                "message": text,
            });
            if let Finding::UnusedFile { .. } = finding {
                // The whole file, faded as unnecessary: no line of it is the problem.
                let end = json!({ "line": source.lines().count(), "character": 0 });
                diagnostic["range"] = json!({ "start": { "line": 0, "character": 0 }, "end": end });
                diagnostic["tags"] = json!([1]);
            } else {
                let text = source.lines().nth(line as usize).unwrap_or_default();
                let (start, end) = span(text, finding);
                diagnostic["range"] = json!({
                    "start": { "line": line, "character": start },
                    "end": { "line": line, "character": end }
                });
            }
            files.entry(file).or_default().push(diagnostic);
        }
        let located = fresh
            .iter()
            .map(|finding| {
                let (file, line) = crate::report::position(finding, &analysis.project);
                (file, line.map_or(0, |line| line - 1), finding.clone())
            })
            .collect();
        self.last = Some((analysis, located));
        *self.published = files
            .iter()
            .filter(|(_, diagnostics)| !diagnostics.is_empty())
            .map(|(file, _)| file.clone())
            .collect();
        for (file, diagnostics) in files {
            let uri = uri(&self.root.join(file));
            let params = json!({ "uri": uri, "diagnostics": diagnostics });
            self.notify("textDocument/publishDiagnostics", params);
        }
    }
}

/// The columns (in UTF-16 code units, as LSP counts them) a finding's diagnostic covers on its
/// line: the name it is about (the export, the import, the package) where the line has it as a
/// whole word, or else the line without its indentation.
fn span(text: &str, finding: &Finding) -> (usize, usize) {
    let name = match finding {
        Finding::UnusedExport { symbol, .. }
        | Finding::UnusedType { symbol, .. }
        | Finding::UnusedEnumMember { symbol, .. }
        | Finding::UnusedClassMember { symbol, .. }
        | Finding::NamespaceExport { symbol, .. } => symbol.rsplit('.').next(),
        Finding::UnusedImport { name, .. } => Some(name.as_str()),
        Finding::UnusedDependency { package, .. }
        | Finding::MisplacedDependency { package, .. }
        | Finding::MissingDependency { package, .. }
        | Finding::OptionalPeerImport { package, .. } => Some(package.as_str()),
        Finding::UnresolvedRequire { specifier, .. } => Some(specifier.as_str()),
        _ => None,
    };
    let word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let found = name.filter(|name| !name.is_empty()).and_then(|name| {
        text.match_indices(name)
            .map(|(at, _)| (at, at + name.len()))
            .find(|&(at, end)| !text[..at].ends_with(word) && !text[end..].starts_with(word))
    });
    let indent = text.len() - text.trim_start().len();
    let (at, end) = found.unwrap_or((indent, indent + text.trim().len()));
    let units = |bytes: usize| text[..bytes].encode_utf16().count();
    (units(at), units(end))
}

/// An edit of one range of the file at `path`.
fn document_edit(path: &Path, range: Value, text: &str) -> Value {
    json!({
        "textDocument": { "uri": uri(path), "version": null },
        "edits": [{ "range": range, "newText": text }]
    })
}

/// What `prunr why` says about the subject of a finding: its file, export or package.
fn why(analysis: &Analysis, finding: &Finding) -> Option<String> {
    let target = match finding {
        Finding::UnusedFile { file, .. } => file.clone(),
        Finding::UnusedExport { file, symbol, .. } | Finding::UnusedType { file, symbol, .. } => {
            format!("{file}:{symbol}")
        }
        Finding::UnusedDependency { package, .. }
        | Finding::MisplacedDependency { package, .. } => package.clone(),
        _ => return None,
    };
    let (project, production) = (&analysis.project, &analysis.production);
    crate::why::why(project, production, &analysis.tests, &target).ok()
}

/// The folder the editor opened: its `rootUri`, else its first workspace folder.
fn root_of(params: &Value) -> Option<PathBuf> {
    let uri = params["rootUri"]
        .as_str()
        .or_else(|| params["workspaceFolders"][0]["uri"].as_str())?;
    path(uri)
}

/// The characters a path keeps as they are in a URI.
fn plain(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte)
}

/// The `file://` URI of an absolute path.
fn uri(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let encoded: String = text
        .bytes()
        .map(|byte| match plain(byte) {
            true => (byte as char).to_string(),
            false => format!("%{byte:02X}"),
        })
        .collect();
    match encoded.starts_with('/') {
        true => format!("file://{encoded}"),
        false => format!("file:///{encoded}"),
    }
}

/// The path of a `file://` URI.
fn path(uri: &str) -> Option<PathBuf> {
    let encoded = uri.strip_prefix("file://")?.as_bytes();
    let mut bytes = Vec::new();
    let mut at = 0;
    while at < encoded.len() {
        let hex = encoded
            .get(at + 1..at + 3)
            .and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok());
        match (encoded[at], hex) {
            (b'%', Some(byte)) => {
                bytes.push(byte);
                at += 3;
            }
            (byte, _) => {
                bytes.push(byte);
                at += 1;
            }
        }
    }
    let text = String::from_utf8_lossy(&bytes);
    // `file:///C:/x` is `C:/x`: the slash before a drive letter is the URI's, not the path's.
    let drive =
        text.as_bytes().get(1).is_some_and(u8::is_ascii_alphabetic) && text.get(2..3) == Some(":");
    Some(PathBuf::from(match drive {
        true => &text[1..],
        false => &text[..],
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lsp_server::{Notification, Request, RequestId};
    use serde_json::{Value, json};

    fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in files {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        dir
    }

    /// A server on `cwd`, initialized by a client with `params`.
    fn start(
        cwd: &Path,
        params: Value,
    ) -> (Connection, std::thread::JoinHandle<Result<(), String>>) {
        let (server, client) = Connection::memory();
        let cwd = cwd.to_path_buf();
        let handle = std::thread::spawn(move || serve(&server, &cwd));
        let request = Request::new(RequestId::from(1), "initialize".into(), params);
        client.sender.send(request.into()).unwrap();
        let response = next(&client);
        assert_eq!(response["id"], 1, "the server answers initialize first");
        let sync = &response["result"]["capabilities"]["textDocumentSync"];
        assert_eq!(
            sync,
            &json!({ "openClose": true, "save": true, "change": 0 })
        );
        let capabilities = &response["result"]["capabilities"];
        assert_eq!(capabilities["codeActionProvider"], true);
        assert_eq!(capabilities["hoverProvider"], true);
        notify(&client, "initialized", json!({}));
        (client, handle)
    }

    /// The next message the server sends, as JSON.
    fn next(client: &Connection) -> Value {
        let message = client
            .receiver
            .recv_timeout(std::time::Duration::from_secs(10))
            .unwrap();
        serde_json::to_value(message).unwrap()
    }

    fn notify(client: &Connection, method: &str, params: Value) {
        let notification = Notification::new(method.into(), params);
        client.sender.send(notification.into()).unwrap();
    }

    /// The next `count` diagnostics notifications, as (file name, diagnostics).
    fn published(client: &Connection, root: &Path, count: usize) -> Vec<(String, Value)> {
        (0..count)
            .map(|_| {
                let notification = next(client);
                assert_eq!(notification["method"], "textDocument/publishDiagnostics");
                let file = path(notification["params"]["uri"].as_str().unwrap()).unwrap();
                let name = file
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .to_string();
                (name, notification["params"]["diagnostics"].clone())
            })
            .collect()
    }

    fn stop(client: Connection, handle: std::thread::JoinHandle<Result<(), String>>) {
        let shutdown = Request::new(RequestId::from(9), "shutdown".into(), json!(null));
        client.sender.send(shutdown.into()).unwrap();
        assert_eq!(next(&client)["id"], 9, "the server answers shutdown");
        notify(&client, "exit", json!(null));
        assert_eq!(handle.join().unwrap(), Ok(()));
    }

    #[test]
    fn a_diagnostic_covers_the_whole_word_the_finding_names() {
        let file = String::from("a.js");
        let import = Finding::UnusedImport {
            file: file.clone(),
            name: "format".into(),
            specifier: "./money".into(),
        };
        // `formats` does not count: only `format` as a whole word does.
        let text = "const { formats, format } = require(\"./money\");";
        assert_eq!(span(text, &import), (17, 23));
        let member = Finding::UnusedEnumMember {
            file: file.clone(),
            symbol: "Color.Red".into(),
            test_only: false,
        };
        assert_eq!(span("  Red = 1,", &member), (2, 5));
        let require = Finding::UnresolvedRequire {
            file,
            specifier: "./plugins/x".into(),
        };
        assert_eq!(span("load(require(\"./plugins/x\"));", &require), (14, 25));
        // A name the line does not have falls back to the line.
        assert_eq!(span("  module.exports = {};  ", &import), (2, 22));
        assert_eq!(span("   ", &import), (3, 3));
        // So does a finding without a name.
        let cycle = Finding::CircularImport {
            cycle: vec!["a.js".into(), "b.js".into()],
        };
        assert_eq!(span("\trequire(\"./b\");", &cycle), (1, 16));
    }

    #[test]
    fn findings_are_diagnostics_published_again_on_save_and_cleared_once_fixed() {
        let dir = project(&[
            (
                "package.json",
                "{\n  \"dependencies\": {\n    \"left-pad\": \"1\"\n  }\n}\n",
            ),
            (
                "sugomi.json",
                r#"{ "dead": { "entries": { "production": ["index.js"] }, "rules": { "unused-dependency": "warn" } } }"#,
            ),
            ("index.js", "console.log(require(\"./a\").used);\n"),
            ("a.js", "exports.used = 1;\n\nexports.unused = 2;\n"),
            ("b.js", "  const b = \"é\";\n"),
        ]);
        let root = sugomi_core::resolve::canonical(dir.path());
        let (client, handle) = start(Path::new("/"), json!({ "rootUri": uri(&root) }));
        // The range covers the name of the finding. An unused file is the whole file, marked
        // unnecessary, so the editor fades it instead of underlining its first line.
        assert_eq!(
            published(&client, &root, 3),
            [
                (
                    "a.js".into(),
                    json!([{
                        "range": { "start": { "line": 2, "character": 8 }, "end": { "line": 2, "character": 14 } },
                        "severity": 1,
                        "code": "unused-export",
                        "source": "prunr",
                        "message": "a.js: unused"
                    }])
                ),
                (
                    "b.js".into(),
                    json!([{
                        "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 1, "character": 0 } },
                        "severity": 1,
                        "tags": [1],
                        "code": "unused-file",
                        "source": "prunr",
                        "message": "b.js"
                    }])
                ),
                (
                    "package.json".into(),
                    json!([{
                        "range": { "start": { "line": 2, "character": 5 }, "end": { "line": 2, "character": 13 } },
                        "severity": 2,
                        "code": "unused-dependency",
                        "source": "prunr",
                        "message": "left-pad"
                    }])
                ),
            ]
        );
        std::fs::write(root.join("a.js"), "exports.used = 1;\n").unwrap();
        std::fs::write(root.join("package.json"), "{}\n").unwrap();
        std::fs::remove_file(root.join("b.js")).unwrap();
        notify(&client, "textDocument/didChange", json!({}));
        notify(
            &client,
            "textDocument/didSave",
            json!({ "textDocument": { "uri": uri(&root.join("a.js")) } }),
        );
        assert_eq!(
            published(&client, &root, 3),
            [
                ("a.js".into(), json!([])),
                ("b.js".into(), json!([])),
                ("package.json".into(), json!([]))
            ]
        );
        notify(&client, "textDocument/didOpen", json!({}));
        stop(client, handle);
    }

    /// The answer to a request the client sends.
    fn ask(client: &Connection, id: i32, method: &str, params: Value) -> Value {
        let request = Request::new(RequestId::from(id), method.into(), params);
        client.sender.send(request.into()).unwrap();
        let response = next(client);
        assert_eq!(response["id"], id);
        response["result"].clone()
    }

    #[test]
    fn a_finding_has_quick_fixes_and_says_why_on_hover() {
        let dir = project(&[
            (
                "package.json",
                "{\n  \"dependencies\": { \"left-pad\": \"1\" }\n}\n",
            ),
            (
                "sugomi.json",
                r#"{ "dead": { "entries": { "production": ["index.js"], "test": ["test.js"] } } }"#,
            ),
            (
                "index.js",
                "console.log(require(\"./a\").used);\nrequire(process.env.X);\n",
            ),
            (
                "a.js",
                "exports.used = 1;\n  exports.unused = 2;\nexports.tested = 3;\n",
            ),
            ("test.js", "require(\"./a\").tested;\n"),
            ("dead.js", "module.exports = 1;\n"),
        ]);
        let root = sugomi_core::resolve::canonical(dir.path());
        let (client, handle) = start(&root, json!({}));
        published(&client, &root, 4);
        let document = |file: &str| json!({ "uri": uri(&root.join(file)) });
        let range = |line: u32| {
            let at = json!({ "line": line, "character": 0 });
            json!({ "start": at, "end": at })
        };
        let actions = |id, file: &str, line| {
            let params = json!({
                "textDocument": document(file),
                "range": range(line),
                "context": { "diagnostics": [] }
            });
            ask(&client, id, "textDocument/codeAction", params)
        };
        let a = uri(&root.join("a.js"));
        assert_eq!(
            actions(2, "a.js", 1),
            json!([
                {
                    "title": "Fix with prunr: a.js: unused",
                    "kind": "quickfix",
                    "edit": { "documentChanges": [{
                        "textDocument": { "uri": a, "version": null },
                        "edits": [{
                            "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 3, "character": 0 } },
                            "newText": "exports.used = 1;\nexports.tested = 3;\n"
                        }]
                    }] }
                },
                {
                    "title": "Ignore with sugomi-ignore-next-line",
                    "kind": "quickfix",
                    "edit": { "documentChanges": [{
                        "textDocument": { "uri": a, "version": null },
                        "edits": [{
                            "range": range(1),
                            "newText": "  // sugomi-ignore-next-line\n"
                        }]
                    }] }
                }
            ])
        );
        assert_eq!(
            actions(3, "a.js", 2),
            json!([{
                "title": "Ignore with sugomi-ignore-next-line",
                "kind": "quickfix",
                "edit": { "documentChanges": [{
                    "textDocument": { "uri": a, "version": null },
                    "edits": [{ "range": range(2), "newText": "// sugomi-ignore-next-line\n" }]
                }] }
            }]),
            "what only tests use has no fix: removing it breaks them"
        );
        let dead = uri(&root.join("dead.js"));
        assert_eq!(
            actions(4, "dead.js", 0),
            json!([
                {
                    "title": "Fix with prunr: dead.js",
                    "kind": "quickfix",
                    "edit": { "documentChanges": [{ "kind": "delete", "uri": dead }] }
                },
                {
                    "title": "Ignore with sugomi-ignore-file",
                    "kind": "quickfix",
                    "edit": { "documentChanges": [{
                        "textDocument": { "uri": dead, "version": null },
                        "edits": [{ "range": range(0), "newText": "// sugomi-ignore-file\n" }]
                    }] }
                }
            ])
        );
        assert_eq!(actions(5, "index.js", 0), json!([]));
        assert_eq!(
            actions(8, "index.js", 1),
            json!([]),
            "nothing to fix or ignore"
        );
        let manifest = actions(9, "package.json", 1);
        assert_eq!(manifest[0]["title"], "Fix with prunr: left-pad");
        assert_eq!(
            manifest[0]["edit"]["documentChanges"][0]["edits"][0]["newText"],
            "{\n  \"dependencies\": {}\n}\n"
        );
        let hover = |id, file: &str, line| {
            let params =
                json!({ "textDocument": document(file), "position": range(line)["start"] });
            ask(&client, id, "textDocument/hover", params)
        };
        assert_eq!(
            hover(6, "a.js", 2),
            json!({ "contents": { "kind": "markdown", "value": "```\na.js: tested is used by:\n  test.js:1 (test)\n```" } })
        );
        assert_eq!(hover(7, "a.js", 0), json!(null));
        assert_eq!(hover(10, "index.js", 1), json!(null), "no why for it");
        let text = |value: Value| value["contents"]["value"].as_str().unwrap().to_string();
        assert!(text(hover(11, "dead.js", 0)).starts_with("```\ndead.js"));
        assert!(text(hover(12, "package.json", 1)).starts_with("```\nleft-pad"));
        stop(client, handle);
    }

    #[test]
    fn a_file_finding_is_on_its_first_line_and_a_config_error_is_a_message() {
        let dir = project(&[
            ("package.json", "{}"),
            (
                "sugomi.json",
                r#"{ "dead": { "entries": { "production": ["index.js"] } } }"#,
            ),
            ("index.js", ""),
            ("dead.js", ""),
        ]);
        let root = sugomi_core::resolve::canonical(dir.path());
        let (client, handle) = start(&root, json!({}));
        let diagnostics = published(&client, &root, 1);
        assert_eq!(diagnostics[0].0, "dead.js");
        assert_eq!(diagnostics[0].1[0]["range"]["start"]["line"], 0);
        std::fs::write(root.join("sugomi.json"), "{").unwrap();
        notify(&client, "textDocument/didSave", json!({}));
        let message = next(&client);
        assert_eq!(message["method"], "window/showMessage");
        assert_eq!(message["params"]["type"], 1);
        assert!(
            message["params"]["message"]
                .as_str()
                .unwrap()
                .starts_with("prunr: invalid sugomi.json"),
            "{message:?}"
        );
        let params =
            json!({ "textDocument": { "uri": "file:///x.js" }, "position": { "line": 0 } });
        assert_eq!(ask(&client, 3, "textDocument/hover", params), json!(null));
        let request = Request::new(
            RequestId::from(2),
            "textDocument/definition".into(),
            json!({}),
        );
        client.sender.send(request.into()).unwrap();
        let response = next(&client);
        assert_eq!(response["id"], 2);
        assert_eq!(response["error"]["code"], ErrorCode::MethodNotFound as i32);
        stop(client, handle);
    }

    #[test]
    fn the_project_is_the_root_uri_else_the_first_workspace_folder_else_the_cwd() {
        let dir = project(&[
            ("package.json", "{}"),
            (
                "sugomi.json",
                r#"{ "dead": { "entries": { "production": [] } } }"#,
            ),
            ("a b.js", ""),
        ]);
        let root = sugomi_core::resolve::canonical(dir.path());
        let folders =
            json!({ "rootUri": null, "workspaceFolders": [{ "uri": uri(&root), "name": "x" }] });
        let (client, handle) = start(Path::new("/"), folders);
        assert_eq!(published(&client, &root, 1)[0].0, "a b.js");
        stop(client, handle);
    }

    #[test]
    fn a_client_that_does_not_initialize_is_an_error_and_one_that_goes_away_ends_it() {
        let (server, client) = Connection::memory();
        drop(client);
        assert!(serve(&server, Path::new("/")).is_err());
        let dir = project(&[
            ("package.json", "{}"),
            (
                "sugomi.json",
                r#"{ "dead": { "entries": { "production": [] } } }"#,
            ),
        ]);
        let (client, handle) = start(dir.path(), json!({}));
        drop(client);
        assert_eq!(handle.join().unwrap(), Ok(()));
    }

    #[test]
    fn paths_and_uris_round_trip_with_percent_encoding() {
        let path = Path::new("/home/a b/é%.js");
        assert_eq!(uri(path), "file:///home/a%20b/%C3%A9%25.js");
        assert_eq!(super::path(&uri(path)).unwrap(), path);
        assert_eq!(super::path("https://x/y"), None);
        assert_eq!(uri(Path::new("C:/a b")), "file:///C%3A/a%20b");
        assert_eq!(super::path("file:///a%zz"), Some(PathBuf::from("/a%zz")));
    }

    #[test]
    fn a_windows_uri_is_a_path_on_its_drive() {
        let windows = Path::new("C:/a b/c.js");
        assert_eq!(super::path(&uri(windows)).unwrap(), windows);
        assert_eq!(
            super::path("file:///c%3A/x.js"),
            Some(PathBuf::from("c:/x.js"))
        );
    }
}
