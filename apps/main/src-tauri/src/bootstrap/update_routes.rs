use reqwest::{header, Client, StatusCode, Url};
use serde::Deserialize;
use std::{
    sync::LazyLock,
    time::{Duration, Instant},
};
use tokio::task::JoinSet;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Routes {
    sample_bytes: usize,
    timeout_ms: u64,
    proxies: Vec<Proxy>,
}

#[derive(Deserialize)]
struct Proxy {
    prefix: String,
}

static ROUTES: LazyLock<Routes> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../download-routes.json"))
        .expect("下载线路配置无效")
});

const MAX_DOWNLOAD_TIME: Duration = Duration::from_secs(300);

pub struct DownloadRoute {
    pub url: Url,
    pub timeout: Duration,
}

fn candidates(url: &Url) -> Vec<Url> {
    let is_public_release = url.scheme() == "https"
        && url.host_str() == Some("github.com")
        && url
            .path()
            .starts_with("/x-wink/flair-bloom/releases/download/")
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none();
    let mut candidates = Vec::new();
    if is_public_release {
        candidates.extend(
            ROUTES
                .proxies
                .iter()
                .filter_map(|proxy| Url::parse(&format!("{}{url}", proxy.prefix)).ok()),
        );
    }
    candidates.push(url.clone());
    candidates
}

fn probe_client(timeout: Duration) -> reqwest::ClientBuilder {
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    Client::builder()
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::limited(5))
}

pub async fn download_order(update: &tauri_plugin_updater::Update) -> Vec<DownloadRoute> {
    let mut urls = candidates(&update.download_url);
    let mut first_timeout = MAX_DOWNLOAD_TIME;
    if urls.len() > 1 {
        let timeout = Duration::from_millis(ROUTES.timeout_ms);
        let mut builder = probe_client(timeout).https_only(true);
        if update.no_proxy {
            builder = builder.no_proxy();
        } else if let Some(proxy) = &update.proxy {
            builder = match reqwest::Proxy::all(proxy.as_str()) {
                Ok(proxy) => builder.proxy(proxy),
                Err(_) => return default_download_routes(urls),
            };
        }
        if let Ok(client) = builder.build() {
            first_timeout = prefer_fastest(&mut urls, &client, ROUTES.sample_bytes)
                .await
                .unwrap_or(MAX_DOWNLOAD_TIME);
        }
    }
    let mut routes = default_download_routes(urls);
    routes[0].timeout = first_timeout;
    routes
}

fn default_download_routes(urls: Vec<Url>) -> Vec<DownloadRoute> {
    urls.into_iter()
        .map(|url| DownloadRoute {
            url,
            timeout: MAX_DOWNLOAD_TIME,
        })
        .collect()
}

fn download_timeout(elapsed: Duration, total_bytes: u64, sample_bytes: usize) -> Duration {
    let samples = u32::try_from(total_bytes.div_ceil(sample_bytes as u64)).unwrap_or(u32::MAX);
    // 允许正常的速度波动，线路在测速后长期降速时仍能自动换线。
    elapsed
        .saturating_mul(samples)
        .saturating_mul(4)
        .saturating_add(Duration::from_secs(10))
        .clamp(Duration::from_secs(30), MAX_DOWNLOAD_TIME)
}

async fn prefer_fastest(
    urls: &mut [Url],
    client: &Client,
    sample_bytes: usize,
) -> Option<Duration> {
    let mut probes = JoinSet::new();
    for (index, url) in urls.iter().cloned().enumerate() {
        let client = client.clone();
        probes.spawn(async move {
            let started = Instant::now();
            let total = probe(&client, url, sample_bytes).await?;
            Some((
                index,
                download_timeout(started.elapsed(), total, sample_bytes),
            ))
        });
    }

    // 所有请求取同样多的字节，首个有效完成的线路排在最前。结束时取消其余探测。
    while let Some(result) = probes.join_next().await {
        if let Ok(Some((index, timeout))) = result {
            urls[..=index].rotate_right(1);
            return Some(timeout);
        }
    }
    None
}

async fn probe(client: &Client, url: Url, sample_bytes: usize) -> Option<u64> {
    let end = sample_bytes - 1;
    let mut response = client
        .get(url)
        .header(header::RANGE, format!("bytes=0-{end}"))
        .header(header::ACCEPT_ENCODING, "identity")
        .send()
        .await
        .ok()?;
    if response.status() != StatusCode::PARTIAL_CONTENT {
        return None;
    }
    let range_prefix = format!("bytes 0-{end}/");
    let total = response
        .headers()
        .get(header::CONTENT_RANGE)
        .and_then(|range| range.to_str().ok())
        .and_then(|range| range.strip_prefix(&range_prefix))
        .and_then(|total| total.parse::<u64>().ok())
        .filter(|&total| total >= sample_bytes as u64)?;

    let mut received = 0;
    while let Ok(Some(chunk)) = response.chunk().await {
        received += chunk.len();
        if received >= sample_bytes {
            return (received == sample_bytes).then_some(total);
        }
    }
    None
}

#[cfg(test)]
mod tests;
