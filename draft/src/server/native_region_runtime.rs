mod __llmlang_region {
    pub struct Region<T> {
        published: T,
        valid_update: fn(&T, &T) -> bool,
    }

    pub fn admit<T>(
        candidate: T,
        valid: impl FnOnce(&T) -> bool,
        valid_update: fn(&T, &T) -> bool,
    ) -> Option<Region<T>> {
        valid(&candidate).then_some(Region {
            published: candidate,
            valid_update,
        })
    }

    pub fn read<T, R>(region: &Region<T>, view: impl FnOnce(&T) -> R) -> R {
        view(&region.published)
    }

    pub fn update<T: Copy>(
        region: &mut Region<T>,
        input: i64,
        edit: impl FnOnce(&mut T, i64) -> bool,
    ) -> bool {
        let mut candidate = region.published;
        if !edit(&mut candidate, input) || !(region.valid_update)(&region.published, &candidate) {
            return false;
        }
        region.published = candidate;
        true
    }
}
