#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub record_bytes: usize,
    pub namespaces: usize,
}

impl Default for Bounds {
    fn default() -> Self {
        Self {
            record_bytes: 4 * 1024 * 1024,
            namespaces: 256,
        }
    }
}
