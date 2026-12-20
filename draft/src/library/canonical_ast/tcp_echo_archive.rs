//! Closed comparison of the archived Linux loopback echo example.

use super::{bootstrap_stdio::Provider, AST_ENCODING_VERSION, BOOTSTRAP_LENGTH_CONTRACT as EMPTY};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "tcp_echo_archive_comparison";
pub const NET_SNAPSHOT: &str = "37654dceab560e876a953535504724b86b1088989388a3893c2811d2f17ae38b";
pub const NET_RECORD: &str = "a22a7dc61fd4dca4d50c11e5eca84c619be114ab58d94883fd20ad06095d04ca";
pub const MESSAGE: &[u8; 19] = b"LLMLang TCP echo\x00\xFF\n";

/// Exact original type and function pins for a selected provider.
pub struct Pin {
    pub name: &'static str,
    pub implementation: &'static str,
    pub interface: &'static str,
    pub signature: &'static str,
    pub contract: &'static str,
    pub number_and_arity: Option<(u16, usize)>,
}

pub const PINS: [Pin; 11] = [
    Pin {
        name: "syscalls.socket",
        implementation: "da76ccebec313bd8cd59bfaf97ff588c7001696d2b1d736549c97835ba8d072c",
        interface: "3ff1f7954bf680102169e3061ed5672d97dfbc33ba2aee3e75e635829ce463bf",
        signature: "4f0f4e234ab882d5008ef7660bb8427c41b88bbf48f14856480f7b7889db5e3b",
        contract: EMPTY,
        number_and_arity: Some((41, 3)),
    },
    Pin {
        name: "syscalls.bind",
        implementation: "d22d7a26b3c5602e5fd4136226efdccd166021ab5ae05be3832ae0cf2fa1311b",
        interface: "2d76b2dcaf966209bcf0d92a11031e1dee6abd85b443847db3cb1cac79b18505",
        signature: "7188b1093489cc3043523ca76e5bb2fea14be4d37c135d1532ac6d85fdeb9678",
        contract: EMPTY,
        number_and_arity: Some((49, 3)),
    },
    Pin {
        name: "syscalls.listen",
        implementation: "fa97818ae89eba81f3c44d2db8b03baed9492dd072a49bc48d99d0dc93f47b07",
        interface: "8249c997876c1d71c9e29186f8d8ebfb2bddbf47f70b98a7f9b5865c4437d5a1",
        signature: "31db3de34edc4602ddf2de795ff48c1dd307c45b43d0582d8c2b21726147c65f",
        contract: EMPTY,
        number_and_arity: Some((50, 2)),
    },
    Pin {
        name: "syscalls.getsockname",
        implementation: "6d4fe3fa6dfa02e5915a06a8adf8e4757ec95301bfe4013d9f84c2fc426b507a",
        interface: "630758547f2f79d9166454595e15101eeafe368edd993672ba3487ceb143615f",
        signature: "554fbcc1b06da87a8d3dd5253e956521e7428d77e4f284b49ce76b266e5657ee",
        contract: EMPTY,
        number_and_arity: Some((51, 3)),
    },
    Pin {
        name: "syscalls.connect",
        implementation: "702ca0a20c160294aa47a1652f83b14037cec0b97d83ea8a36ab087d087306d5",
        interface: "e40a283f2d29749a0984b3c87562a23679eee1981d27268057dcad050e17add9",
        signature: "5cd58d8e9e139108858b85542e71a2ad1f04442d6ac34b0d73bd7d0b4344960b",
        contract: EMPTY,
        number_and_arity: Some((42, 3)),
    },
    Pin {
        name: "syscalls.accept",
        implementation: "4808942c2916fd3fd0b39a4ba1339f62302c67384bf2ff159e5d0c23c6bfcf80",
        interface: "cbdbb4db79f29d206938571e63c767edeefa06f6ec2f3b04bda13428297628a0",
        signature: "d97e4aab6a042f54f7b566845dd122edc3c00087fa56ac6c432d063850078a75",
        contract: EMPTY,
        number_and_arity: Some((43, 3)),
    },
    Pin {
        name: "syscalls.write",
        implementation: "964206d68d5b014cbed8f8e84a1e256e89f3202e777b22cabbf7836c662edc88",
        interface: "93eb0d9b033af50dea2da855154a8a42099a1dd476b2c475a1df62a4d8693731",
        signature: "1858ad92e63e7d588c52742695a41cc721d32c0273772ccd5600221f59f074ce",
        contract: EMPTY,
        number_and_arity: Some((1, 3)),
    },
    Pin {
        name: "syscalls.read",
        implementation: "3c031b9d4aeaeabca997a31c3b7210f6c4631d06176e3a1ed3ca1d73007ee04e",
        interface: "8cf33cac0ee2dad9a642eca6ca6605652e16a80ce4448cbfe4f5260efe946dc3",
        signature: "5d7d3787f28fd24aae4c86a129ce1ec5291fdb59132bff45dd2b70131a66b96b",
        contract: EMPTY,
        number_and_arity: Some((0, 3)),
    },
    Pin {
        name: "syscalls.close",
        implementation: "f110cded299a0c02ce07b3155baa9b8967a466786208f8aa0d16841fbf6b1fdd",
        interface: "26dffaf28d2476bee8eee5fa3f2979d4dba68c69351d9d457b466085dcbeb201",
        signature: "07a0a26887555c9a1f9fb3b9e323289603d9967ca8eee4b4720d42cda371b64f",
        contract: EMPTY,
        number_and_arity: Some((3, 1)),
    },
    Pin {
        name: "linux_net.sockaddr_in_loopback",
        implementation: "e2d87546fb7fd3e3dbaad11df18f7f8717b5cc8c691a7d9c88bead4a19a48c38",
        interface: "5e0c46e07372587141bc7692fbf8853e67c421ceec50ab76bd60a97abf0ec982",
        signature: "578c1f9a45ef723f8cd65b6b67372d35bb0c91c3633c6b9e966bd1f899108789",
        contract: "c765b2d24e3c45faa6206689bf092a99a37ed33babafa4dfe5b72c0bde548bf7",
        number_and_arity: None,
    },
    Pin {
        name: "linux_net.sockaddr_in_size",
        implementation: "1a2747ef1eb0f81bf586ff125e4da94f17fe6c54dcf4a4a4a4a07fc514d0b15a",
        interface: "382541a91ec89cb4179b6a83a384564a88d55758d5146d2703ad8532947de9d9",
        signature: "e779f6d7355ad50d2370a849f8dd48a7c8968fa77e5c64d61995ad38d845df87",
        contract: "c9b4280c32e68d204db3f1c6d8d191d826160e77fe25813888aa707fe3a12d04",
        number_and_arity: None,
    },
];

fn expected_providers() -> [Provider; 11] {
    PINS.map(|pin| {
        let (version, snapshot) = if pin.number_and_arity.is_some() {
            (
                "12e672b313d44ffbf5cb3b6525a5a09a19e7089f281ce5372303e90792ee13df",
                "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661",
            )
        } else {
            (
                "3820112ed487b0b1ecf2c2fe2e4687001e0b40fd6bdfc43f42cb45dc4c4fea50",
                NET_SNAPSHOT,
            )
        };
        Provider {
            version_hash: version.into(),
            snapshot_id: snapshot.into(),
            qualified_interface: pin.name.into(),
            interface_hash: pin.interface.into(),
            required_contract_hash: pin.contract.into(),
            function_signature_hash: pin.signature.into(),
            implementation_hash: pin.implementation.into(),
        }
    })
}

/// Preserve setup short-circuit order, exactly two transfer directions and release order.
pub fn comparison_body(providers: &[Provider; 11]) -> Result<Value> {
    if *providers != expected_providers() {
        return Err(invalid("changed archived TCP echo providers"));
    }
    let [socket, bind, listen, bound_address, connect, accept, write, read, close, loopback, size] =
        providers;
    Ok(json!({"encoding_version":AST_ENCODING_VERSION,"body":{
        "kind":KIND,
        "signature":"() -> ExitStatus",
        "target":{"arch":"x86_64","os":"linux"},
        "descriptor_initialization":{"socket":socket,"arguments":[2,524289,0],
            "listener_negative_returns":1,"client":-1,"server":-1,"status":1,"successful_result_cast":"i32"},
        "address":{"loopback":loopback,"port":0,"size":size,"size_cast":"i32","record":NET_RECORD,
                   "size_bytes":16,"alignment_bytes":4},
        "setup":[
            {"call":bind,"inputs":["listener","exclusive_address","address_size"]},
            {"call":listen,"inputs":["listener",1]},
            {"call":bound_address,"inputs":["listener","exclusive_address","exclusive_address_size"]},
            {"assign_client":{"call":socket,"arguments":[2,524289,0]}},
            {"call":connect,"inputs":["client","exclusive_address","address_size"]},
            {"assign_server":{"call":accept,"inputs":["listener",null,null]}}
        ],
        "setup_negative":"exit_exchange",
        "transfer":{
            "message":MESSAGE,"buffers":{"received":{"fill":0,"extent":19},"response":{"fill":0,"extent":19}},
            "routes":[["client","server","received"],["server","client","response"]],
            "send":{"call":write,"from":"source_as_u32","buffer":"shared_message_suffix",
                    "requested":"message_length_minus_sent","cursor":"sent"},
            "receive":{"call":read,"from":"destination_as_u32","buffer":"exclusive_current_buffer_suffix",
                       "requested":"current_buffer_length_minus_count","cursor":"count"},
            "cursor_initial":0,"positive_result_added_as":"usize","interrupted_result":-4,
            "interrupted":"retry_same_suffix","other_nonpositive":"exit_exchange",
            "mismatched_buffer":"exit_exchange"
        },
        "output":{"descriptor":1,"call":write,"buffer":"shared_response_suffix",
                  "requested":"response_length_minus_sent","cursor_initial":0,"positive_result_added_as":"usize",
                  "interrupted_result":-4,"interrupted":"retry_same_suffix","other_nonpositive":"exit_exchange",
                  "completed_status":0},
        "cleanup":{"call":close,"ordered_descriptors":["nonnegative_server","nonnegative_client","listener"],
                   "negative_status":1,"always_check_remaining":true}
    }}))
}

/// Project the complete original archive entry.
pub fn project(source: &str, providers: &[Provider; 11]) -> Result<Value> {
    let getsockname: syn::Expr = syn::parse_str(
        "getsockname(listener, &mut address as MutPtr<sockaddr>, &mut address_size)",
    )
    .expect("valid archived getsockname expression");
    let expected: Block = parse_quote!({
        let listener = unsafe { socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0) };
        if listener < 0 {
            return 1;
        }
        let listener = listener as I32;
        let mut address = linux_net::sockaddr_in_loopback(0);
        let mut address_size = linux_net::sockaddr_in_size() as I32;
        let mut client = -1_i32;
        let mut server = -1_i32;
        let mut status = 1;
        'exchange: {
            if unsafe { bind(listener, &mut address as MutPtr<sockaddr>, address_size) } < 0
                || unsafe { listen(listener, 1) } < 0
                || unsafe { #getsockname } < 0
            {
                break 'exchange;
            }
            client = unsafe { socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0) } as I32;
            if client < 0
                || unsafe { connect(client, &mut address as MutPtr<sockaddr>, address_size) } < 0
            {
                break 'exchange;
            }
            server = unsafe { accept(listener, null, null) } as I32;
            if server < 0 {
                break 'exchange;
            }

            let message = b"LLMLang TCP echo\x00\xFF\n";
            let mut received = [0_u8; 19];
            let mut response = [0_u8; 19];

            for (source, destination, bytes) in [
                (client, server, &mut received),
                (server, client, &mut response),
            ] {
                let mut sent = 0;
                while sent < slice::len(message) {
                    let written = unsafe {
                        write(source as U32, &message[sent..], slice::len(message) - sent)
                    };
                    if written == -EINTR {
                        continue;
                    }
                    if written <= 0 {
                        break 'exchange;
                    }
                    sent += written as Usize;
                }
                let mut count = 0;
                while count < slice::len(bytes) {
                    let remaining = slice::len(bytes) - count;
                    let read_count =
                        unsafe { read(destination as U32, &mut bytes[count..], remaining) };
                    if read_count == -EINTR {
                        continue;
                    }
                    if read_count <= 0 {
                        break 'exchange;
                    }
                    count += read_count as Usize;
                }
                if &*bytes != message {
                    break 'exchange;
                }
            }
            let mut sent = 0;
            while sent < slice::len(response) {
                let written = unsafe { write(1, &response[sent..], slice::len(response) - sent) };
                if written == -EINTR {
                    continue;
                }
                if written <= 0 {
                    break 'exchange;
                }
                sent += written as Usize;
            }
            status = 0;
        }
        if server >= 0 && unsafe { close(server as U32) } < 0 {
            status = 1;
        }
        if client >= 0 && unsafe { close(client as U32) } < 0 {
            status = 1;
        }
        if unsafe { close(listener as U32) } < 0 {
            status = 1;
        }
        return status;
    });
    let actual: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid archived TCP echo source"))?;
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("changed archived TCP echo source"));
    }
    comparison_body(providers)
}

/// Decode only the original archive comparison representation.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let expected = comparison_body(&expected_providers())?;
    if *ast != expected {
        return Err(invalid("noncanonical archived TCP echo comparison"));
    }
    Ok(expected)
}
