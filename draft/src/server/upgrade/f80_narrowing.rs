//! Exact v9-v11 F80 narrowing bindings in published builtin archives.
//!
//! Project packages have no calls to these exports. Custom packages must
//! switch to the corresponding libm::to_*_f80 function before upgrading.

pub(super) fn raw_wrapper(implementation: &str, body: &str) -> bool {
    matches!(
        (body, implementation),
        (
            "{ builtin__to_e4m3fn_f80(value) }",
            "5dd4922c4a8fbdb7340118c1d20a3f0748069612c1c262aadfd9636a77c73716"
                | "1cd1b98d82eccd3e276313d6f2561b6ba656e605456cf51c61f4f99ed9bbc920"
                | "54addcc6bde366766648b023f56a98b7db374ec316ce49f2d57b4753af2147c7",
        ) | (
            "{ builtin__to_e5m2_f80(value) }",
            "c86940d0c572dbbf2d3300e73df554390a27fe4aa390fd3b23e20c7b4119aca3"
                | "3a5ed2d2d2ec167e3601fb6baa661cb2469d942cbeff6a404b43c75c7840df3a"
                | "e2340bfdf94fec397d68ddbea52ad2f872f7bfcfcdd02a9df45695458ba7be58",
        ) | (
            "{ builtin__to_f16_f80(value) }",
            "71b4c067f8875fe5a15dcaa7e4a308af96d167c86214da59cb49dd212f13da7e"
                | "6d7c23baca8b028bb2ab18233ae1448638a80b5ca49edb56ff591e1e1b779024"
                | "a1dbfd194d0cf5f5f56ddf0efdab3a7d4290e0c4190d611acfc3de4f6d42e7bc",
        ) | (
            "{ builtin__to_f32_f80(value) }",
            "114b53381c82ccf855a89c816cf12813e719ac1dbe1848e63d9a41942d7268fe"
                | "0cf6f3b4cbe6778e4e28f19d19db5b55f88717e90db9c7acba1fdb03e4361451"
                | "78918eb1f880c6acb2f0623efed617168547a36e7aec90db1ea70dc44ef71724",
        ) | (
            "{ builtin__to_f64_f80(value) }",
            "352109c6f36fc439baabdf2d9c2de3465064c15397d7af14f385f13d658b2b65"
                | "a2fbb640c1256105385ab64b1f5cd0f1f2f02c2a2cba607dd74b73a3b469ff88"
                | "e29ef7a482baf4999da884990e36b7689717a35658c41dc0c8bbef30b72b0b89",
        )
    )
}
