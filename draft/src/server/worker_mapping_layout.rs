// Private layout shared by the worker runtime and the compiler admission test.
mod worker_mapping_layout {
    pub(super) const PAGE: usize = 4096;
    pub(super) const STACK_LEN: usize = 64 * 1024;
    pub(super) const MAPPING_LEN: usize = STACK_LEN + PAGE;
    pub(super) const TID_OFFSET: usize = 16;

    pub(super) fn fits_control_page(size: usize, alignment: usize) -> bool {
        size >= TID_OFFSET + 4 && size <= PAGE
            && alignment >= 8 && alignment.is_power_of_two() && alignment <= PAGE
    }

    pub(super) fn valid_mapping_range(base: usize) -> bool {
        base != 0 && base % PAGE == 0 && base.checked_add(MAPPING_LEN).is_some()
    }
}
