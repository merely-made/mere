//! Machine joining D19, D23, D32 and D38. The writer comes from the verified
//! operation. It is not a field the sender can fill in for another machine.
use insigne::delegation::SignedDelegationCertificate;
use serde::{Deserialize, Serialize};
use stickleback::Reject;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadingMessage {
    pub writer: [u8; 32],
    pub mail: ReadingMail,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReadingMail {
    Request {
        nonce: [u8; 32],
        signer: [u8; 32],
        endpoint: [u8; 32],
    },
    /// Reserved by the main machine before asking, even if the answer will be no.
    Seen { writer: [u8; 32], nonce: [u8; 32] },
    Grant {
        signed: Box<SignedDelegationCertificate>,
    },
}

impl ReadingMail {
    pub(super) fn validate(&self) -> Result<(), Reject> {
        let valid = match self {
            Self::Request {
                nonce,
                signer,
                endpoint,
            } => {
                [nonce, signer, endpoint]
                    .into_iter()
                    .all(|key| key != &[0; 32])
                    && signer != endpoint
            },
            Self::Seen { writer, nonce } => writer != &[0; 32] && nonce != &[0; 32],
            Self::Grant { signed } => {
                signed.certificate.expires_at_ms.is_some() && signed.check().is_ok()
            },
        };
        valid
            .then_some(())
            .ok_or_else(|| Reject::new("friend-reading", "invalid friend-reading message"))
    }

    pub(super) fn id(&self) -> String {
        match self {
            Self::Request { nonce, .. } => format!("request/{}", hex::encode(nonce)),
            Self::Seen { nonce, writer } => {
                format!("seen/{}/{}", hex::encode(writer), hex::encode(nonce))
            },
            Self::Grant { signed } => format!("grant/{}", hex::encode(signed.certificate.id().0)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::personal_sync::{PersonalEncryption, PersonalGraphEvent, listed_fixtures::*};
    use crate::test_surface::StatementFold;
    use std::sync::Arc;

    #[tokio::test]
    async fn the_request_names_its_actual_writer_and_the_receipt_survives_replay() {
        let devices = persona(1, CREATED, &[DEVICE_A, DEVICE_B]);
        let (mut a, mut b) = (replica(&devices[0]), replica(&devices[1]));
        let ring = keyring();
        a.set_keyring(Arc::clone(&ring));
        b.set_keyring(ring);
        let present = a
            .present(&*devices[0].persona_document, &*devices[0].device_document)
            .await
            .unwrap()
            .unwrap();
        b.accept(&present).await.unwrap();
        let other = b
            .present(&*devices[1].persona_document, &*devices[1].device_document)
            .await
            .unwrap()
            .unwrap();
        a.accept(&other).await.unwrap();
        let request = ReadingMail::Request {
            nonce: [1; 32],
            signer: [2; 32],
            endpoint: [3; 32],
        };
        let body = |mail| PersonalGraphEvent::FriendReading { mail };
        let op = b.author(vec![body(request.clone())]).await.unwrap();
        assert_eq!(op.header.extensions.encryption, PersonalEncryption::GroupV1);
        a.accept(&op).await.unwrap();
        let writer = *op.header.verifying_key.as_bytes();
        let seen = ReadingMail::Seen {
            writer,
            nonce: [1; 32],
        };
        let answer = a.author(vec![body(seen.clone())]).await.unwrap();
        b.accept(&answer).await.unwrap();
        let messages = b
            .projection_with(&StatementFold)
            .await
            .unwrap()
            .reading_messages;
        assert_eq!(
            messages,
            [
                ReadingMessage {
                    writer,
                    mail: request
                },
                ReadingMessage {
                    writer: *answer.header.verifying_key.as_bytes(),
                    mail: seen
                },
            ]
        );
        assert!(
            ReadingMail::Seen {
                writer,
                nonce: [0; 32]
            }
            .validate()
            .is_err()
        );
    }
}
