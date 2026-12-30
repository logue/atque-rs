use std::fmt;

/// Four-character type of a chunk or a resource.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Tag(pub [u8; 4]);

impl Tag {
    /// Map info. A directory entry without it is not a level.
    pub const MAP_INFO: Self = Self(*b"Minf");
    /// Liquids.
    pub const MEDIA: Self = Self(*b"medi");
    /// Terminals.
    pub const TERMINAL: Self = Self(*b"term");
}

impl fmt::Debug for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "'{}'", self.0.escape_ascii())
    }
}
