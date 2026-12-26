//! MCP (Model Context Protocol, JSON-RPC 2.0) server exposing openmule's
//! task-level operations as tools. Transport-agnostic: the API crate serves
//! it over streamable HTTP at `/mcp`, `openmuled mcp` over stdio.

use std::time::Duration;

use openmule_core::{Engine, Network};
use openmule_proto::Md4Hash;
use openmule_proto::msg::SearchQuery;
use serde_json::{Value, json};

pub const PROTOCOL_VERSION: &str = "2025-06-18";

/// Tools that need the admin scope, as their REST routes do.
const ADMIN_TOOLS: &[&str] = &["import_emule"];

/// Handles one JSON-RPC message; `None` for notifications. `admin`: the caller holds the
/// admin scope.
pub async fn handle(e: &Engine, msg: Value, admin: bool) -> Option<Value> {
    let id = msg.get("id").cloned()?;
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL_VERSION),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "openmule", "version": openmule_core::version_string() },
            "instructions": "Control an openmule (eD2K/Kad) file-sharing client: search, download, check progress and diagnose connectivity."
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            let res = if !admin && ADMIN_TOOLS.contains(&name) {
                Err("this API token is not allowed to do that".into())
            } else {
                call(e, name, &args).await
            };
            Ok(match res {
                Ok(v) => {
                    json!({ "content": [{ "type": "text", "text": text(&v) }], "structuredContent": v })
                }
                Err(msg) => {
                    json!({ "content": [{ "type": "text", "text": msg }], "isError": true })
                }
            })
        }
        _ => Err(json!({ "code": -32601, "message": format!("method not found: {method}") })),
    };
    Some(match result {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
        Err(err) => json!({ "jsonrpc": "2.0", "id": id, "error": err }),
    })
}

fn text(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_default()
}

fn tool(name: &str, description: &str, props: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": { "type": "object", "properties": props, "required": required },
    })
}

pub fn tools() -> Vec<Value> {
    let hash = json!({ "type": "string", "description": "32-hex-digit ed2k file hash" });
    vec![
        tool(
            "get_status",
            "Connection state (server, Kad, High/Low ID), speeds, totals and any problems with suggested fixes.",
            json!({}),
            &[],
        ),
        tool(
            "search",
            "Search the eD2K/Kad networks. Waits a few seconds and returns the best results (most sources first).",
            json!({
                "query": { "type": "string" },
                "type": { "type": "string", "enum": ["Audio", "Video", "Image", "Doc", "Pro", "Arc", "Iso"] },
                "min_size_mb": { "type": "number" },
                "max_size_mb": { "type": "number" },
                "extension": { "type": "string" },
                "network": { "type": "string", "enum": ["server", "kad", "all"] },
                "limit": { "type": "integer", "default": 20 }
            }),
            &["query"],
        ),
        tool(
            "download",
            "Start a download from an ed2k:// link, or from a search result (search_id + hash).",
            json!({ "link": { "type": "string" }, "search_id": { "type": "integer" }, "hash": hash }),
            &[],
        ),
        tool(
            "list_downloads",
            "Downloads with progress, speed, sources and a plain-language hint when stuck.",
            json!({}),
            &[],
        ),
        tool(
            "control_download",
            "Pause, resume or cancel (deleting partial data) a download.",
            json!({ "hash": hash, "action": { "type": "string", "enum": ["pause", "resume", "cancel"] } }),
            &["hash", "action"],
        ),
        tool(
            "list_library",
            "Shared files with ed2k links and upload statistics.",
            json!({}),
            &[],
        ),
        tool(
            "list_uploads",
            "Active uploads and the waiting queue.",
            json!({}),
            &[],
        ),
        tool(
            "connect",
            "Connect to an eD2K server (best known one if no address is given), or disconnect.",
            json!({ "address": { "type": "string", "description": "ip:port" }, "disconnect": { "type": "boolean" } }),
            &[],
        ),
        tool(
            "file_comments",
            "Comments and ratings (0-5) others gave a file, from its sources and from Kad (looks them up, waits a few seconds).",
            json!({ "hash": hash }),
            &["hash"],
        ),
        tool(
            "rate_file",
            "Set our rating (0-5, 0 = none) and comment for a shared or downloading file.",
            json!({ "hash": hash, "rating": { "type": "integer", "minimum": 0, "maximum": 5 }, "comment": { "type": "string" } }),
            &["hash"],
        ),
        tool(
            "set_priority",
            "Set the priority of a download, or the upload priority of a shared file (very_low and very_high apply to uploads only).",
            json!({ "hash": hash, "priority": { "enum": ["very_low", "low", "normal", "high", "very_high", "auto"] }, "upload": { "type": "boolean", "description": "true = the shared file's upload priority" } }),
            &["hash", "priority"],
        ),
        tool(
            "set_preview",
            "Download a file in order (first and last parts first) so it can be played while it downloads.",
            json!({ "hash": hash, "preview": { "type": "boolean" } }),
            &["hash", "preview"],
        ),
        tool(
            "set_category",
            "Put a download in a category (\"\" = none). Categories and their folders are in the config.",
            json!({ "hash": hash, "category": { "type": "string" } }),
            &["hash", "category"],
        ),
        tool(
            "use_profile",
            "Switch to a named connection profile (bandwidth limits, slots, connections) from the config.",
            json!({ "name": { "type": "string" } }),
            &["name"],
        ),
        tool(
            "import_collection",
            "Download every file of an eMule collection (.emulecollection file as base64, or ed2k links one per line as text).",
            json!({ "data_base64": { "type": "string" }, "links": { "type": "string" } }),
            &[],
        ),
        tool(
            "import_emule",
            "Import an eMule or aMule profile from this machine: credits, servers, known files, shared folders; optionally the identity (user hash + key, needs a restart), unfinished downloads (moved) and settings (name, ports, speed limits). Without path, the first profile found.",
            json!({ "path": { "type": "string" }, "identity": { "type": "boolean" }, "downloads": { "type": "boolean" }, "settings": { "type": "boolean" } }),
            &[],
        ),
        tool(
            "add_link",
            "Handle any ed2k:// link: file (download), server (add), serverlist or nodeslist (import).",
            json!({ "link": { "type": "string" } }),
            &["link"],
        ),
    ]
}

fn arg_str<'a>(a: &'a Value, k: &str) -> Option<&'a str> {
    a.get(k).and_then(Value::as_str).filter(|s| !s.is_empty())
}

fn parse_hash(a: &Value) -> Result<Md4Hash, String> {
    arg_str(a, "hash")
        .ok_or("hash is required")?
        .parse()
        .map_err(|_| "invalid hash".to_string())
}

fn to_value<T: serde::Serialize>(v: T) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}

pub async fn call(e: &Engine, name: &str, a: &Value) -> Result<Value, String> {
    match name {
        "get_status" => Ok(to_value(e.status())),
        "file_comments" => {
            let h = parse_hash(a)?;
            if e.find_notes(&h) {
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
            Ok(to_value(e.notes(&h)))
        }
        "rate_file" => {
            let rating = a
                .get("rating")
                .and_then(Value::as_u64)
                .unwrap_or(0)
                .min(255) as u8;
            e.set_note(&parse_hash(a)?, rating, arg_str(a, "comment").unwrap_or(""))?;
            Ok(json!({ "ok": true }))
        }
        "set_priority" => {
            let h = parse_hash(a)?;
            let p: openmule_core::Priority =
                serde_json::from_value(a.get("priority").cloned().unwrap_or(Value::Null))
                    .map_err(|_| "invalid priority".to_string())?;
            if a.get("upload").and_then(Value::as_bool).unwrap_or(false) {
                e.set_upload_priority(&h, p)?;
            } else {
                e.set_download_priority(&h, p)?;
            }
            Ok(json!({ "ok": true }))
        }
        "set_preview" => {
            let on = a
                .get("preview")
                .and_then(Value::as_bool)
                .ok_or("preview is required")?;
            e.set_preview(&parse_hash(a)?, on)?;
            Ok(json!({ "ok": true }))
        }
        "set_category" => {
            let c = a
                .get("category")
                .and_then(Value::as_str)
                .ok_or("category is required")?;
            e.set_category(&parse_hash(a)?, c)?;
            Ok(json!({ "ok": true }))
        }
        "use_profile" => {
            e.use_profile(arg_str(a, "name").ok_or("name is required")?)?;
            Ok(json!({ "ok": true }))
        }
        "import_collection" => {
            let data = match (arg_str(a, "data_base64"), arg_str(a, "links")) {
                (Some(b), _) => openmule_core::util::from_base64(b)?,
                (None, Some(t)) => t.as_bytes().to_vec(),
                _ => return Err("data_base64 or links is required".into()),
            };
            let (name, added, skipped) = e.import_collection(&data).await?;
            Ok(json!({ "name": name, "added": added, "skipped": skipped }))
        }
        "import_emule" => {
            let path = match arg_str(a, "path") {
                Some(p) => std::path::PathBuf::from(p),
                None => {
                    openmule_core::migrate::find_profiles()
                        .into_iter()
                        .next()
                        .ok_or("no eMule or aMule profile found on this machine")?
                        .path
                }
            };
            let flag = |k| a.get(k).and_then(Value::as_bool).unwrap_or(false);
            let opts = openmule_core::migrate::ImportOptions {
                identity: flag("identity"),
                downloads: flag("downloads"),
                settings: flag("settings"),
            };
            Ok(to_value(e.import_profile(&path, opts).await?))
        }
        "search" => {
            let mb = |k| {
                a.get(k)
                    .and_then(Value::as_f64)
                    .map(|v| (v * 1_048_576.0) as u64)
            };
            let q = SearchQuery {
                text: arg_str(a, "query").ok_or("query is required")?.to_owned(),
                file_type: arg_str(a, "type").map(str::to_owned),
                min_size: mb("min_size_mb"),
                max_size: mb("max_size_mb"),
                extension: arg_str(a, "extension").map(str::to_owned),
                ..Default::default()
            };
            let network = match arg_str(a, "network") {
                Some("server") => Network::Server,
                Some("kad") => Network::Kad,
                _ => Network::All,
            };
            let id = e.start_search(q, network)?;
            let limit = a.get("limit").and_then(Value::as_u64).unwrap_or(20) as usize;
            for _ in 0..40 {
                tokio::time::sleep(Duration::from_millis(250)).await;
                if e.search(id)
                    .is_some_and(|s| !s.running && !s.results.is_empty())
                {
                    break;
                }
            }
            let mut s = e.search(id).ok_or("search vanished")?;
            s.results.truncate(limit);
            Ok(
                json!({ "search_id": id, "results": to_value(&s.results), "still_running": s.running }),
            )
        }
        "download" => {
            if let Some(link) = arg_str(a, "link") {
                return e.add_link(link).await.map(|m| json!({ "message": m }));
            }
            let sid = a
                .get("search_id")
                .and_then(Value::as_u64)
                .ok_or("give a link, or search_id and hash")?;
            let h = e.download_result(sid as u32, parse_hash(a)?)?;
            Ok(json!({ "message": "download started", "hash": h.to_string() }))
        }
        "list_downloads" => Ok(to_value(e.downloads())),
        "control_download" => {
            let h = parse_hash(a)?;
            let ok = match arg_str(a, "action") {
                Some("pause") => e.pause(&h),
                Some("resume") => e.resume(&h),
                Some("cancel") => e.cancel(&h),
                _ => return Err("action must be pause, resume or cancel".into()),
            };
            if ok {
                Ok(json!({ "ok": true }))
            } else {
                Err("no such download, or not possible in its current state".into())
            }
        }
        "list_library" => Ok(to_value(e.library())),
        "list_uploads" => Ok(to_value(e.uploads())),
        "connect" => {
            if a.get("disconnect").and_then(Value::as_bool) == Some(true) {
                e.disconnect_server();
                return Ok(json!({ "message": "disconnecting" }));
            }
            let addr = arg_str(a, "address")
                .map(|s| s.parse().map_err(|_| "address must be ip:port"))
                .transpose()?;
            e.connect_server(addr);
            Ok(json!({ "message": "connecting" }))
        }
        "add_link" => e
            .add_link(arg_str(a, "link").ok_or("link is required")?)
            .await
            .map(|m| json!({ "message": m })),
        _ => Err(format!("unknown tool: {name}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_are_well_formed() {
        let tools = tools();
        let mut names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
        assert_eq!(names.len(), tools.len(), "every tool has a name");
        for t in &tools {
            assert!(t["description"].as_str().is_some_and(|d| !d.is_empty()));
            let schema = &t["inputSchema"];
            assert_eq!(schema["type"], "object");
            // Every required argument is declared.
            for r in schema["required"].as_array().into_iter().flatten() {
                assert!(
                    schema["properties"].get(r.as_str().unwrap()).is_some(),
                    "{t}"
                );
            }
        }
        names.sort_unstable();
        let n = names.len();
        names.dedup();
        assert_eq!(names.len(), n, "tool names are unique");
        assert!(names.contains(&"get_status"));
        assert!(ADMIN_TOOLS.iter().all(|t| names.contains(t)));
    }

    #[test]
    fn arguments_are_validated() {
        let a = json!({ "q": "", "n": 3, "hash": "31d6cfe0d16ae931b73c59d7e0c089c0" });
        assert_eq!(arg_str(&a, "q"), None);
        assert_eq!(arg_str(&a, "n"), None);
        assert_eq!(arg_str(&a, "missing"), None);
        assert!(parse_hash(&a).is_ok());
        assert_eq!(parse_hash(&json!({})).unwrap_err(), "hash is required");
        assert_eq!(
            parse_hash(&json!({ "hash": "xyz" })).unwrap_err(),
            "invalid hash"
        );
    }
}
