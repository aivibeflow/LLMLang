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


def slot_declarations(plain):
    for name in (TASK_SLOT, THREAD_SLOT):
        interface = f"{name}_interface"
        yield {
            "op": "put_function", "id": name, "signature": SIGNATURE,
            "canonical_body": f"{{ builtin__{name}() }}", "provided_contract": plain,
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
