//! Documentation resources packaged with this server build.

use serde_json::{json, Value};

pub const URI_PREFIX: &str = "llmlang://doc/";
pub const MIME_TYPE: &str = "text/markdown";
pub const INSTRUCTIONS: &str = concat!(
    "Read llmlang://doc/index.md in full below before using any tools.\n\n",
    include_str!("../../build/server/README.md"),
);

struct Document {
    path: &'static str,
    title: &'static str,
    description: &'static str,
    text: &'static str,
}

const DOCUMENTS: &[Document] = &[
    Document {
        path: "index.md",
        title: "LLMLang documentation",
        description: "Read this index first to find the guide for your task.",
        text: include_str!("../../build/server/README.md"),
    },
    Document {
        path: "server.md",
        title: "Unified server",
        description: "MCP connection and unified package workflows.",
        text: include_str!("../../build/server/README.md"),
    },
    Document {
        path: "lang.md",
        title: "LLMLang syntax",
        description: "Language syntax and the scalar authoring format.",
        text: include_str!("../../docs/lang.md"),
    },
    Document {
        path: "examples.md",
        title: "LLMLang examples",
        description: "Example packages and their expected behavior.",
        text: include_str!("../../examples/README.md"),
    },
    Document {
        path: "native-package-authoring.md",
        title: "LLMLang native package authoring",
        description: "Walkthrough and authoring rules for a native package with scalar contracts over MCP.",
        text: include_str!("../../docs/native-package-authoring.md"),
    },
    Document {
        path: "example-publishing.md",
        title: "LLMLang example publishing",
        description: "Check-in checklist for an example package directory.",
        text: include_str!("../../docs/example-publishing.md"),
    },
    Document {
        path: "toolchain-environment.md",
        title: "LLMLang toolchain environment",
        description: "Verifier executables, runtimes, and MCP session behavior for server setup.",
        text: include_str!("../../docs/toolchain-environment.md"),
    },
];

pub fn list() -> Vec<Value> {
    DOCUMENTS
        .iter()
        .map(|doc| {
            json!({
                "uri": format!("{URI_PREFIX}{}", doc.path),
                "name": doc.path,
                "title": doc.title,
                "description": doc.description,
                "mimeType": MIME_TYPE,
            })
        })
        .collect()
}

pub fn read(uri: &str, path: &str) -> Option<Value> {
    let text = DOCUMENTS.iter().find(|doc| doc.path == path)?.text;
    Some(json!({"contents": [{"uri":uri, "mimeType": MIME_TYPE, "text": text}]}))
}
