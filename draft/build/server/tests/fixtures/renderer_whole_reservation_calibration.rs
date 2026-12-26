// Separate tracing variant only. The two primary observation binaries never call this.
fn trace_exact_append(destination: &Vec<u8>, bytes: &[u8]) {
    assert!(WATCH.load(Relaxed));
    assert_eq!(destination.as_ptr(), HEADER_POINTER.load(Relaxed).cast_const());
    assert_eq!((destination.len(), destination.capacity()), (HEADER, HEADER));
    assert_eq!(bytes, b"    let ");
    event(b"selected append site before growth: captured pointer, 49 bytes, source=8\n");
}
