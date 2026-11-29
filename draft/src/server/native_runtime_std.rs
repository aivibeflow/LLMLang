use std::ffi::CString;

type LaunchArgs = Vec<Vec<u8>>;

trait LlmlangPush {
    type Item;
    fn push(&mut self, value: Self::Item);
}

impl LlmlangPush for Vec<u8> {
    type Item = u8;
    fn push(&mut self, value: u8) {
        Vec::push(self, value);
    }
}

impl LlmlangPush for String {
    type Item = char;
    fn push(&mut self, value: char) {
        String::push(self, value);
    }
}

fn llmlang_join_args(args: &[Vec<u8>], separator: &u8) -> Vec<u8> {
    args.join(separator)
}

fn llmlang_owned_text(input: &str) -> String {
    String::from(input)
}

fn llmlang_decimal(value: u64) -> String {
    value.to_string()
}

fn errno_message(errno: isize) -> Vec<u8> {
    format!("Error: Kernel(Errno({errno}))\n").into_bytes()
}
