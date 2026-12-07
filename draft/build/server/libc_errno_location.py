"""Author the current-context errno location and its target slot imports."""

TARGET = {"arch": "x86_64", "os": "linux"}
TASK_SLOT = "libc_task_errno_slot"
THREAD_SLOT = "libc_thread_errno_slot"
SIGNATURE = "() -> CMutPtr<I32>"
CONTRACT = "current_errno_origin()"
LOCATION = """{
    unsafe {
        let task = builtin::libc_task_errno_slot();
        let thread_slot = builtin::libc_thread_errno_slot();
        if c_is_null(task) { thread_slot } else { task }
    }
}"""


def slot_specs():
    for name in (TASK_SLOT, THREAD_SLOT):
        yield name, SIGNATURE, f"{{ builtin__{name}() }}"


def slot_declarations(plain):
    for name, signature, body in slot_specs():
        interface = f"{name}_interface"
        yield {
            "op": "put_function", "id": name, "signature": signature,
            "canonical_body": body, "provided_contract": plain,
            **TARGET,
        }
        yield {
            "op": "put_interface", "id": interface, "name": f"builtin.{name}",
            "public_contract": plain,
        }
        yield {
            "op": "bind", "interface": {"local": interface}, "implementation": {"local": name},
            "expected_implementation": None, **TARGET,
        }


def location_declarations(source=LOCATION, *, expected=None):
    contract = {"local": "current_errno"}
    interface = {"local": "errno_location_interface"}
    return [
        {"op": "put_contract", "id": "current_errno", "rules": [
            {"kind": "ensures", "predicate": CONTRACT},
        ]},
        {"op": "put_function", "id": "errno_location", "signature": SIGNATURE,
         "canonical_body": source, "provided_contract": contract, **TARGET},
        {"op": "put_interface", "id": interface["local"], "name": "errno_location",
         "public_contract": contract},
        {"op": "bind", "interface": interface, "implementation": {"local": "errno_location"},
         "expected_implementation": expected, **TARGET},
        {"op": "put_export", "interface": interface, "declaration": {
            "abi": "linux-x86_64-sysv", "signature": {"parameters": [], "result": "int_ptr"},
            "symbol": "llmlang_c_errno_location",
        }},
    ]


GET_SIGNATURE = "safe () -> I32"
SET_SIGNATURE = "safe (value: I32) -> Unit"
GET_BODY = "{ unsafe { *libc::errno_location() } }"
SET_BODY = "{ unsafe { *libc::errno_location() = value; } }"


def access_declarations(*, expected=None, write=SET_BODY):
    expected = expected or {}
    for name, signature, body, predicate in (
        ("errno_get", GET_SIGNATURE, GET_BODY, "reads_current_errno()"),
        ("errno_set", SET_SIGNATURE, write, "writes_current_errno(value)"),
    ):
        contract_id = name + "_contract"
        contract = {"local": contract_id}
        interface = {"local": name + "_interface"}
        yield {"op": "put_contract", "id": contract_id, "rules": [
            {"kind": "ensures", "predicate": predicate},
        ]}
        yield {"op": "put_function", "id": name, "signature": signature,
               "canonical_body": body, "provided_contract": contract, **TARGET}
        yield {"op": "put_interface", "id": interface["local"], "name": name,
               "public_contract": contract}
        yield {"op": "bind", "interface": interface, "implementation": {"local": name},
               "expected_implementation": expected.get(name), **TARGET}
