mod gitea_actions;
mod github_actions;
mod github_hierarchy;
mod hierarchy_mutation;
mod http_exchange;
mod http_server;
mod milestone_closure;

use crate::forges::{ForgeConfig, ForgeKind};
use crate::format::BaseUrl;

use self::http_exchange::HttpExchange;
use self::http_server::HttpServer;

fn config(kind: ForgeKind, address: &str) -> Result<ForgeConfig, String> {
    let web_url = BaseUrl::parse(address)?;
    let api_url = kind.api_url(&web_url);

    Ok(ForgeConfig {
        kind,
        web_url,
        api_url,
        token: "local-test-token".to_string(),
    })
}
