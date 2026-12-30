use app::models::user::Role;
use app::models::{Site, User, api_key};
use app::two_factor;
use laravel::Application;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::Visitor;
use crate::two_factor::turn_on;

#[laravel::test]
async fn an_agent_reads_the_reports(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    Visitor::new(&app, &site, 1).view("/pricing").await;
    let token = api_key::create("agent", api_key::Scope::AllSites).await?;
    let send = async |method: &str, params: Value| -> Value {
        let response = app
            .post("/mcp")
            .token(&token)
            .json(json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }))
            .await;
        response.assert_ok();
        response.json()
    };
    let call = async |tool: &str, arguments: Value| -> (Value, bool) {
        let answer = send("tools/call", json!({ "name": tool, "arguments": arguments })).await;
        let result = &answer["result"];
        let text = result["content"][0]["text"].as_str().expect("a text");
        (
            serde_json::from_str(text).unwrap_or_else(|_| json!(text)),
            result["isError"] == json!(true),
        )
    };

    let answer = send("initialize", json!({ "protocolVersion": "2025-06-18" })).await;
    assert_eq!(answer["result"]["protocolVersion"], "2025-06-18");
    let tools = send("tools/list", json!({})).await;
    assert_eq!(tools["result"]["tools"].as_array().map(Vec::len), Some(4));

    let (sites, _) = call("list-sites", json!({})).await;
    assert_eq!(sites["sites"][0]["domain"], json!(site.domain));
    let (now, _) = call("current-visitors", json!({ "site": site.domain })).await;
    assert_eq!(now, json!({ "visitors": 1 }));
    let query = json!({
        "site": site.domain, "metrics": ["visitors"], "period": "today", "by": ["page"],
    });
    let (report, failed) = call("query-stats", query).await;
    assert!(!failed);
    assert_eq!(report["rows"], json!([{ "page": "/pricing", "visitors": 1 }]));

    let (_, failed) = call("query-stats", json!({ "site": "missing.test" })).await;
    assert!(failed);
    let unknown = send("tools/call", json!({ "name": "drop-tables" })).await;
    assert_eq!(unknown["error"]["code"], -32602);

    Ok(())
}

#[laravel::test]
async fn the_mcp_server_needs_an_api_key(app: Application) -> laravel::Result<()> {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });

    app.post("/mcp").json(&body).await.assert_unauthorized();
    app.post("/mcp")
        .token("plume_wrong")
        .json(&body)
        .await
        .assert_unauthorized();

    Ok(())
}

fn behind_a_proxy() -> Application {
    app::testing::configure()
        .with_envs([("APP_URL", "https://stats.example.com/")])
        .create()
}

/// The proxy sends the request to a private address, so the host of the request is not the address of the server.
#[laravel::test(app = behind_a_proxy)]
async fn the_account_page_has_the_public_address_of_the_mcp_server(app: Application) -> laravel::Result<()> {
    let people = [
        User::factory().create().await?,
        User::factory().role(Role::Editor).create().await?,
        User::factory().role(Role::Viewer).create().await?,
    ];

    for person in &people {
        app.get("/account")
            .header("host", "10.0.0.5:8080")
            .header("x-forwarded-host", "wrong.example.net")
            .acting_as(person)
            .await
            .assert_inertia()
            .component("Account")
            .equals("mcp_url", "https://stats.example.com/mcp");
    }

    Ok(())
}

#[laravel::test]
async fn the_account_page_shows_a_new_key_one_time(app: Application) -> laravel::Result<()> {
    let admin = User::factory().create().await?;
    let created = app
        .post("/account/keys")
        .acting_as(&admin)
        .form(json!({ "name": "agent" }))
        .await;
    created.assert_redirect();

    let page = async || {
        app.get("/account")
            .acting_as(&admin)
            .with_cookies_from(&created)
            .await
            .assert_inertia()
    };
    page().await.has_flash("token");
    page().await.missing_flash("token").has_count("keys", 1);

    Ok(())
}

#[laravel::test]
async fn a_person_without_the_second_step_does_not_see_the_mcp_server(app: Application) -> laravel::Result<()> {
    let admin = User::factory().create().await?;
    two_factor::set_required(true).await?;

    app.get("/account")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .missing("mcp_url");
    turn_on(&admin).await?;
    app.get("/account")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("mcp_url", "http://localhost/mcp");

    Ok(())
}
