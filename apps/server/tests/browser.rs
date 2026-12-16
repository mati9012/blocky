mod common;

use std::time::Duration;

use chromiumoxide::{Browser, BrowserConfig, Page};
use common::{PASSWORD, Panel, home};
use futures_util::StreamExt;

async fn browser() -> Browser {
    let config = BrowserConfig::builder()
        .no_sandbox()
        .new_headless_mode()
        .build()
        .unwrap();
    let (browser, mut handler) = Browser::launch(config).await.unwrap();
    tokio::spawn(async move { while handler.next().await.is_some() {} });
    browser
}

async fn text(page: &Page, selector: &str) -> String {
    for _ in 0..100 {
        if let Ok(element) = page.find_element(selector).await
            && let Ok(Some(text)) = element.inner_text().await
            && !text.is_empty()
        {
            return text;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("{selector} never showed text");
}

async fn fill(page: &Page, selector: &str, value: &str) {
    page.find_element(selector)
        .await
        .unwrap()
        .click()
        .await
        .unwrap()
        .type_str(value)
        .await
        .unwrap();
}

async fn click(page: &Page, selector: &str) {
    page.find_element(selector)
        .await
        .unwrap()
        .click()
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn administrator_sets_up_signs_out_and_signs_in() {
    let home = home("browser");
    let panel = Panel::start(&home);
    let mut chrome = browser().await;
    let page = chrome.new_page(panel.url.as_str()).await.unwrap();
    assert_eq!(text(&page, "#setup-form h1").await, "Create administrator");
    fill(&page, "#setup-code", "WRNG-CODE").await;
    fill(&page, "#setup-username", "admin").await;
    fill(&page, "#setup-password", PASSWORD).await;
    click(&page, "#setup-submit").await;
    assert_eq!(text(&page, "#form-error").await, "Wrong setup code");
    page.evaluate("document.getElementById('setup-code').value = ''")
        .await
        .unwrap();
    fill(&page, "#setup-code", panel.code.as_deref().unwrap()).await;
    click(&page, "#setup-submit").await;
    assert_eq!(text(&page, "#user-name").await, "admin");
    assert_eq!(text(&page, ".content h1").await, "Servers");
    click(&page, "#logout").await;
    assert_eq!(text(&page, "#login-form h1").await, "Sign in");
    fill(&page, "#login-username", "admin").await;
    fill(&page, "#login-password", "wrong-password").await;
    click(&page, "#login-submit").await;
    assert_eq!(
        text(&page, "#form-error").await,
        "Wrong username or password"
    );
    page.evaluate("document.getElementById('login-password').value = ''")
        .await
        .unwrap();
    fill(&page, "#login-password", PASSWORD).await;
    click(&page, "#login-submit").await;
    assert_eq!(text(&page, "#user-name").await, "admin");
    page.reload().await.unwrap();
    assert_eq!(text(&page, "#user-name").await, "admin");
    chrome.close().await.unwrap();
}
