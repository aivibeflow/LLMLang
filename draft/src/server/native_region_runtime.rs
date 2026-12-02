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

    pub trait CheckedInteger: Sized {
        fn add(self, right: Self) -> Option<Self>;
        fn sub(self, right: Self) -> Option<Self>;
    }

    pub trait SignedCheckedInteger: CheckedInteger {
        fn neg(self) -> Option<Self>;
    }

    macro_rules! checked_arithmetic {
        ($($integer:ty),+) => {$(
            impl CheckedInteger for $integer {
                fn add(self, right: Self) -> Option<Self> { self.checked_add(right) }
                fn sub(self, right: Self) -> Option<Self> { self.checked_sub(right) }
            }
        )+};
    }

    macro_rules! checked_signed_arithmetic {
        ($($integer:ty),+) => {$(
            impl SignedCheckedInteger for $integer {
                fn neg(self) -> Option<Self> { self.checked_neg() }
            }
        )+};
    }

    checked_arithmetic!(i8, i16, i32, i64, u8, u16, u32, u64);
    checked_signed_arithmetic!(i8, i16, i32, i64);

    pub fn checked_add<T: CheckedInteger>(left: T, right: T) -> Option<T> {
        left.add(right)
    }

    pub fn checked_sub<T: CheckedInteger>(left: T, right: T) -> Option<T> {
        left.sub(right)
    }

    pub fn checked_neg<T: SignedCheckedInteger>(value: T) -> Option<T> {
        value.neg()
    }

    pub fn update<T: Copy>(
        region: &mut Region<T>,
        input: i64,
        edit: impl FnOnce(&mut T, i64) -> Option<bool>,
    ) -> bool {
        let mut candidate = region.published;
        if edit(&mut candidate, input) != Some(true) || !(region.valid_update)(&region.published, &candidate) {
            return false;
        }
        region.published = candidate;
        true
    }
}
