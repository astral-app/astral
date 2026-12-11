use core_foundation::base::TCFType;
use core_foundation::data::CFData;
use security_framework::cms::{CMSDecoder, CMSEncoder, SignedAttributes};
use security_framework::identity::SecIdentity;
use security_framework::item::{ItemClass, ItemSearchOptions, Limit, Reference, SearchResult};
use security_framework_sys::cms::{CMSCertificateChainMode, CMSEncoderRef};
use sha1::{Digest, Sha1};

use astral_tools_build::adhoc_sign::CmsSigner;

const DIGEST_SHA256: &str = "sha256";
const ORGANIZATIONAL_UNIT: [u8; 5] = [0x06, 0x03, 0x55, 0x04, 0x0b];

unsafe extern "C" {
    fn CMSEncoderSetAppleCodesigningHashAgility(
        encoder: CMSEncoderRef,
        value: core_foundation::data::CFDataRef,
    ) -> i32;
}

pub struct KeychainSigner {
    identity: SecIdentity,
    team: String,
}

pub fn decode_profile(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let decoder = CMSDecoder::create().map_err(|error| error.to_string())?;
    decoder
        .update_message(bytes)
        .map_err(|error| format!("Failed to decode provisioning profile: {error}"))?;
    decoder
        .finalize_message()
        .map_err(|error| format!("Failed to decode provisioning profile: {error}"))?;
    decoder.get_content().map_err(|error| error.to_string())
}

fn identities() -> Result<Vec<SecIdentity>, String> {
    let found = ItemSearchOptions::new()
        .class(ItemClass::identity())
        .load_refs(true)
        .limit(Limit::All)
        .search()
        .map_err(|error| format!("Failed to list keychain identities: {error}"))?;

    Ok(found
        .into_iter()
        .filter_map(|result| match result {
            SearchResult::Ref(Reference::Identity(identity)) => Some(identity),
            _ => None,
        })
        .collect())
}

fn certificate_team(der: &[u8]) -> Option<String> {
    let at = der
        .windows(ORGANIZATIONAL_UNIT.len())
        .rposition(|window| window == ORGANIZATIONAL_UNIT)?
        + ORGANIZATIONAL_UNIT.len();
    let length = *der.get(at + 1)? as usize;
    let value = der.get(at + 2..at + 2 + length)?;
    std::str::from_utf8(value).ok().map(str::to_owned)
}

fn sha1_hex(certificate: &[u8]) -> String {
    Sha1::digest(certificate)
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect()
}

pub fn find_identity(certificates: &[Vec<u8>], team: &str) -> Result<KeychainSigner, String> {
    let wanted: Vec<String> = certificates.iter().map(|der| sha1_hex(der)).collect();

    identities()?
        .into_iter()
        .find(|identity| {
            identity
                .certificate()
                .is_ok_and(|certificate| wanted.contains(&sha1_hex(&certificate.to_der())))
        })
        .map(|identity| {
            let team = identity
                .certificate()
                .ok()
                .and_then(|certificate| certificate_team(&certificate.to_der()))
                .unwrap_or_else(|| team.to_owned());
            KeychainSigner { identity, team }
        })
        .ok_or_else(|| "no keychain identity matches the provisioning profile".into())
}

impl KeychainSigner {
    pub fn fingerprint(&self) -> Option<String> {
        self.identity
            .certificate()
            .ok()
            .map(|certificate| sha1_hex(&certificate.to_der()))
    }
}

fn hash_agility(cdhash: &[u8]) -> Result<Vec<u8>, String> {
    let mut values = plist::Dictionary::new();
    values.insert(
        "cdhashes".into(),
        plist::Value::Array(vec![plist::Value::Data(cdhash.to_vec())]),
    );
    let mut bytes = Vec::new();
    plist::Value::Dictionary(values)
        .to_writer_xml(&mut bytes)
        .map_err(|error| error.to_string())?;
    Ok(bytes)
}

impl CmsSigner for KeychainSigner {
    fn team(&self) -> &str {
        &self.team
    }

    fn sign(&self, code_directory: &[u8], cdhash: &[u8]) -> Result<Vec<u8>, String> {
        let failed = |error: security_framework::base::Error| {
            format!(
                "Failed to sign code directory for team {}: {error}",
                self.team
            )
        };
        let encoder = CMSEncoder::create().map_err(failed)?;
        encoder
            .set_signer_algorithm(DIGEST_SHA256)
            .map_err(failed)?;
        encoder
            .add_signers(std::slice::from_ref(&self.identity))
            .map_err(failed)?;
        encoder.set_has_detached_content(true).map_err(failed)?;
        encoder
            .add_signed_attributes(
                SignedAttributes::SIGNING_TIME | SignedAttributes::APPLE_CODESIGNING_HASH_AGILITY,
            )
            .map_err(failed)?;
        let agility = CFData::from_buffer(&hash_agility(cdhash)?);
        let status = unsafe {
            CMSEncoderSetAppleCodesigningHashAgility(
                encoder.as_concrete_TypeRef(),
                agility.as_concrete_TypeRef(),
            )
        };

        if status != 0 {
            return Err(format!(
                "Failed to add the cdhash attribute: OSStatus {status}"
            ));
        }

        encoder
            .set_certificate_chain_mode(CMSCertificateChainMode::kCMSCertificateChainWithRoot)
            .map_err(failed)?;
        encoder.update_content(code_directory).map_err(failed)?;
        encoder.get_encoded_content().map_err(failed)
    }
}
