use eidetic::Hash;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::personal_sync::{PersonalGraphEvent, SyntheticAddressRule};
use crate::transfer::{TransferEndpointV1, TransferOperation};

pub const TRANSFER_OFFER_FACET: &str = "graphshell.transfer-offer/v1";
pub const TRANSFER_ADDRESS_PREFIX: &str = "mere://transfer/";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransferOfferV1 {
    pub schema: String,
    pub transfer_id: Uuid,
    pub operation: TransferOperation,
    pub source: TransferEndpointV1,
    pub destination: TransferEndpointV1,
    pub pairing_id: String,
    pub manifest_blob: Hash,
    pub manifest_byte_len: u64,
    pub nodes: u64,
    pub relations: u64,
    pub blobs: u64,
    pub blob_bytes: u64,
    pub offered_at_ms: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum OfferError {
    #[error("transfer endpoint has no usable device segment: {0}")]
    DeviceSegment(String),
    #[error("transfer manifest selection could not be read: {0}")]
    Selection(String),
}

pub fn transfer_offer_rule() -> SyntheticAddressRule {
    SyntheticAddressRule {
        prefix: TRANSFER_ADDRESS_PREFIX.to_string(),
        facet: TRANSFER_OFFER_FACET.to_string(),
        device_scoped: true,
    }
}

pub fn device_segment(device: &str) -> Option<&str> {
    let key = device.rsplit('/').next()?.trim();
    (!key.is_empty() && !key.contains(char::is_whitespace)).then_some(key)
}

pub fn offer_address(
    source_device: &str,
    destination_device: &str,
    transfer_id: Uuid,
) -> Result<String, OfferError> {
    let source = device_segment(source_device)
        .ok_or_else(|| OfferError::DeviceSegment(source_device.to_string()))?;
    let destination = device_segment(destination_device)
        .ok_or_else(|| OfferError::DeviceSegment(destination_device.to_string()))?;
    Ok(format!(
        "{TRANSFER_ADDRESS_PREFIX}{destination}/{source}/{transfer_id}"
    ))
}

pub fn offer_events(offer: &TransferOfferV1) -> Result<Vec<PersonalGraphEvent>, OfferError> {
    let address = offer_address(
        &offer.source.device,
        &offer.destination.device,
        offer.transfer_id,
    )?;
    let from = device_segment(&offer.source.device)
        .ok_or_else(|| OfferError::DeviceSegment(offer.source.device.clone()))?;
    Ok(vec![
        PersonalGraphEvent::AddNode {
            id: offer.transfer_id,
            address,
            title: format!("Transfer from {}", short(from)),
        },
        PersonalGraphEvent::SetFacet {
            node: offer.transfer_id,
            facet: TRANSFER_OFFER_FACET.to_string(),
            value: serde_json::to_value(offer).expect("a transfer offer always serializes"),
        },
    ])
}

pub fn withdraw_events(transfer_id: Uuid) -> Vec<PersonalGraphEvent> {
    vec![PersonalGraphEvent::RemoveNode { id: transfer_id }]
}

fn short(device: &str) -> &str {
    let cut = device
        .char_indices()
        .nth(8)
        .map_or(device.len(), |(index, _)| index);
    &device[..cut]
}

#[cfg(test)]
mod tests {
    use super::*;
    use eidetic::PrivacyClass;

    const OFFER: Uuid = Uuid::from_u128(0x0ffe);

    fn endpoint(device: &str) -> TransferEndpointV1 {
        TransferEndpointV1 {
            graph: "graphshell://graph/personal".to_string(),
            persona: "personae://persona/alice".to_string(),
            device: format!("personae://device/{device}"),
        }
    }

    fn offer() -> TransferOfferV1 {
        TransferOfferV1 {
            schema: TRANSFER_OFFER_FACET.to_string(),
            transfer_id: OFFER,
            operation: TransferOperation::Copy,
            source: endpoint("laptop"),
            destination: endpoint("phone"),
            pairing_id: "pairing-1".to_string(),
            manifest_blob: Hash::of(b"manifest"),
            manifest_byte_len: 4096,
            nodes: 2,
            relations: 1,
            blobs: 1,
            blob_bytes: 90_000,
            offered_at_ms: 1_700_000_000_000,
        }
    }

    #[test]
    fn an_offer_address_names_destination_then_source() {
        let address =
            offer_address("personae://device/laptop", "personae://device/phone", OFFER).unwrap();
        assert_eq!(address, format!("mere://transfer/phone/laptop/{OFFER}"));
        assert!(address.starts_with(TRANSFER_ADDRESS_PREFIX));
    }

    #[test]
    fn a_device_with_no_usable_segment_is_refused_rather_than_addressed_to_everyone() {
        for device in ["personae://device/", "personae://device/two words", "  "] {
            assert!(
                offer_address(device, "personae://device/phone", OFFER).is_err(),
                "{device} should not yield an offer address"
            );
        }
    }

    #[test]
    fn privacy_class_is_not_carried_by_an_offer() {
        let json = serde_json::to_string(&offer()).unwrap();
        assert!(!json.contains("privacy"));
        assert!(
            !json
                .to_lowercase()
                .contains(&format!("{:?}", PrivacyClass::LocalOnly).to_lowercase())
        );
    }
}
