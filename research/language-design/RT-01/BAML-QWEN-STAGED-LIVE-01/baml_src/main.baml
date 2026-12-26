generator python {
  output_type "python/pydantic"
  output_dir ".."
  version "0.226.3"
  default_client_mode "sync"
}

client<llm> ParseOnly {
  provider openai
  options {
    base_url "http://127.0.0.1:1"
    api_key "local-fixture-no-credentials"
    model "parse-only"
  }
}

class Stage {
  binding string
  scope string
  effects string[]
}

class StagedEdit {
  ticket string
  stages Stage[]
}

function Propose() -> StagedEdit {
  client ParseOnly
  prompt #"Parse a two-stage edit.
{{ ctx.output_format }}"#
}
