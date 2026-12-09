use reqwest::{Client, Method};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use super_debate_protocol::ApiErrorBody;

pub fn client() -> Result<Client, String> {
    Client::builder()
        .user_agent(concat!("SuperDebate/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(std::time::Duration::from_secs(12))
        .timeout(std::time::Duration::from_secs(25))
        .build()
        .map_err(|error| error.to_string())
}

pub async fn request<T: DeserializeOwned>(
    client: &Client,
    method: Method,
    base_url: &str,
    endpoint: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> Result<T, String> {
    let url = format!("{}{}", base_url.trim_end_matches('/'), endpoint);
    let mut request = client.request(method, url);
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.map_err(|error| {
        if error.is_connect() {
            "Kunne ikke oprette forbindelse til serveren. Kontrollér serveradressen og prøv igen.".to_owned()
        } else if error.is_timeout() {
            "Serveren svarede ikke i tide. Prøv igen.".to_owned()
        } else {
            error.to_string()
        }
    })?;
    let status = response.status();
    let body = response.bytes().await.map_err(|error| error.to_string())?;
    if !status.is_success() {
        if let Ok(api_error) = serde_json::from_slice::<ApiErrorBody>(&body) {
            return Err(api_error.error);
        }
        return Err(format!("Serveren returnerede HTTP {status}."));
    }
    if body.is_empty() {
        return serde_json::from_slice(b"null").map_err(|error| error.to_string());
    }
    serde_json::from_slice(&body).map_err(|error| format!("Ugyldigt svar fra serveren: {error}"))
}

pub fn json_body<T: Serialize>(value: &T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|error| error.to_string())
}
