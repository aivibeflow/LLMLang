pub struct LlmlangAtomicComparison<T> {
    pub observed: T,
    pub success: bool,
}

fn llmlang_atomic_comparison<T>(result: Result<T, T>) -> LlmlangAtomicComparison<T> {
    match result {
        Ok(observed) => LlmlangAtomicComparison {
            observed,
            success: true,
        },
        Err(observed) => LlmlangAtomicComparison {
            observed,
            success: false,
        },
    }
}
