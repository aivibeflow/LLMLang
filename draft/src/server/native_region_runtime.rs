mod __llmlang_region {
    pub struct Region<T>(T);

    pub fn admit<T>(candidate: T, valid: impl FnOnce(&T) -> bool) -> Option<Region<T>> {
        valid(&candidate).then_some(Region(candidate))
    }

    pub fn read<T, R>(region: &Region<T>, view: impl FnOnce(&T) -> R) -> R {
        view(&region.0)
    }
}
