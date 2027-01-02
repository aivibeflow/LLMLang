//! Compare an explicit fixed output requirement with checked LP64 array geometry.
//! This calculation assumes that the caller has separately established the
//! exclusive whole-array loan and does not infer any provider effects.

const OBJECT_LIMIT: u64 = i64::MAX as u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct OutputRequirement {
    pub minimum_writable_bytes: u64,
    pub required_alignment_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ArrayGeometry {
    pub capacity_bytes: u64,
    pub natural_alignment_bytes: u64,
}

impl OutputRequirement {
    /// Check natural layout of an LP64 array of an unsigned 8/16/32/64-bit scalar.
    pub(super) fn check_unsigned_array(
        self,
        element_bytes: u64,
        count: u64,
    ) -> Result<ArrayGeometry, &'static str> {
        if !(1..=OBJECT_LIMIT).contains(&self.minimum_writable_bytes)
            || !self.required_alignment_bytes.is_power_of_two()
            || self.required_alignment_bytes > OBJECT_LIMIT
        {
            return Err("invalid fixed ABI output requirement");
        }
        if !matches!(element_bytes, 1 | 2 | 4 | 8) {
            return Err("unsupported fixed ABI unsigned element layout");
        }
        let capacity_bytes = count
            .checked_mul(element_bytes)
            .filter(|size| (self.minimum_writable_bytes..=OBJECT_LIMIT).contains(size))
            .ok_or("fixed ABI output has insufficient or unrepresentable capacity")?;
        if element_bytes % self.required_alignment_bytes != 0 {
            return Err("fixed ABI output has insufficient natural alignment");
        }
        Ok(ArrayGeometry {
            capacity_bytes,
            natural_alignment_bytes: element_bytes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_output_requirement_checks_capacity_and_alignment_independently() {
        let metadata = OutputRequirement {
            minimum_writable_bytes: 144,
            required_alignment_bytes: 8,
        };
        assert_eq!(
            metadata.check_unsigned_array(8, 18),
            Ok(ArrayGeometry {
                capacity_bytes: 144,
                natural_alignment_bytes: 8,
            })
        );
        assert_eq!(
            metadata.check_unsigned_array(8, 19).unwrap().capacity_bytes,
            152
        );
        assert!(metadata.check_unsigned_array(8, 17).is_err());
        assert!(metadata.check_unsigned_array(4, 36).is_err());

        let other = OutputRequirement {
            minimum_writable_bytes: 3,
            required_alignment_bytes: 2,
        };
        assert_eq!(other.check_unsigned_array(2, 2).unwrap().capacity_bytes, 4);
        assert!(other.check_unsigned_array(1, 4).is_err());
        assert!(other.check_unsigned_array(2, 1).is_err());
    }

    #[test]
    fn malformed_requirements_and_unrepresentable_layouts_refuse() {
        for (minimum_writable_bytes, required_alignment_bytes) in [
            (0, 1),
            (1, 0),
            (1, 3),
            (OBJECT_LIMIT + 1, 1),
            (1, OBJECT_LIMIT + 1),
        ] {
            let requirement = OutputRequirement {
                minimum_writable_bytes,
                required_alignment_bytes,
            };
            assert!(requirement.check_unsigned_array(1, 1).is_err());
        }
        let requirement = OutputRequirement {
            minimum_writable_bytes: 1,
            required_alignment_bytes: 1,
        };
        for (element_bytes, count) in [(1, 0), (8, OBJECT_LIMIT), (1, OBJECT_LIMIT + 1), (16, 1)] {
            assert!(requirement
                .check_unsigned_array(element_bytes, count)
                .is_err());
        }
        assert!(requirement.check_unsigned_array(1, OBJECT_LIMIT).is_ok());
    }
}
