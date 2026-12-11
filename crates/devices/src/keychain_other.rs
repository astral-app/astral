use astral_tools_build::adhoc_sign::CmsSigner;

const NEEDS_MACOS: &str = "signing with a keychain identity needs macOS";

pub struct KeychainSigner {
    team: String,
}

pub fn decode_profile(_bytes: &[u8]) -> Result<Vec<u8>, String> {
    Err(NEEDS_MACOS.into())
}

pub fn find_identity(_certificates: &[Vec<u8>], _team: &str) -> Result<KeychainSigner, String> {
    Err(NEEDS_MACOS.into())
}

impl KeychainSigner {
    pub fn fingerprint(&self) -> Option<String> {
        None
    }
}

impl CmsSigner for KeychainSigner {
    fn team(&self) -> &str {
        &self.team
    }

    fn sign(&self, _code_directory: &[u8], _cdhash: &[u8]) -> Result<Vec<u8>, String> {
        Err(NEEDS_MACOS.into())
    }
}
