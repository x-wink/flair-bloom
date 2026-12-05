use super::*;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

const RELEASE: &str =
    "https://github.com/x-wink/flair-bloom/releases/download/v1.0.3/FlairBloom_1.0.3_x64.msi";

#[test]
fn builds_public_release_routes_and_keeps_the_original() {
    let original = Url::parse(RELEASE).unwrap();
    let urls = candidates(&original);
    assert!(urls.len() > 2);
    assert_eq!(urls[0].as_str(), format!("https://gh-proxy.com/{RELEASE}"));
    assert_eq!(urls.last(), Some(&original));
}

#[test]
fn leaves_other_downloads_and_signed_queries_on_the_original_host() {
    for origin in [
        format!("{RELEASE}?token=abc"),
        format!("https://gh-proxy.com/{RELEASE}"),
        "https://example.test/test.zip".into(),
    ] {
        let original = Url::parse(&origin).unwrap();
        assert_eq!(candidates(&original), [original]);
    }
}

async fn server(response: &'static [u8], delay: Duration) -> (Url, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let request = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut bytes = Vec::new();
        while !bytes.ends_with(b"\r\n\r\n") {
            bytes.push(socket.read_u8().await.unwrap());
        }
        assert!(String::from_utf8(bytes)
            .unwrap()
            .contains("range: bytes=0-3"));
        tokio::time::sleep(delay).await;
        let _ = socket.write_all(response).await;
    });
    (url, request)
}

#[tokio::test]
async fn tests_routes_concurrently_and_ignores_a_fast_non_range_response() {
    const PARTIAL: &[u8] =
        b"HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-3/8\r\nContent-Length: 4\r\n\r\nABCD";
    let (slow, slow_request) = server(PARTIAL, Duration::from_secs(2)).await;
    let (invalid, invalid_request) = server(
        b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nHTML",
        Duration::ZERO,
    )
    .await;
    let (fast, fast_request) = server(PARTIAL, Duration::from_millis(40)).await;
    let mut urls = vec![slow.clone(), invalid.clone(), fast.clone()];
    let client = probe_client(Duration::from_secs(1))
        .no_proxy()
        .build()
        .unwrap();

    let budget = tokio::time::timeout(
        Duration::from_secs(1),
        prefer_fastest(&mut urls, &client, 4),
    )
    .await
    .unwrap();

    assert_eq!(urls, [fast, slow, invalid]);
    assert_eq!(budget, Some(Duration::from_secs(30)));
    slow_request.abort();
    invalid_request.await.unwrap();
    fast_request.await.unwrap();
}

#[test]
fn download_time_accounts_for_package_size_and_has_an_upper_bound() {
    assert_eq!(
        download_timeout(Duration::from_secs(1), 8 * 1024 * 1024, 256 * 1024),
        Duration::from_secs(138)
    );
    assert_eq!(
        download_timeout(Duration::from_secs(3), 512 * 1024 * 1024, 256 * 1024),
        MAX_DOWNLOAD_TIME
    );
}
