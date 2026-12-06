use gunpla_scraper::http::Fetcher;
use std::time::Duration;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn retries_429_until_success() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/rate"))
        .respond_with(ResponseTemplate::new(429))
        .up_to_n_times(2)
        .expect(2)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/rate"))
        .respond_with(ResponseTemplate::new(200).set_body_string("ok"))
        .expect(1)
        .mount(&server)
        .await;

    let fetcher = Fetcher::new(Duration::from_millis(0));
    let body = fetcher
        .get_text(&format!("{}/rate", server.uri()))
        .await
        .unwrap();
    assert_eq!(body, "ok");
}

#[tokio::test]
async fn redirect_is_not_followed() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/redirect"))
        .respond_with(ResponseTemplate::new(302).insert_header("location", "/elsewhere"))
        .expect(1)
        .mount(&server)
        .await;

    let fetcher = Fetcher::new(Duration::from_millis(0));
    let err = fetcher
        .get_text(&format!("{}/redirect", server.uri()))
        .await
        .unwrap_err();
    assert!(err.to_string().contains("redirect"));
}