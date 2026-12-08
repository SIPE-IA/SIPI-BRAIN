#![cfg(windows)]

use sipibrain::windows_vault::{TARGET_PREFIX, VaultWrite, from_environment};
use windows_sys::Win32::Security::Credentials::{CRED_TYPE_GENERIC, CredDeleteW};

struct SyntheticFixture {
    target: String,
    written: bool,
}

impl SyntheticFixture {
    fn remove(&mut self) -> bool {
        if !self.written {
            return true;
        }
        let name: Vec<_> = TARGET_PREFIX
            .encode_utf16()
            .chain(self.target.encode_utf16())
            .chain([0])
            .collect();
        // This is the exact generated target owned by this test only.
        let removed = unsafe { CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0) } != 0;
        self.written = !removed;
        removed
    }
}

impl Drop for SyntheticFixture {
    fn drop(&mut self) {
        let _ = self.remove();
    }
}

#[test]
#[ignore = "requires explicit opt-in to write one fictitious Windows credential"]
fn fictitious_credential_persists_after_reopening_the_adapter_and_is_cleaned_up() {
    let mut fixture = SyntheticFixture {
        target: uuid::Uuid::new_v4().to_string(),
        written: false,
    };
    let value = "SIPI-SYNTHETIC-WINDOWS-FIXTURE-ONLY";
    let vault = from_environment().expect("Windows vault must be explicitly enabled");
    assert_eq!(
        vault.exists(&fixture.target),
        Some(false),
        "fresh fixture not available"
    );
    let created = vault.create(&fixture.target, value);
    fixture.written = created != VaultWrite::NotWritten;
    assert_eq!(created, VaultWrite::Written);
    assert_eq!(
        vault.create(&fixture.target, "SIPI-SYNTHETIC-SECOND-VALUE"),
        VaultWrite::NotWritten
    );
    drop(vault);
    let reopened = from_environment().expect("Windows vault must remain enabled");
    assert_eq!(reopened.exists(&fixture.target), Some(true));
    assert!(fixture.remove(), "cannot remove exact synthetic fixture");
    assert_eq!(reopened.exists(&fixture.target), Some(false));
}
