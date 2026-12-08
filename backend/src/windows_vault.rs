/// Outcome of a single call. Indeterminate calls must not be repeated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VaultWrite {
    Written,
    NotWritten,
    Indeterminate,
}

pub trait SecretVault: Send + Sync {
    fn create(&self, target: &str, value: &str) -> VaultWrite;
    fn exists(&self, target: &str) -> Option<bool>;
}
use std::sync::Arc;

pub const MAX_SECRET_BYTES: usize = 2_560;
pub const TARGET_PREFIX: &str = "SIPECOM:SIPI-brain:local:";

pub fn from_environment() -> Option<Arc<dyn SecretVault>> {
    #[cfg(windows)]
    if std::env::var("SIPIBRAIN_ENABLE_WINDOWS_VAULT").as_deref() == Ok("1") {
        return Some(Arc::new(WindowsVault));
    }
    None
}

#[cfg(windows)]
pub struct WindowsVault;

#[cfg(windows)]
mod native {
    use super::{MAX_SECRET_BYTES, SecretVault, TARGET_PREFIX, VaultWrite, WindowsVault};
    use std::{io, ptr, ptr::NonNull};
    use windows_sys::Win32::Security::Credentials::{
        CRED_MAX_CREDENTIAL_BLOB_SIZE, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW,
        CredFree, CredReadW, CredWriteW,
    };

    const _: () = assert!(MAX_SECRET_BYTES == CRED_MAX_CREDENTIAL_BLOB_SIZE as usize);
    const ERROR_NOT_FOUND: i32 = 1168;

    fn target_name(target: &str) -> Option<Vec<u16>> {
        let id = uuid::Uuid::parse_str(target).ok()?;
        if id.get_version() != Some(uuid::Version::Random) || id.to_string() != target {
            return None;
        }
        Some(
            TARGET_PREFIX
                .encode_utf16()
                .chain(target.encode_utf16())
                .chain([0])
                .collect(),
        )
    }

    struct Credential(NonNull<CREDENTIALW>);

    impl Drop for Credential {
        fn drop(&mut self) {
            // CredReadW returns exactly one allocation. Its interior pointers
            // are not owned or freed independently.
            unsafe { CredFree(self.0.as_ptr().cast()) }
        }
    }

    fn probe(name: &[u16]) -> Option<bool> {
        let mut returned = ptr::null_mut();
        // name is a validated, terminated buffer and returned is writable.
        if unsafe { CredReadW(name.as_ptr(), CRED_TYPE_GENERIC, 0, &mut returned) } == 0 {
            return (io::Error::last_os_error().raw_os_error() == Some(ERROR_NOT_FOUND))
                .then_some(false);
        }
        let item = Credential(NonNull::new(returned)?);
        // The owning wrapper keeps the allocation alive; inspect metadata only.
        let metadata = unsafe { item.0.as_ref() };
        (metadata.Type == CRED_TYPE_GENERIC
            && metadata.Persist == CRED_PERSIST_LOCAL_MACHINE
            && (1..=CRED_MAX_CREDENTIAL_BLOB_SIZE).contains(&metadata.CredentialBlobSize)
            && !metadata.CredentialBlob.is_null())
        .then_some(true)
    }

    impl SecretVault for WindowsVault {
        fn create(&self, target: &str, value: &str) -> VaultWrite {
            let Some(mut name) = target_name(target) else {
                return VaultWrite::NotWritten;
            };
            if !(1..=MAX_SECRET_BYTES).contains(&value.len()) || probe(&name) != Some(false) {
                return VaultWrite::NotWritten;
            }
            let request = CREDENTIALW {
                Type: CRED_TYPE_GENERIC,
                TargetName: name.as_mut_ptr(),
                CredentialBlobSize: value.len() as u32,
                CredentialBlob: value.as_ptr().cast_mut(),
                Persist: CRED_PERSIST_LOCAL_MACHINE,
                ..Default::default()
            };
            // CredWriteW uses the request and its borrowed buffers as input and
            // does not retain ownership. The value is never fed to an error.
            if unsafe { CredWriteW(&request, 0) } == 0 {
                VaultWrite::Indeterminate
            } else {
                VaultWrite::Written
            }
        }

        fn exists(&self, target: &str) -> Option<bool> {
            probe(&target_name(target)?)
        }
    }
}
