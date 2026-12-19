generator python {
  output_type "python/pydantic"
  output_dir ".."
  version "0.226.3"
  default_client_mode "sync"
}

client<llm> Fixture {
  provider openai
  options {
    base_url env.LLMLANG_BAML_FIXTURE_URL
    api_key "fixture-only"
    model "fixture-model"
  }
}

enum Operation {
  ReplaceBody @alias("replace_body")
}

enum Revision {
  Old @alias("r0")
  Current @alias("r1")
}

class Edit {
  op Operation
  expected_revision Revision
  body string
}

function Propose(case_id: string) -> Edit {
  client Fixture
  prompt #"Replay fixed reply CASE={{ case_id }}.
{{ ctx.output_format }}"#
}
