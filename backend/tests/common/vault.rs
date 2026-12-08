#![allow(dead_code)]
use sipibrain::windows_vault::{SecretVault, VaultWrite};
use std::sync::atomic::{AtomicUsize, Ordering};

pub const CANARY: &str = "SIPI-SYNTHETIC-CANARY-NOT-A-REAL-SECRET";

pub struct Double {
    pub calls: AtomicUsize,
    pub result: VaultWrite,
    pub exists: Option<bool>,
}

impl Double {
    pub fn new(result: VaultWrite, exists: Option<bool>) -> Self {
        Self {
            calls: AtomicUsize::new(0),
            result,
            exists,
        }
    }

    pub fn writes(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl SecretVault for Double {
    fn create(&self, _target: &str, value: &str) -> VaultWrite {
        assert!(
            value.starts_with("SIPI-SYNTHETIC-"),
            "fixtures must not use real values"
        );
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.result
    }

    fn exists(&self, _target: &str) -> Option<bool> {
        self.exists
    }
}
