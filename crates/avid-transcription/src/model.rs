use crate::{Error, Result};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
};

pub const WHISPER_REVISION: &str = "4979e04f5dcaccb36057e059bbaed8a2f5288315";
pub const WHISPER_SOURCE_SHA256: &str =
    "ec8e33f4c838ed459ad0a23da255c0262f150a6f54839a17e504ddf1495305d5";
const MODEL_RECEIPT: &str = "model.json";
const MIN_MODEL_RECEIPT_LIMIT: usize = 64 * 1024;

pub(crate) fn pinned_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|v| v.is_ascii_digit() || (b'a'..=b'f').contains(&v))
}
pub(crate) fn identity_component(value: &str) -> bool {
    value
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphanumeric)
        && value
            .bytes()
            .all(|v| v.is_ascii_alphanumeric() || b"-_.".contains(&v))
}
fn repository(value: &str) -> bool {
    value.split('/').count() == 2 && value.split('/').all(identity_component)
}
fn relative_artifact_path(value: &str) -> bool {
    !value.bytes().any(|v| v < 32 || b"\\:".contains(&v))
        && value.split('/').all(|component| {
            !component.is_empty()
                && component != "."
                && component != ".."
                && !component.starts_with(".avid-")
        })
}

/// Exact repository bytes used by a model, including independently pinned
/// tokenizers or other companion files when a provider requires them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelArtifactIdentity {
    pub path: String,
    pub repository: String,
    pub revision: String,
    pub repository_path: String,
    pub size_bytes: u64,
    pub sha256: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelIdentity {
    pub schema_version: u32,
    #[serde(rename = "installationID")]
    pub installation_id: String,
    pub repository: String,
    pub revision: String,
    #[serde(rename = "manifestSHA256")]
    pub manifest_sha256: String,
    pub artifacts: Vec<ModelArtifactIdentity>,
}
impl ModelIdentity {
    pub fn validate(&self) -> Result<()> {
        let mut paths = std::collections::HashSet::new();
        if self.schema_version != 1
            || !repository(&self.repository)
            || !pinned_hex(&self.revision, 40)
            || !pinned_hex(&self.manifest_sha256, 64)
            || !(self.installation_id == format!("{}-{}", self.revision, self.manifest_sha256)
                || self.installation_id
                    == format!("{}-{}", self.revision, &self.manifest_sha256[..16]))
            || self.artifacts.is_empty()
            || self.artifacts.iter().any(|artifact| {
                !relative_artifact_path(&artifact.path)
                    || !paths.insert(artifact.path.to_lowercase())
                    || !repository(&artifact.repository)
                    || !pinned_hex(&artifact.revision, 40)
                    || !relative_artifact_path(&artifact.repository_path)
                    || artifact.size_bytes > i64::MAX as u64
                    || !pinned_hex(&artifact.sha256, 64)
            })
        {
            return Err(Error::InvalidInput("invalid pinned model identity".into()));
        }
        if paths.iter().any(|path| {
            path.match_indices('/')
                .any(|(index, _)| paths.contains(&path[..index]))
        }) {
            return Err(Error::InvalidInput(
                "model identity artifact paths collide as files and directories".into(),
            ));
        }
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelManifest {
    pub id: String,
    pub runtime: String,
    pub format: String,
    pub repository: String,
    pub revision: String,
    pub file: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub model_license: String,
    /// License of the pinned upstream base SDK. AVID runtime safety patches and
    /// their combined distribution rights belong to the separate SDK build
    /// receipt; administrative SDK changes do not change model installation IDs.
    pub sdk_license: String,
}
impl ModelManifest {
    pub fn tiny_english() -> Self {
        Self {
            id: "whisper-cpp-tiny-en".into(),
            runtime: "whisper.cpp-1.8.2".into(),
            format: "ggml".into(),
            repository: "ggerganov/whisper.cpp".into(),
            revision: "5359861c739e955e79d9a303bcbc70fb988958b1".into(),
            file: "ggml-tiny.en.bin".into(),
            size_bytes: 77_704_715,
            sha256: "921e4cf8686fdd993dcd081a5da5b6c365bfde1162e72b08d75ac75289920b1f".into(),
            model_license: "MIT (OpenAI Whisper weights; preserve upstream notice)".into(),
            sdk_license: "MIT (ggml/whisper.cpp)".into(),
        }
    }
    pub fn validate(&self) -> Result<()> {
        let component = |v: &str| {
            !v.is_empty()
                && !v.starts_with('.')
                && v.bytes()
                    .all(|v| v.is_ascii_alphanumeric() || b"-_.".contains(&v))
        };
        if !component(&self.id)
            || !component(&self.file)
            || self.file.eq_ignore_ascii_case(MODEL_RECEIPT)
            || !pinned_hex(&self.revision, 40)
            || !pinned_hex(&self.sha256, 64)
            || self.size_bytes == 0
            || self.size_bytes > 8_000_000_000
            || self.runtime != "whisper.cpp-1.8.2"
            || self.format != "ggml"
            || !repository(&self.repository)
            || self.model_license.is_empty()
            || self.sdk_license.is_empty()
        {
            return Err(Error::Model("invalid pinned GGML model manifest".into()));
        }
        Ok(())
    }
    /// Includes every manifest field, so the same model revision cannot alias a
    /// different conversion/hash/license selection.
    pub fn installation_id(&self) -> Result<String> {
        self.validate()?;
        let bytes = serde_json::to_vec(self).map_err(|v| Error::Model(v.to_string()))?;
        let digest: String = Sha256::digest(bytes)
            .iter()
            .map(|v| format!("{v:02x}"))
            .collect();
        Ok(format!("{}-{digest}", self.revision))
    }
    /// GGML stores the tokenizer with the weights, so its complete verified
    /// file hash covers both. Keep the existing complete-manifest cache ID.
    pub fn identity(&self) -> Result<ModelIdentity> {
        let installation_id = self.installation_id()?;
        let manifest_sha256 = installation_id[self.revision.len() + 1..].to_owned();
        let identity = ModelIdentity {
            schema_version: 1,
            installation_id,
            repository: self.repository.clone(),
            revision: self.revision.clone(),
            manifest_sha256,
            artifacts: vec![ModelArtifactIdentity {
                path: self.file.clone(),
                repository: self.repository.clone(),
                revision: self.revision.clone(),
                repository_path: self.file.clone(),
                size_bytes: self.size_bytes,
                sha256: self.sha256.clone(),
            }],
        };
        identity.validate()?;
        Ok(identity)
    }
}
/// Host chooses a sandbox/cache root. No network or implicit model acquisition
/// occurs through this API. Installed directories are immutable under a lease.
pub struct ModelStore {
    root: PathBuf,
}
pub struct ModelLease {
    manifest: ModelManifest,
    path: PathBuf,
    _lock: File,
}
impl ModelLease {
    pub fn manifest(&self) -> &ModelManifest {
        &self.manifest
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
}
fn check(cancelled: &dyn Fn() -> bool) -> Result<()> {
    if cancelled() {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}
fn model_symlink(path: &Path) -> Error {
    Error::Model(format!("model path is a symlink: {}", path.display()))
}
fn no_symlink(path: &Path) -> Result<()> {
    if fs::symlink_metadata(path).is_ok_and(|v| v.file_type().is_symlink()) {
        return Err(model_symlink(path));
    }
    Ok(())
}
fn guarded_open_options() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;

        // Reject substituted final symlinks and avoid blocking on special files.
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    options
}

fn read_with_cancellation(
    input: &mut impl Read,
    buffer: &mut [u8],
    cancelled: &dyn Fn() -> bool,
) -> Result<usize> {
    loop {
        check(cancelled)?;
        match input.read(buffer) {
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            result => return Ok(result?),
        }
    }
}

fn check_model_file(metadata: &fs::Metadata, manifest: &ModelManifest) -> Result<()> {
    if !metadata.is_file() || metadata.len() != manifest.size_bytes {
        return Err(Error::Model(
            "model file size/type does not match pinned manifest".into(),
        ));
    }
    Ok(())
}
fn open_model(path: &Path, manifest: &ModelManifest, cancelled: &dyn Fn() -> bool) -> Result<File> {
    check(cancelled)?;
    let metadata = fs::symlink_metadata(path)?;
    if metadata.is_symlink() {
        return Err(model_symlink(path));
    }
    check_model_file(&metadata, manifest)?;

    let input = guarded_open_options().open(path)?;
    check_model_file(&input.metadata()?, manifest)?;
    Ok(input)
}
fn stream_model(
    mut input: File,
    mut output: Option<&mut File>,
    manifest: &ModelManifest,
    cancelled: &dyn Fn() -> bool,
) -> Result<()> {
    let mut hash = Sha256::new();
    let capacity = manifest.size_bytes.clamp(1, 1024 * 1024) as usize;
    let mut buffer = vec![0u8; capacity];
    let mut total = 0u64;
    loop {
        let count = read_with_cancellation(&mut input, &mut buffer, cancelled)?;
        if count == 0 {
            break;
        }
        total += count as u64;
        if total > manifest.size_bytes {
            return Err(Error::Model("model grew during verification".into()));
        }
        let chunk = &buffer[..count];
        hash.update(chunk);
        if let Some(output) = output.as_mut() {
            output.write_all(chunk)?;
        }
    }
    let digest: String = hash.finalize().iter().map(|v| format!("{v:02x}")).collect();
    if total != manifest.size_bytes || digest != manifest.sha256 {
        return Err(Error::Model("model SHA-256 verification failed".into()));
    }
    Ok(())
}

fn verify(path: &Path, manifest: &ModelManifest, cancelled: &dyn Fn() -> bool) -> Result<()> {
    stream_model(
        open_model(path, manifest, cancelled)?,
        None,
        manifest,
        cancelled,
    )
}

fn encode_receipt(manifest: &ModelManifest) -> Result<Vec<u8>> {
    serde_json::to_vec_pretty(manifest).map_err(|error| Error::Model(error.to_string()))
}

fn read_receipt(
    path: &Path,
    manifest: &ModelManifest,
    cancelled: &dyn Fn() -> bool,
) -> Result<Vec<u8>> {
    check(cancelled)?;
    // Allow receipts for older custom manifests with long fields. Only the
    // requested manifest can raise the bound, never the receipt on disk.
    let limit = encode_receipt(manifest)?.len().max(MIN_MODEL_RECEIPT_LIMIT);
    let check_file = |metadata: fs::Metadata| {
        if !metadata.is_file() || metadata.len() > limit as u64 {
            return Err(Error::Model(
                "invalid model receipt file size or type".into(),
            ));
        }
        Ok(())
    };
    check_file(fs::symlink_metadata(path)?)?;
    let input = guarded_open_options().open(path)?;
    check_file(input.metadata()?)?;
    let mut input = input.take(limit as u64 + 1);
    let mut receipt = Vec::new();
    let mut buffer = [0; 8192];
    loop {
        let count = read_with_cancellation(&mut input, &mut buffer, cancelled)?;
        if count == 0 {
            return Ok(receipt);
        }
        if count > limit - receipt.len() {
            return Err(Error::Model(
                "model receipt grew beyond its size limit".into(),
            ));
        }
        receipt.extend_from_slice(&buffer[..count]);
    }
}

fn verify_installation(
    directory: &Path,
    manifest: &ModelManifest,
    cancelled: &dyn Fn() -> bool,
) -> Result<PathBuf> {
    let receipt = read_receipt(&directory.join(MODEL_RECEIPT), manifest, cancelled)?;
    let installed: ModelManifest =
        serde_json::from_slice(&receipt).map_err(|v| Error::Model(v.to_string()))?;
    if &installed != manifest {
        return Err(Error::Model(
            "model receipt differs from requested immutable identity".into(),
        ));
    }
    let path = directory.join(&manifest.file);
    verify(&path, manifest, cancelled)?;
    Ok(path)
}

#[cfg(unix)]
fn sync_directory(path: &Path) {
    use std::os::unix::fs::OpenOptionsExt as _;

    // Best effort: directory sync support varies by filesystem. Once rename
    // succeeds, a sync failure does not undo the visible installation.
    let _ = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .and_then(|directory| directory.sync_all());
}

impl ModelStore {
    pub fn new(root: impl AsRef<Path>) -> Result<Self> {
        fs::create_dir_all(root.as_ref())?;
        no_symlink(root.as_ref())?;
        Ok(Self {
            root: root.as_ref().canonicalize()?,
        })
    }
    fn lock(&self, manifest: &ModelManifest, exclusive: bool) -> Result<File> {
        manifest.validate()?;
        let directory = self.root.join(".avid-locks");
        no_symlink(&directory)?;
        fs::create_dir_all(&directory)?;
        let path = directory.join(format!("{}.lock", manifest.id));
        no_symlink(&path)?;
        // Lock inodes are persistent: unlinking a locked file would break exclusion.
        let file = guarded_open_options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        if !file.metadata()?.is_file() {
            return Err(Error::Model("invalid model lock file type".into()));
        }
        (if exclusive {
            FileExt::try_lock_exclusive(&file)
        } else {
            FileExt::try_lock_shared(&file)
        })
        .map_err(|v| {
            if v.kind() == ErrorKind::WouldBlock {
                Error::Busy
            } else {
                Error::Io(v)
            }
        })?;
        Ok(file)
    }
    fn directory(&self, manifest: &ModelManifest) -> Result<PathBuf> {
        Ok(self
            .root
            .join(&manifest.id)
            .join(manifest.installation_id()?))
    }
    /// Explicitly import exact model bytes. Copy+verify prevents external sources
    /// or extra directory files from changing the installed model definition.
    pub fn import(
        &self,
        manifest: &ModelManifest,
        source: &Path,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<()> {
        let _lock = self.lock(manifest, true)?;
        let input = open_model(source, manifest, cancelled)?;
        let parent = self.root.join(&manifest.id);
        no_symlink(&parent)?;
        fs::create_dir_all(&parent)?;
        let destination = self.directory(manifest)?;
        no_symlink(&destination)?;
        if destination.exists() {
            stream_model(input, None, manifest, cancelled)?;
            return verify_installation(&destination, manifest, cancelled).map(|_| ());
        }
        let staging = tempfile::Builder::new()
            .prefix(".avid-import-")
            .tempdir_in(&parent)?;
        let output = staging.path().join(&manifest.file);
        let mut output_file = File::create(&output)?;
        // Verify the selected bytes as they are copied, then independently
        // re-read the staged bytes before publishing the installation.
        stream_model(input, Some(&mut output_file), manifest, cancelled)?;
        output_file.sync_all()?;
        drop(output_file);
        verify(&output, manifest, cancelled)?;
        let mut receipt_file = File::create_new(staging.path().join(MODEL_RECEIPT))?;
        receipt_file.write_all(&encode_receipt(manifest)?)?;
        receipt_file.sync_all()?;
        drop(receipt_file);
        #[cfg(unix)]
        sync_directory(staging.path());
        check(cancelled)?;
        fs::rename(staging.path(), destination)?;
        #[cfg(unix)]
        {
            sync_directory(&parent);
            sync_directory(&self.root);
        }
        Ok(())
    }
    /// Verify every byte under the persistent cross-process lease. Keep this
    /// value alive through model loading, inference and unload.
    pub fn lease(
        &self,
        manifest: &ModelManifest,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<ModelLease> {
        let lock = self.lock(manifest, false)?;
        let directory = self.directory(manifest)?;
        no_symlink(&self.root.join(&manifest.id))?;
        no_symlink(&directory)?;
        let path = verify_installation(&directory, manifest, cancelled)?;
        Ok(ModelLease {
            manifest: manifest.clone(),
            path,
            _lock: lock,
        })
    }
    pub fn remove(&self, manifest: &ModelManifest) -> Result<()> {
        let _lock = self.lock(manifest, true)?;
        let directory = self.root.join(&manifest.id);
        no_symlink(&directory)?;
        if directory.exists() {
            fs::remove_dir_all(directory)?;
        }
        Ok(())
    }
}
