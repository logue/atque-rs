//! Liquids: the `medi` chunk of a level.
//!
//! This module only reads. A level can mix liquids of any type, whatever its
//! texture set is, so splitting and merging must keep the chunk as it is.

use std::fmt;

use crate::{Error, Result};

/// Size of a liquid in the chunk.
const LIQUID_SIZE: usize = 32;

/// Type of a liquid. The game chooses the texture by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum LiquidType {
    /// Water.
    Water,
    /// Lava.
    Lava,
    /// Alien goo.
    Goo,
    /// Sewage.
    Sewage,
    /// Jjaro goo, added in Marathon Infinity.
    Jjaro,
    /// A number without a known meaning.
    Unknown(i16),
}

impl From<i16> for LiquidType {
    fn from(number: i16) -> Self {
        match number {
            0 => Self::Water,
            1 => Self::Lava,
            2 => Self::Goo,
            3 => Self::Sewage,
            4 => Self::Jjaro,
            _ => Self::Unknown(number),
        }
    }
}

impl fmt::Display for LiquidType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Water => f.write_str("water"),
            Self::Lava => f.write_str("lava"),
            Self::Goo => f.write_str("goo"),
            Self::Sewage => f.write_str("sewage"),
            Self::Jjaro => f.write_str("Jjaro goo"),
            Self::Unknown(number) => write!(f, "unknown type {number}"),
        }
    }
}

/// Reads the types of all liquids in a `medi` chunk.
///
/// # Arguments
///
/// * `chunk` - Data of the chunk.
///
/// # Returns
///
/// The type of each liquid, in the order of the chunk.
///
/// # Errors
///
/// [`Error::Invalid`] if the chunk is not a whole number of liquids.
///
/// # Examples
///
/// ```
/// use atque::media::{LiquidType, liquid_types};
///
/// let mut chunk = [0; 64];
/// chunk[1] = 1;
/// chunk[33] = 2;
/// assert_eq!(liquid_types(&chunk)?, [LiquidType::Lava, LiquidType::Goo]);
/// # Ok::<(), atque::Error>(())
/// ```
pub fn liquid_types(chunk: &[u8]) -> Result<Vec<LiquidType>> {
    let (liquids, rest) = chunk.as_chunks::<LIQUID_SIZE>();
    if !rest.is_empty() {
        return Err(Error::Invalid("size of the medi chunk"));
    }
    Ok(liquids
        .iter()
        .map(|liquid| i16::from_be_bytes([liquid[0], liquid[1]]).into())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types_are_read() {
        let numbers = [0_i16, 1, 2, 3, 4, 5, -1];
        let mut chunk = Vec::new();
        for number in numbers {
            chunk.extend(number.to_be_bytes());
            chunk.extend([0xFF; LIQUID_SIZE - 2]);
        }
        let names: Vec<_> = liquid_types(&chunk)
            .unwrap()
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(
            names.join(", "),
            "water, lava, goo, sewage, Jjaro goo, unknown type 5, unknown type -1"
        );
        assert!(liquid_types(&chunk[1..]).is_err());
        assert_eq!(liquid_types(&[]).unwrap(), []);
    }
}
