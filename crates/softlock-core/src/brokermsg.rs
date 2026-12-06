//! Private Unlock Broker channel and Windows Hello availability rules.
//!
//! Frames use the same length-prefixed JSON envelope as the rest of Core, but
//! their message kinds are rejected by the public pipe decoder. Only a verdict
//! arriving on the Service's private Broker pipe with a matching single-use
//! [`LaunchNonce`] may unlock.

use serde::{Deserialize, Serialize};
use zeroize::Zeroize;

use crate::hostmsg::NonceBytes;
use crate::ipc::{IPC_VERSION, IpcError, MAX_FRAME, checked_body_len, encode_frame, message_json};
use crate::state::{LaunchNonce, MethodId};

/// Default maximum duration of one credential passthrough window (60 seconds).
pub const PASSTHROUGH_TIMEOUT_MS: u64 = 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HelloAvailability {
    Available,
    NotEnrolled,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BrokerVerdictKind {
    Verified,
    Rejected,
    Cancelled,
    NotEnrolled,
    Unavailable,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum ServiceToBroker {
    VerifyHello { nonce: NonceBytes, reason: String },
}

#[derive(Debug)]
pub enum BrokerToService {
    BrokerVerdict {
        verdict: BrokerVerdictKind,
        availability: HelloAvailability,
        nonce: LaunchNonce,
    },
}

impl BrokerToService {
    pub fn nonce(&self) -> &LaunchNonce {
        match self {
            Self::BrokerVerdict { nonce, .. } => nonce,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
enum BrokerWire {
    BrokerVerdict {
        verdict: BrokerVerdictKind,
        availability: HelloAvailability,
        nonce: NonceBytes,
    },
}

pub fn encode_service_to_broker(id: u64, body: &ServiceToBroker) -> Result<Vec<u8>, IpcError> {
    let mut json = message_json(id, body)?;
    let frame = encode_frame(&json)?;
    json.zeroize();
    Ok(frame)
}

pub fn decode_service_to_broker(bytes: &[u8]) -> Result<ServiceToBroker, IpcError> {
    if bytes.len() < 4 {
        return Err(IpcError::Malformed);
    }
    let length = checked_body_len(bytes)?;
    if bytes.len() != 4 + length || length > MAX_FRAME {
        return Err(IpcError::Malformed);
    }
    let mut json = std::str::from_utf8(&bytes[4..])
        .map_err(|_| IpcError::Malformed)?
        .to_string();
    let mut value: serde_json::Value =
        serde_json::from_str(&json).map_err(|_| IpcError::Malformed)?;
    json.zeroize();
    let Some(version) = value.get("v").and_then(|item| item.as_u64()) else {
        return Err(IpcError::Malformed);
    };
    if version != IPC_VERSION {
        return Err(IpcError::Malformed);
    }
    if let Some(object) = value.as_object_mut() {
        object.remove("v");
        object.remove("id");
    }
    ServiceToBroker::deserialize(&value).map_err(|_| IpcError::Malformed)
}

pub fn broker_verdict_frame(
    id: u64,
    verdict: BrokerVerdictKind,
    availability: HelloAvailability,
    nonce: &LaunchNonce,
) -> Result<Vec<u8>, IpcError> {
    let wire = BrokerWire::BrokerVerdict {
        verdict,
        availability,
        nonce: NonceBytes::from_nonce(nonce),
    };
    let mut json = message_json(id, &wire)?;
    let frame = encode_frame(&json)?;
    json.zeroize();
    Ok(frame)
}

pub fn decode_broker_frame(bytes: &[u8]) -> Result<BrokerToService, IpcError> {
    if bytes.len() < 4 {
        return Err(IpcError::Malformed);
    }
    let length = checked_body_len(bytes)?;
    if bytes.len() != 4 + length || length > MAX_FRAME {
        return Err(IpcError::Malformed);
    }
    let mut json = std::str::from_utf8(&bytes[4..])
        .map_err(|_| IpcError::Malformed)?
        .to_string();
    let mut value: serde_json::Value =
        serde_json::from_str(&json).map_err(|_| IpcError::Malformed)?;
    json.zeroize();
    let Some(version) = value.get("v").and_then(|item| item.as_u64()) else {
        return Err(IpcError::Malformed);
    };
    if version != IPC_VERSION {
        return Err(IpcError::Malformed);
    }
    if let Some(object) = value.as_object_mut() {
        object.remove("v");
        object.remove("id");
    }
    let wire: BrokerWire = BrokerWire::deserialize(&value).map_err(|_| IpcError::Malformed)?;
    match wire {
        BrokerWire::BrokerVerdict {
            verdict,
            availability,
            nonce,
        } => Ok(BrokerToService::BrokerVerdict {
            verdict,
            availability,
            nonce: nonce.to_nonce()?,
        }),
    }
}

/// Computes the ordered list of unlock methods to offer on the lock prompt.
///
/// Windows Hello is hidden whenever its reported availability is
/// [`HelloAvailability::NotEnrolled`] or [`HelloAvailability::Unavailable`].
pub fn offered_unlock_methods(
    configured: &[String],
    hello: HelloAvailability,
    pin_stored: bool,
    password_available: bool,
) -> Vec<MethodId> {
    let mut out = Vec::new();
    for entry in configured {
        let candidate = match entry.as_str() {
            "windows_hello" if hello == HelloAvailability::Available => {
                Some(MethodId::windows_hello())
            }
            "account_password" | "os_password" if password_available => {
                Some(MethodId::os_password())
            }
            "softlock_pin" if pin_stored => Some(MethodId::softlock_pin()),
            _ => None,
        };
        if let Some(method) = candidate
            && !out.contains(&method)
        {
            out.push(method);
        }
    }
    out
}
