# LLMLang documentation

**About this document:** Start here if you are working with LLMLang in a
checkout or through the Model Context Protocol (MCP). Read this entire index
first, then open only the pages needed for your task. This Markdown is the
source for both routes; the server bundles it verbatim rather than generating
an index from the resource list.

## References: choose your task

| Task | Checkout | MCP resource |
| --- | --- | --- |
| Set up the daemon, connect a client, or choose a first workflow | [Agent bootstrap](bootstrap.md) | [Read bootstrap](llmlang://doc/bootstrap.md) |
| Change an existing scalar package and verify and build the result | [Edit a scalar package](edit-package.md) | [Read the edit guide](llmlang://doc/edit-package.md) |
| Look up MCP request and response conventions, profiles, or conflict recovery | [Server guide](server.md) | [Read the server guide](llmlang://doc/server.md) |
| Look up function bodies, signatures, or contract predicates | [Language reference](lang.md) | [Read the language reference](llmlang://doc/lang.md) |
| Find a checked-in package to inspect, build, or run | [Example catalog](../examples/README.md) | [Read the example catalog](llmlang://doc/examples.md) |
| Author a native package with scalar helpers, I/O, or process cases | [Native package authoring](native-package-authoring.md) | [Read the authoring guide](llmlang://doc/native-package-authoring.md) |
| Prepare a package and its evidence for check-in | [Example publishing](example-publishing.md) | [Read the publishing guide](llmlang://doc/example-publishing.md) |
| Resolve verifier executables, compiler requirements, or session setup | [Toolchain environment](toolchain-environment.md) | [Read the environment guide](llmlang://doc/toolchain-environment.md) |
| Understand the architecture, semantic graph, and package identities | [Architecture RFC](../RFC.md) | [Read the RFC](llmlang://doc/rfc.md) |

## Read and act over MCP

The `initialize` response includes this entire index in
`result.instructions`. If your client shows it in full, do not request it
again. If the client hides or truncates the instructions, call
`resources/read` with the index URI as `uri`, as shown below. To open another
page, pass the full URI from its MCP link to the same method and read the
Markdown in `result.contents[0].text`. Use the relative links in a checkout.

From the repository root, with the daemon running and its token in
`LLMLANG_MCP_TOKEN`, the bundled client can print the index text:

```sh
doc_root=llmlang://doc/
python3 draft/build/server/mcp_client.py resources/read \
  "{\"uri\":\"${doc_root}index.md\"}" --url http://127.0.0.1:8765/mcp |
  jq -r '.contents[0].text'
```

Before calling a tool, obtain `tools/list` from the connected server. Select
the entry by exact tool name and read its `inputSchema`, including the
applicable operation variant. Keep its `outputSchema` for checking the
result. Filter the list in the client; do not print or paste the entire
catalog. The connected server's schemas determine which fields and profile
options are available. Check for a JSON-RPC error or a tool result with
`isError` before using any returned identifiers.
