// Private native witness only. The only File operations are selected exports.
use restored::{
    Constant_04b5a3a9134a00dd5838b21caa93d8ef8129f2d276a89344b0f35e4b0db2771b as Access,
    Constant_62b29fe74322e8e1c75efe95e0a318ce30f47e23fdf1b5c3fd91433506903f5b as Creation,
    Record_2a72ee77f894887df7b026e17b95d70c14a0e456b1bff0b4c8f8a1b051832f5d as Options,
};

extern "C" {
    fn fcntl(fd: i32, command: i32, ...) -> i32;
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let mut file = open(
        args[1].as_bytes(),
        Options {
            access: Access::ReadOnly,
            creation: Creation::OpenExisting,
            truncate: false,
            append: false,
        },
    )
    .unwrap()
    .unwrap();
    let fd = file.__llmlang_resource_get() as i32;
    let mut storage = [0xa5u8; 8];
    let n: usize = args[2].parse().unwrap();
    let dst = &mut storage[1..1 + n];
    let mut progress = 0;
    let mut interruptions = 0;
    let outcome = loop {
        if progress == dst.len() {
            break "complete";
        }
        let start = progress;
        let returned = read(&mut file, &mut dst[start..]).unwrap();
        assert_eq!(&dst[..start], &b"abcdef"[..start]);
        match returned {
            Ok(Outcome::Bytes(k)) => {
                assert!(k > 0 && k <= (n - start) as u64);
                progress += k as usize;
            }
            Ok(Outcome::Eof) => break "eof",
            Err(Cause::Interrupted) => interruptions += 1,
            Err(Cause::Other) => break "error",
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(&dst[..progress], &b"abcdef"[..progress]);
    assert_eq!(storage[0], 0xa5);
    assert!(storage[1 + n..].iter().all(|b| *b == 0xa5));
    assert_eq!(unsafe { fcntl(fd, 1) }, 1);
    if args[3] == "drop" {
        drop(file)
    } else {
        close(file).unwrap().unwrap();
    }
    assert_eq!(unsafe { fcntl(fd, 1) }, -1);
    println!("{outcome} {progress} {interruptions}");
}
