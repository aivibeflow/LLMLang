// Compiled against the emitted Linux stdlib, using its actual protected File.
fn main() {
    extern "C" {
        fn fcntl(fd: i32, cmd: i32, ...) -> i32;
    }
    let flags = |fd: i32| unsafe { fcntl(fd, 1) };
    let mode = std::env::args().nth(1).unwrap();
    if mode == "error" {
        assert!(stdin().unwrap().is_err());
        return;
    }
    let mut peer = stdin().unwrap().unwrap();
    let first = peer.__llmlang_resource_get() as i32;
    assert!(first >= 3);
    if mode == "closed" {
        // Fault injection checks control flow only. The injected syscall
        // never entered the kernel and does not establish a release fact.
        assert!(close(peer).unwrap().is_err());
        return;
    }
    let mut second = stdin().unwrap().unwrap();
    let other = second.__llmlang_resource_get() as i32;
    assert!(other >= 3 && other != first);
    assert_eq!((flags(first), flags(other)), (1, 1));
    assert_eq!(seek(&mut second, Origin::Start(5)).unwrap().unwrap(), 5);
    assert_eq!(seek(&mut peer, Origin::Current(0)).unwrap().unwrap(), 5);
    close(second).unwrap().unwrap();
    assert_eq!((flags(first), flags(other)), (1, -1));
    let mut reused = stdin().unwrap().unwrap();
    assert_eq!(reused.__llmlang_resource_get() as i32, other);
    drop(peer);
    assert_eq!((flags(first), flags(other)), (-1, 1));
    assert_eq!(seek(&mut reused, Origin::Current(2)).unwrap().unwrap(), 7);
    drop(reused);
    assert_eq!(flags(other), -1);
    assert!(flags(0) >= 0);
}
