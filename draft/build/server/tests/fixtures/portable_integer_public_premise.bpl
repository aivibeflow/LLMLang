// Provider-independent declaration used by the portable caller.
procedure required_read() returns (result_value: int, result_error: int);
  ensures -2147483648 <= result_value && result_value <= 2147483647;
  ensures result_error == 0 && result_value >= 0;

// The binding must discharge body conformance and public refinement for
// each actual selected provider before the caller's result is admitted.
procedure linux_body() returns (result_value: int);
  ensures result_value == 37;
implementation linux_body() returns (result_value: int) {
  result_value := 37;
}
procedure darwin_body() returns (result_value: int);
  ensures result_value == 81;
implementation darwin_body() returns (result_value: int) {
  result_value := 81;
}
procedure linux_refinement() {
  var value: int;
  havoc value;
  assume value == 37;
  assert value >= 0;
}
procedure darwin_refinement() {
  var value: int;
  havoc value;
  assume value == 81;
  assert value >= 0;
}

// Keep the caller theorem unchanged while breaking each prerequisite.
procedure darwin_bad_body() returns (result_value: int);
  ensures result_value == 81;
implementation darwin_bad_body() returns (result_value: int) {
  result_value := -1;
}
procedure darwin_bad_refinement() {
  var value: int;
  havoc value;
  assume value == -1;
  assert value >= 0;
}

procedure portable_public() returns (result_value: int, result_error: int);
  ensures result_error == 0 && result_value >= 0;
implementation portable_public() returns (result_value: int, result_error: int) {
  call result_value, result_error := required_read();
}
procedure portable_literal() returns (result_value: int, result_error: int);
  ensures result_error == 0 && result_value == 37;
implementation portable_literal() returns (result_value: int, result_error: int) {
  call result_value, result_error := required_read();
}
