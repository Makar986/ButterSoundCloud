//! Загрузка обложек треков/плейлистов и аватаров с дисковым кэшем
//! (~/.cache/butter_soundcloud/artwork). Сеть — не больше 8 запросов одновременно.

use md5::{Digest, Md5};
use std::path::PathBuf;
use std::sync::LazyLock;
use tokio::sync::Semaphore;

static HTTP: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .user_agent(crate::paths::default_user_agent())
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .unwrap_or_default()
});

static LIMIT: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(8));

fn cache_dir() -> PathBuf {
    crate::paths::cache_dir().join("artwork")
}

/// SoundCloud отдаёт `-large` (100×100); берём 200×200, чтобы было чётко на HiDPI.
pub fn sized_url(url: &str) -> String {
    url.replace("-large.", "-t200x200.")
}

/// Байты картинки: из кэша или из сети. `None` — не удалось.
pub async fn load(url: String) -> Option<Vec<u8>> {
    let sized = sized_url(&url);
    let key = hex::encode(Md5::digest(sized.as_bytes()));
    let path = cache_dir().join(format!("{}.img", key));

    if let Ok(bytes) = tokio::fs::read(&path).await {
        if !bytes.is_empty() {
            return Some(bytes);
        }
    }

    let _permit = LIMIT.acquire().await.ok()?;
    let bytes = match fetch(&sized).await {
        Some(b) => b,
        None => fetch(&url).await?,
    };

    let _ = tokio::fs::create_dir_all(cache_dir()).await;
    let _ = tokio::fs::write(&path, &bytes).await;
    Some(bytes)
}

async fn fetch(url: &str) -> Option<Vec<u8>> {
    let resp = HTTP.get(url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().await.ok()?;
    (!bytes.is_empty()).then(|| bytes.to_vec())
}
