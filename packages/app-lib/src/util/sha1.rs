use sha1::Digest;

/// SHA-1 with the processor's SHA instructions where they exist.
#[derive(Clone, Default)]
pub struct Sha1(sha1::Sha1);

impl Sha1 {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }

    pub fn hexdigest(&self) -> String {
        format!("{:x}", self.0.clone().finalize())
    }
}

impl From<&[u8]> for Sha1 {
    fn from(data: &[u8]) -> Self {
        let mut hasher = Self::new();
        hasher.update(data);
        hasher
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_known_vectors() {
        assert_eq!(
            Sha1::from(&b"abc"[..]).hexdigest(),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(
            Sha1::new().hexdigest(),
            "da39a3ee5e6b4b0d3255bfef95601890afd80709"
        );
    }

    #[test]
    fn chunks_give_the_same_hash_as_one_piece() {
        let data = vec![7u8; 1_000_003];
        let mut chunked = Sha1::new();
        for chunk in data.chunks(262_144) {
            chunked.update(chunk);
        }
        assert_eq!(chunked.hexdigest(), Sha1::from(&data[..]).hexdigest());
    }
}
