use serde_json::Value;

pub(in crate::forges::forge_config::tests) struct HttpExchange {
    pub(in crate::forges::forge_config::tests) method: &'static str,
    pub(in crate::forges::forge_config::tests) path: String,
    pub(in crate::forges::forge_config::tests) request: Option<Value>,
    pub(in crate::forges::forge_config::tests) response: Value,
    pub(in crate::forges::forge_config::tests) status: u16,
    pub(in crate::forges::forge_config::tests) next: Option<String>,
}

impl HttpExchange {
    pub(in crate::forges::forge_config::tests) fn get(path: &str, response: Value) -> Self {
        Self {
            method: "GET",
            path: path.to_string(),
            request: None,
            response,
            status: 200,
            next: None,
        }
    }

    pub(in crate::forges::forge_config::tests) fn mutation(
        method: &'static str,
        path: &str,
        request: Option<Value>,
    ) -> Self {
        Self {
            method,
            path: path.to_string(),
            request,
            response: serde_json::json!({}),
            status: 200,
            next: None,
        }
    }

    pub(in crate::forges::forge_config::tests) fn with_response(mut self, response: Value) -> Self {
        self.response = response;
        self
    }

    pub(in crate::forges::forge_config::tests) fn with_status(mut self, status: u16) -> Self {
        self.status = status;
        self
    }

    pub(in crate::forges::forge_config::tests) fn with_next(mut self, path: &str) -> Self {
        self.next = Some(path.to_string());
        self
    }
}
