use avid_transcription::{Error, ModelManifest, ModelStore};
use sha2::{Digest, Sha256};
use std::{cell::Cell, fs, time::Instant};

fn manifest(bytes: &[u8]) -> ModelManifest {
    ModelManifest {
        id: "offline-model-fixture".into(),
        file: "fixture.bin".into(),
        size_bytes: bytes.len() as u64,
        sha256: Sha256::digest(bytes)
            .iter()
            .map(|v| format!("{v:02x}"))
            .collect(),
        ..ModelManifest::tiny_english()
    }
}

#[test]
fn import_preserves_source_and_verified_cache_when_cancelled_or_mismatched() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("cache");
    let src = t.path().join("source.bin");
    let payload = vec![8u8; 1024 * 1024 + 17];
    let expected = manifest(&payload);
    let store = ModelStore::new(&root).unwrap();
    fs::write(&src, &payload).unwrap();
    let checks = Cell::new(0usize);
    assert!(matches!(
        store.import(&expected, &src, &|| {
            checks.set(checks.get() + 1);
            checks.get() >= 3
        }),
        Err(Error::Cancelled)
    ));
    assert!(store.lease(&expected, &|| false).is_err());
    assert_eq!(fs::read(&src).unwrap(), payload);
    let install = root
        .join(&expected.id)
        .join(expected.installation_id().unwrap());
    assert!(!install.exists());

    fs::write(&src, vec![9u8; payload.len()]).unwrap();
    assert!(matches!(
        store.import(&expected, &src, &|| false),
        Err(Error::Model(_))
    ));
    assert!(!install.exists());

    fs::write(&src, &payload).unwrap();
    store.import(&expected, &src, &|| false).unwrap();
    let lease = store.lease(&expected, &|| false).unwrap();
    assert_eq!(lease.manifest(), &expected);
    assert_eq!(fs::read(lease.path()).unwrap(), payload);
    drop(lease);

    // Explicit reimport still authenticates the newly selected source.
    fs::write(&src, vec![0u8; payload.len()]).unwrap();
    assert!(matches!(
        store.import(&expected, &src, &|| false),
        Err(Error::Model(_))
    ));
    assert_eq!(
        fs::read(store.lease(&expected, &|| false).unwrap().path()).unwrap(),
        payload
    );
}

#[test]
#[ignore = "opt-in synthetic import timing; no inference"]
fn time_verified_local_import() {
    let t = tempfile::tempdir().unwrap();
    for size in [4096, 16 * 1024 * 1024] {
        let bytes: Vec<u8> = (0..size).map(|n| (n % 251) as u8).collect();
        let expected = manifest(&bytes);
        let src = t.path().join(format!("source-{size}.bin"));
        fs::write(&src, &bytes).unwrap();
        let mut samples = Vec::new();
        for run in 0..9 {
            let store = ModelStore::new(t.path().join(format!("cache-{size}-{run}"))).unwrap();
            let start = Instant::now();
            store.import(&expected, &src, &|| false).unwrap();
            samples.push(start.elapsed().as_secs_f64() * 1000.0);
            let installed = store.lease(&expected, &|| false).unwrap();
            assert_eq!(fs::read(installed.path()).unwrap(), bytes);
        }
        samples.sort_by(f64::total_cmp);
        println!("MODEL_IMPORT bytes={size} median_ms={:.5}", samples[4]);
    }
}
