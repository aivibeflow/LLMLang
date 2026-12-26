fn main() {
    use llmlang_native::__copy_symbol as pair;
    for left in [&[][..], b"directory", &[0, 255], &FIRST_OUTPUT] {
        for right in [&[][..], b"/bindings.dump", &[255, 0], &FIRST_OUTPUT, left] {
            let capacity = left.len() + right.len();
            MODE.store(2, Relaxed);
            let output = pair(left, right, ERROR).unwrap().unwrap();
            MODE.store(0, Relaxed);
            assert_eq!(&output[..left.len()], left);
            assert_eq!(&output[left.len()..], right);
            assert!(output.capacity() >= capacity);
            assert_eq!(ALLOCATIONS.swap(0, Relaxed), usize::from(capacity != 0));
            assert_eq!(RELEASES.load(Relaxed), 0);
            MODE.store(2, Relaxed);
            drop(output);
            MODE.store(0, Relaxed);
            assert_eq!(RELEASES.swap(0, Relaxed), usize::from(capacity != 0));
        }
    }
    for error in [0, 1, ERROR, 255] {
        MODE.store(1, Relaxed);
        let denied = pair(&FIRST_OUTPUT, &FIRST_OUTPUT, error);
        MODE.store(0, Relaxed);
        assert!(matches!(denied, Ok(Err(status)) if status == error));
        assert_eq!(DENIED.swap(0, Relaxed), 1);
        assert_eq!(ALLOCATIONS.swap(0, Relaxed), 1);
        assert_eq!(RELEASES.swap(0, Relaxed), 0);
        assert_eq!(
            pair(b"retry", b"/suffix", error).unwrap().unwrap(),
            b"retry/suffix"
        );
    }
}
