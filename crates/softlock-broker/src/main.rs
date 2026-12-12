//! Unlock broker process. Spawned by the Service with `--service-broker` and
//! two inherited pipe handles. The nonce is never passed on the command line.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let code = softlock_broker::run_service_broker();
    std::process::exit(code);
}
