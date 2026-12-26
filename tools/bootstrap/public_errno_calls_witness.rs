// Observe the integer returns only. No errno pointer crosses this fixture.
fn main() {
    use std::os::fd::AsRawFd;
    let args: Vec<_> = std::env::args().collect();
    if args.len() == 3 {
        let raw: i64 = args[2].parse().unwrap();
        let result = match args[1].as_str() {
            "dup" => dup(-1),
            "dup3" => dup3(-1, 211, -1),
            "fsync" => fsync(-1),
            "fchmod" => fchmod(-1, 0xabcd_01a4),
            "ftruncate" => ftruncate(-1, i64::MIN),
            _ => unreachable!(),
        };
        assert_eq!(result.unwrap(), if raw < 0 { -1 } else { raw as i32 });
        return;
    }
    let file = std::fs::File::create_new("observer-test").unwrap();
    let fd = file.as_raw_fd();
    assert_eq!(ftruncate(fd, 37).unwrap(), 0);
    assert_eq!(fchmod(fd, 0o600).unwrap(), 0);
    assert_eq!(fsync(fd).unwrap(), 0);
    assert_eq!(lseek(fd, 0, 2).unwrap(), 37);
    assert_eq!(dup3(fd, fd, 0).unwrap(), -1);
    let copy = dup(fd).unwrap();
    assert!(copy >= 0);
    assert_eq!(close(copy).unwrap(), 0);
    for result in [
        dup(-1),
        dup3(-1, 211, 0),
        close(-1),
        fchmod(-1, 0),
        fsync(-1),
        ftruncate(-1, 0),
    ] {
        assert_eq!(result.unwrap(), -1);
    }
    assert_eq!(lseek(-1, 0, 0).unwrap(), -1);
}
