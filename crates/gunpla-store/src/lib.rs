use anyhow::{Context, bail};
use async_trait::async_trait;
use s3::creds::Credentials;
use s3::error::S3Error;
use s3::{Bucket, Region};
use std::io::Write;
use std::path::{Path, PathBuf};

fn atomic_write_file(parent: &Path, dest: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(parent)
        .with_context(|| format!("create staging file in {}", parent.display()))?;
    tmp.write_all(bytes)
        .with_context(|| format!("write staging file {}", tmp.path().display()))?;
    tmp.as_file()
        .sync_all()
        .with_context(|| format!("fsync staging file {}", tmp.path().display()))?;
    if let Err(err) = tmp.persist(dest) {
        let _ = std::fs::remove_file(err.file.path());
        return Err(err.error).with_context(|| format!("install {}", dest.display()));
    }
    Ok(())
}

#[async_trait]
pub trait Store: Send + Sync {
    async fn put(&self, key: &str, bytes: Vec<u8>, content_type: &str) -> anyhow::Result<()>;
    async fn get(&self, key: &str) -> anyhow::Result<Option<Vec<u8>>>;
    async fn delete(&self, key: &str) -> anyhow::Result<()>;
}

#[derive(Debug, Clone)]
pub struct FsStore {
    pub root: PathBuf,
}

#[async_trait]
impl Store for FsStore {
    async fn put(&self, key: &str, bytes: Vec<u8>, content_type: &str) -> anyhow::Result<()> {
        let _ = content_type;
        let path = self.root.join(key);
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .with_context(|| format!("create dirs for {}", path.display()))?;
        }
        let parent = path
            .parent()
            .context("object key must include a parent directory")?
            .to_path_buf();
        let dest = path.clone();
        tokio::task::spawn_blocking(move || atomic_write_file(&parent, &dest, &bytes))
            .await
            .context("spawn blocking fs put")??;
        Ok(())
    }

    async fn get(&self, key: &str) -> anyhow::Result<Option<Vec<u8>>> {
        let path = self.root.join(key);
        match tokio::fs::read(&path).await {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e).with_context(|| format!("read {}", path.display())),
        }
    }

    async fn delete(&self, key: &str) -> anyhow::Result<()> {
        let path = self.root.join(key);
        match tokio::fs::remove_file(&path).await {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e).with_context(|| format!("delete {}", path.display())),
        }
    }
}

pub struct S3Store {
    bucket: Bucket,
}

impl S3Store {
    pub fn from_env() -> anyhow::Result<Self> {
        let name = std::env::var("BUCKET_NAME").context("BUCKET_NAME")?;
        let endpoint = std::env::var("BUCKET_ENDPOINT").context("BUCKET_ENDPOINT")?;
        let access_key = std::env::var("BUCKET_ACCESS_KEY_ID").context("BUCKET_ACCESS_KEY_ID")?;
        let secret_key =
            std::env::var("BUCKET_SECRET_ACCESS_KEY").context("BUCKET_SECRET_ACCESS_KEY")?;
        let region_name = std::env::var("BUCKET_REGION").context("BUCKET_REGION")?;

        let region = Region::Custom {
            region: region_name,
            endpoint,
        };
        let creds = Credentials::new(
            Some(&access_key),
            Some(&secret_key),
            None,
            None,
            None,
        )
        .context("S3 credentials")?;

        let bucket = *Bucket::new(&name, region, creds)?.with_path_style();
        Ok(Self { bucket })
    }
}

#[async_trait]
impl Store for S3Store {
    async fn put(&self, key: &str, bytes: Vec<u8>, content_type: &str) -> anyhow::Result<()> {
        self.bucket
            .put_object_with_content_type(key, &bytes, content_type)
            .await
            .with_context(|| format!("S3 put {key}"))?;
        Ok(())
    }

    async fn get(&self, key: &str) -> anyhow::Result<Option<Vec<u8>>> {
        match self.bucket.get_object(key).await {
            Ok(resp) if resp.status_code() == 200 => Ok(Some(resp.bytes().to_vec())),
            Ok(resp) if resp.status_code() == 404 => Ok(None),
            Ok(resp) => bail!("S3 get {key}: unexpected status {}", resp.status_code()),
            Err(S3Error::HttpFailWithBody(404, _)) => Ok(None),
            Err(e) => Err(e).with_context(|| format!("S3 get {key}")),
        }
    }

    async fn delete(&self, key: &str) -> anyhow::Result<()> {
        self.bucket
            .delete_object(key)
            .await
            .with_context(|| format!("S3 delete {key}"))?;
        Ok(())
    }
}

fn default_fs_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/objects")
        .canonicalize()
        .unwrap_or_else(|_| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/objects")
        })
}

pub fn store_from_env() -> anyhow::Result<Box<dyn Store>> {
    let bucket_vars = [
        "BUCKET_NAME",
        "BUCKET_ENDPOINT",
        "BUCKET_ACCESS_KEY_ID",
        "BUCKET_SECRET_ACCESS_KEY",
        "BUCKET_REGION",
    ];
    let all_set = bucket_vars.iter().all(|v| std::env::var(v).is_ok());
    if all_set {
        return Ok(Box::new(S3Store::from_env()?));
    }
    let missing: Vec<&str> = bucket_vars
        .iter()
        .copied()
        .filter(|name| std::env::var(name).is_err())
        .collect();
    if missing.len() < bucket_vars.len() {
        eprintln!(
            "warning: incomplete BUCKET_* configuration (missing: {}); using filesystem store",
            missing.join(", ")
        );
    }
    let root = std::env::var("GUNPLA_STORE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| default_fs_root());
    Ok(Box::new(FsStore { root }))
}

/// True only for `kits/<kit_id>/(steps|pages)/<digits>-<8 lowercase hex>.webp`.
pub fn valid_key(kit_id: i64, key: &str) -> bool {
    if key.is_empty() || key.starts_with('/') || key.contains("..") {
        return false;
    }
    let prefix = format!("kits/{kit_id}/");
    if !key.starts_with(&prefix) {
        return false;
    }
    let rest = &key[prefix.len()..];
    let Some((kind, filename)) = rest.split_once('/') else {
        return false;
    };
    if kind != "steps" && kind != "pages" {
        return false;
    }
    let Some((digits, hash_ext)) = filename.split_once('-') else {
        return false;
    };
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    if hash_ext.len() != 13 || !hash_ext.ends_with(".webp") {
        return false;
    }
    let hash = &hash_ext[..hash_ext.len() - 5];
    hash.len() == 8 && hash.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::Store;
    use tempfile::tempdir;

    #[tokio::test]
    async fn fs_store_roundtrip() {
        let dir = tempdir().unwrap();
        let store = FsStore {
            root: dir.path().to_path_buf(),
        };
        let key = "kits/1/steps/0-deadbeef.webp";
        let data = b"webp bytes".to_vec();
        store
            .put(key, data.clone(), "image/webp")
            .await
            .unwrap();
        assert_eq!(store.get(key).await.unwrap(), Some(data));
        store.delete(key).await.unwrap();
        assert_eq!(store.get(key).await.unwrap(), None);
    }

    #[test]
    fn valid_key_rejects_traversal() {
        assert!(!valid_key(1, "kits/1/../2/x"));
        assert!(!valid_key(1, "/etc/passwd"));
        assert!(!valid_key(1, "kits/2/steps/1-abcdef12.webp"));
        assert!(!valid_key(1, "kits/1/steps/1-abcdef1.webp"));
        assert!(!valid_key(1, "kits/1/steps/1-ABCDEF12.webp"));
        assert!(valid_key(1, "kits/1/steps/1-abcdef12.webp"));
        assert!(valid_key(67, "kits/67/pages/3-a1b2c3d4.webp"));
    }

    #[test]
    fn partial_bucket_vars_fall_back_to_fs() {
        let dir = tempdir().unwrap();
        let prior: Vec<(String, Option<String>)> = [
            "BUCKET_NAME",
            "BUCKET_ENDPOINT",
            "BUCKET_ACCESS_KEY_ID",
            "BUCKET_SECRET_ACCESS_KEY",
            "BUCKET_REGION",
            "GUNPLA_STORE_DIR",
        ]
        .iter()
        .map(|name| {
            let key = name.to_string();
            let val = std::env::var(name).ok();
            std::env::remove_var(name);
            (key, val)
        })
        .collect();

        std::env::set_var("BUCKET_REGION", "us-east-1");
        std::env::set_var("GUNPLA_STORE_DIR", dir.path());

        let store = store_from_env().expect("filesystem fallback");

        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            store
                .put("kits/1/steps/0-aabbccdd.webp", b"x".to_vec(), "image/webp")
                .await
                .unwrap();
            assert!(store.get("kits/1/steps/0-aabbccdd.webp").await.unwrap().is_some());
        });

        drop(store);
        for (key, val) in prior {
            match val {
                Some(v) => std::env::set_var(&key, v),
                None => std::env::remove_var(&key),
            }
        }
    }
}