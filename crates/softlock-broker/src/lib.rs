//! Unlock broker.
//!
//! Spawned on demand by the Service as the interactive console user with a
//! private inherited pipe. Reads `ServiceToBroker::VerifyHello`, invokes the
//! OS consent verifier (Windows Hello on Windows), writes a single
//! `BrokerToService::BrokerVerdict` frame carrying the single-use nonce, wipes
//! the nonce from memory, and exits.

use std::io::{Read, Write};

use softlock_core::{
    BrokerVerdictKind, HelloAvailability, ServiceToBroker, broker_verdict_frame,
    decode_service_to_broker, read_prefixed_frame, write_prefixed_frame,
};
use zeroize::Zeroize;

#[cfg(windows)]
mod win;

/// Result of one OS consent check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConsentOutcome {
    pub verdict: BrokerVerdictKind,
    pub availability: HelloAvailability,
}

/// Abstract verifier so Seam 1 / Seam 2 tests can exercise the exact Broker
/// pipe protocol without a live Windows Hello sensor.
pub trait ConsentVerifier {
    fn verify(&self, reason: &str) -> ConsentOutcome;
}

/// Runs one Broker request/response exchange on an inherited private pipe.
pub fn run_broker_io(
    reader: &mut impl Read,
    writer: &mut impl Write,
    verifier: &impl ConsentVerifier,
) -> Result<ConsentOutcome, &'static str> {
    let mut frame = read_prefixed_frame(reader).map_err(|_| "read broker request")?;
    let request = decode_service_to_broker(&frame).map_err(|_| "decode broker request")?;
    frame.zeroize();

    let ServiceToBroker::VerifyHello { nonce, reason } = request;
    let launch_nonce = nonce.to_nonce().map_err(|_| "invalid broker nonce")?;
    let outcome = verifier.verify(&reason);
    let mut reply = broker_verdict_frame(1, outcome.verdict, outcome.availability, &launch_nonce)
        .map_err(|_| "encode broker verdict")?;
    let write_res = write_prefixed_frame(writer, &reply);
    reply.zeroize();
    write_res.map_err(|_| "write broker verdict")?;
    Ok(outcome)
}

#[cfg(windows)]
pub fn run_service_broker() -> i32 {
    win::run_service_broker()
}

#[cfg(not(windows))]
pub fn run_service_broker() -> i32 {
    eprintln!("the unlock broker runs on Windows");
    0
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use softlock_core::{
        BrokerToService, BrokerVerdictKind, HelloAvailability, LaunchNonce, NonceBytes,
        ServiceToBroker, decode_broker_frame, encode_service_to_broker,
    };

    use super::{ConsentOutcome, ConsentVerifier, run_broker_io};

    struct StubVerifier(ConsentOutcome);

    impl ConsentVerifier for StubVerifier {
        fn verify(&self, _reason: &str) -> ConsentOutcome {
            self.0
        }
    }

    #[test]
    fn broker_io_round_trips_verified_and_not_enrolled_verdicts() {
        for (verdict, availability) in [
            (BrokerVerdictKind::Verified, HelloAvailability::Available),
            (
                BrokerVerdictKind::NotEnrolled,
                HelloAvailability::NotEnrolled,
            ),
            (BrokerVerdictKind::Cancelled, HelloAvailability::Available),
        ] {
            let nonce = LaunchNonce::generate().expect("nonce");
            let request = encode_service_to_broker(
                1,
                &ServiceToBroker::VerifyHello {
                    nonce: NonceBytes::from_nonce(&nonce),
                    reason: "Unlock computer".to_string(),
                },
            )
            .expect("encode request");
            let mut reader = Cursor::new(request);
            let mut writer = Vec::new();
            let verifier = StubVerifier(ConsentOutcome {
                verdict,
                availability,
            });
            let outcome = run_broker_io(&mut reader, &mut writer, &verifier).expect("broker io");
            assert_eq!(outcome.verdict, verdict);
            assert_eq!(outcome.availability, availability);

            let decoded = decode_broker_frame(&writer).expect("decode reply");
            match decoded {
                BrokerToService::BrokerVerdict {
                    verdict: got_v,
                    availability: got_a,
                    nonce: got_n,
                } => {
                    assert_eq!(got_v, verdict);
                    assert_eq!(got_a, availability);
                    assert!(got_n.eq_ct(&nonce));
                }
            }
        }
    }
}
