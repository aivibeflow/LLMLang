mod __llmlang_region {
    use std::sync::Mutex;

    pub struct Region<T, const HI: u128, const LO: u128> {
        published: Mutex<Publication<T>>,
        valid_update: fn(&T, &T) -> bool,
    }

    struct Publication<T> {
        value: T,
        editing: bool,
    }

    // Only the active writer can carry a candidate to publication.
    struct Edit<'a, T> {
        published: &'a Mutex<Publication<T>>,
        accepted: Option<T>,
    }

    impl<T> Drop for Edit<'_, T> {
        fn drop(&mut self) {
            let mut published = self.published.lock().expect("managed publication lock");
            if let Some(candidate) = self.accepted.take() {
                published.value = candidate;
            }
            published.editing = false;
        }
    }

    pub fn admit<T, const HI: u128, const LO: u128>(
        candidate: T,
        valid: impl FnOnce(&T) -> bool,
        valid_update: fn(&T, &T) -> bool,
    ) -> Option<Region<T, HI, LO>> {
        valid(&candidate).then_some(Region {
            published: Mutex::new(Publication {
                value: candidate,
                editing: false,
            }),
            valid_update,
        })
    }

    pub fn read<T: Copy, R, const HI: u128, const LO: u128>(
        region: &Region<T, HI, LO>,
        view: impl FnOnce(&T) -> R,
    ) -> R {
        let version = region.published.lock().expect("managed publication lock").value;
        view(&version)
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

    pub fn update<T: Copy, const HI: u128, const LO: u128>(
        region: &Region<T, HI, LO>,
        input: i64,
        edit: impl FnOnce(&mut T, i64) -> Option<bool>,
    ) -> bool {
        let before = {
            let mut published = region.published.lock().expect("managed publication lock");
            if published.editing {
                return false;
            }
            published.editing = true;
            published.value
        };
        let mut lease = Edit {
            published: &region.published,
            accepted: None,
        };
        let mut candidate = before;
        if edit(&mut candidate, input) != Some(true) || !(region.valid_update)(&before, &candidate) {
            return false;
        }
        lease.accepted = Some(candidate);
        true
    }
}

#[cfg(test)]
mod synchronized_region_tests {
    use super::__llmlang_region::{admit, read, update};
    use std::{sync::Barrier, thread};

    #[test]
    fn readers_keep_the_old_snapshot_during_staging_and_after_refusal() {
        for accept in [false, true] {
            let previous = (9, 4, 0);
            let region = admit::<_, 0, 0>(previous, |_| true, |_, candidate| *candidate == (6, 7, 1)).unwrap();
            let staging = Barrier::new(2);
            let resume = Barrier::new(2);
            let reading = Barrier::new(2);
            let finish_reading = Barrier::new(2);

            thread::scope(|scope| {
                let writer = scope.spawn(|| update(&region, 3, |draft, amount| {
                    draft.0 -= amount;
                    draft.1 += amount;
                    staging.wait();
                    resume.wait();
                    draft.2 = if accept { 1 } else { -1 };
                    Some(true)
                }));

                staging.wait();
                let reader = scope.spawn(|| {
                    read(&region, |snapshot| {
                        let source = snapshot.0;
                        reading.wait();
                        finish_reading.wait();
                        (source, snapshot.1, snapshot.2)
                    })
                });
                reading.wait();
                assert!(!update(&region, 1, |_, _| panic!("overlapping edit ran")));
                resume.wait();
                assert_eq!(writer.join().unwrap(), accept);
                finish_reading.wait();
                assert_eq!(reader.join().unwrap(), previous);
            });

            let expected = if accept { (6, 7, 1) } else { previous };
            assert_eq!(read(&region, |snapshot| *snapshot), expected);
            if !accept {
                assert!(update(&region, 3, |draft, amount| {
                    draft.0 -= amount;
                    draft.1 += amount;
                    draft.2 = 1;
                    Some(true)
                }));
                assert_eq!(read(&region, |snapshot| *snapshot), (6, 7, 1));
            }
        }
    }
}
