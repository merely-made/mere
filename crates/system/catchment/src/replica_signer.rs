use insigne::DerivedKeyAttestation;

pub trait DomainSigner {
    fn attest(&self, salt: &[u8]) -> Result<DerivedKeyAttestation, String>;
    fn sign_message(&self, salt: &[u8], message: &[u8]) -> Result<[u8; 64], String>;
}

#[cfg(test)]
impl DomainSigner for identity::InMemoryProvider {
    fn attest(&self, salt: &[u8]) -> Result<DerivedKeyAttestation, String> {
        identity::IdentityProvider::attest_derived_key(self, salt).map_err(|e| e.to_string())
    }
    fn sign_message(&self, salt: &[u8], message: &[u8]) -> Result<[u8; 64], String> {
        Ok(identity::IdentityProvider::derive_keypair(self, salt)
            .map_err(|e| e.to_string())?
            .sign(message)
            .to_bytes())
    }
}
