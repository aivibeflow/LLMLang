//! Authenticate the published binary32/binary64 square-root migration bindings.
//! Keep each width independently selectable until its portable source is ready.

#[derive(Clone, Copy)]
pub(super) struct Sources<'a> {
    pub(super) f32: Option<&'a str>,
    pub(super) f64: Option<&'a str>,
    pub(super) f80: Option<&'a str>,
}

impl Sources<'_> {
    pub(super) fn raw_wrapper(&self, implementation: &str, body: &str) -> bool {
        let Self { f32, f64, f80 } = *self;
        let available = match (body, implementation) {
            (
                "{ builtin__sqrt_f80(value) }",
                "5bfdd85241489c7abf4441f1abb86bf357da491f0ec79438bf77eae68e0ace65"
                | "a98f5c691ff8f2c4c9c1a03b0e7c5e3ee75ba4944334833d6211b5be598f1a31"
                | "ffa8b81ca63194a865e6ee8e3af190cecffb8c25e48b9b92423fccf35e57be05",
            ) => f80,
            (
                "{\n    builtin__sqrt_f32(value)\n}",
                "525870b94a558279e6dc534ef7c02618b314ffb8aacb09ce9561fcc52c40cd2b"
                | "6b5bd7cc602644dd1be47c293984ef75210cc4a93595d9a5054715c23dc34599"
                | "831dbb6b916b07166f7e10f858b4af88e1ed46b97386114bb49fe7fd2adfb4f5"
                | "cdb157a4ac6732a3632da38f999b9d1efebd96bf73ebd5368d6fc72ccde0a053",
            ) => f32,
            (
                "{\n    builtin__sqrt_f64(value)\n}",
                "1e0bf92fdc6bd82227348a6e56d3104e7656bd5b6a5cf7956cfbdf5471cd4420"
                | "24f25265584203631186d6d83cdca5973fcd74147db921883b3c2059e9f395ba"
                | "cab3716aa7f04608d216d4fcd4048e24aa55ce264a17f04ec33f4cf52cc9e27c"
                | "ccdc1261b12295860293082392ab7b5c5ae2017368389e599e3214465119b652",
            ) => f64,
            _ => None,
        };
        available.is_some()
    }

    pub(super) fn rewrite(&self, owner: &str, implementation: &str, body: &str) -> Option<String> {
        if owner != "libm" {
            return None;
        }
        let Self { f32, f64, f80 } = *self;
        let source = match (body, implementation) {
            (
                "{ builtin::sqrt_f80(value) }",
                "2fe5bdea4acb129bd517eed464ce0fa1c423f6b917a54a406860ee4470497422"
                | "510fd25d09d0a54192e0e87c4f526597d9af17484d528e3bf494704f492e232b"
                | "f31917dd7b7fd968004048e8494534771fff0c55e55e99cc7757849108cf265b",
            ) => f80,
            (
                "{\n    builtin::sqrt_f32(value)\n}",
                "011ec237dff2161fabc978f514e99b7a4c9443f84248ed7d8fb53f5bcfe92084"
                | "8fe32650686921631520dd50967aa01027ca11461fa6cb3d5e6211e24ce06577"
                | "f94d83b09dcd0da0a1092de0a9c79bb8adad39f1a74f1301819625d7cde36680"
                | "fc41aeeeff463320a205a15d011b1b419d52c8b23af37ab65b86d7f599e08066",
            ) => f32,
            (
                "{\n    builtin::sqrt_f64(value)\n}",
                "1a0efccb6f32e76104c328661e8540499b21e9d1c84ea666a41b4f24f752eed9"
                | "3c36a1fccce6ec796e1e542bc37da9507d608fe9f0ea03443e7aa41147fc6f3d"
                | "6525199ebfb8722828b66dfbdcef367a2d44fe08aac74d86f99aebd24950803d"
                | "77dd2876ad66055ae7b389f1e478521676e072592377ef7934349cfaf6209693",
            ) => f64,
            _ => None,
        }?;
        Some(source.trim().to_owned())
    }
}
