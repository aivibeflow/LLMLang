generator python {
  output_type "python/pydantic"
  output_dir ".."
  version "0.226.3"
  default_client_mode "sync"
}

client<llm> FixedParser {
  provider openai
  options {
    base_url "http://127.0.0.1:1"
    api_key "fixture-only"
    model "parser-only"
  }
}

enum Binding {
  Primary @alias("primary")
  Alternate @alias("alternate")
}

class Stage {
  binding Binding
  source string
}

class StagedEdit {
  task string
  profile string
  stages Stage[]
}

function Propose() -> StagedEdit {
  client FixedParser
  prompt #"Parse one fixed public edit with bindings, source and ordered stages.
{{ ctx.output_format }}"#
}
