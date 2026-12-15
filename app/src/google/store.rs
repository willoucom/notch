//! Kept sign-ins of the Google components: the shared credential store, under
//! each component's `Service::prefix`. In fixed-data mode (spec SKL), the
//! fixed accounts, and nothing is read from or written to the Credential Manager.

use crate::credentials;
use crate::fixed_data;

pub fn save(prefix: &str, address: &str, refresh_token: &str) -> windows::core::Result<usize> {
    if fixed_data::active().is_some() {
        return Ok(0);
    }
    credentials::save(prefix, address, refresh_token)
}

pub fn load_all(prefix: &str) -> Vec<(String, String)> {
    fixed_data::kept_sign_ins(prefix).unwrap_or_else(|| credentials::load_all(prefix))
}

pub fn delete(prefix: &str, address: &str) {
    if fixed_data::active().is_none() {
        credentials::delete(prefix, address);
    }
}

pub fn delete_all(prefix: &str) {
    if fixed_data::active().is_none() {
        credentials::delete_all(prefix);
    }
}
