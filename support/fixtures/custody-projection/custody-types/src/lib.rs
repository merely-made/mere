#[cfg(feature = "forbidden-api")]
pub use castellan_client::custody_client::CustodyClient;
pub use castellan_client::custody::{CustodyAnswer, CustodyCall};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_round_trips_without_native_connection_features() {
        let answer = CustodyAnswer::Released {
            master: [17; 32],
            keys: vec![],
        };
        let wire = serde_json::to_vec(&answer).unwrap();
        assert_eq!(
            serde_json::from_slice::<CustodyAnswer>(&wire).unwrap(),
            answer
        );
    }
}
