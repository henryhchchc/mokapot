use derive_more::Display;

use super::NumericalId;

/// The identity of a basic block within one Moka IR method.
///
/// Identities are opaque and may be sparse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Display)]
#[repr(transparent)]
#[display("b{_0}")]
pub struct BlockId(u32);

impl NumericalId for BlockId {
    fn from_raw(value: u32) -> Self {
        Self(value)
    }
}

/// The identity of a scalar value within one Moka IR method.
#[derive(Debug, PartialEq, Eq, Hash, Clone, Copy, Display)]
#[cfg_attr(test, derive(proptest_derive::Arbitrary))]
#[repr(transparent)]
#[display("%{_0}")]
pub struct ValueId(u32);

impl NumericalId for ValueId {
    fn from_raw(value: u32) -> Self {
        Self(value)
    }
}
