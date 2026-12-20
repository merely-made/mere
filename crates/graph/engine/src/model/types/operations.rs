use super::*;

impl AssertionBasis {
    pub fn same_reason_as(&self, other: &Self) -> bool {
        if self.method.as_ref().map(|method| method.iri.as_str())
            != other.method.as_ref().map(|method| method.iri.as_str())
        {
            return false;
        }
        let mut left = self.evidence.iter().map(String::as_str).collect::<Vec<_>>();
        let mut right = other
            .evidence
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>();
        left.sort_unstable();
        right.sort_unstable();
        left.dedup();
        right.dedup();
        left == right
    }

    pub fn is_empty(&self) -> bool {
        self.note.is_none() && self.method.is_none() && self.evidence.is_empty()
    }
}

impl ClassificationStatus {
    pub fn is_affirmative(&self) -> bool {
        matches!(self, Self::Accepted | Self::Verified | Self::Imported)
    }
}
