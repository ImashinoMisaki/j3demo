use std::{error::Error as StdError, time::Duration};

use reqwest::Client;
use serde::Serialize;

use crate::types::{
    BackendAuthResponse, BackendJavaApplicationDetailResponse, BackendJavaArtifactResolveResponse,
    ClientAuthResponse, JavaArtifactResolveRequestItem, JavaArtifactResolveRequestPayload,
    ResolvedArtifactCandidate,
};

pub(crate) fn build_http_client(timeout: Duration) -> Result<Client, String> {
    let connect_timeout = timeout.min(Duration::from_secs(15));
    Client::builder()
        .timeout(timeout)
        .connect_timeout(connect_timeout)
        .user_agent("jvmsense3-tauri-client/0.1.0")
        .no_gzip()
        .no_brotli()
        .no_zstd()
        .no_deflate()
        .build()
        .map_err(|error| format!("failed to build HTTP client: {error}"))
}

pub(crate) async fn post_auth_request<T: Serialize>(
    backend_url: &str,
    action: &str,
    payload: &T,
) -> Result<ClientAuthResponse, String> {
    let backend_url = crate::normalize_backend_url(backend_url);
    let endpoint = format!("{backend_url}/api/auth/{action}");
    let client = build_http_client(Duration::from_secs(10))?;

    let response = client
        .post(&endpoint)
        .json(payload)
        .send()
        .await
        .map_err(|error| {
            format_reqwest_transport_error("failed to reach backend", &endpoint, &error)
        })?;

    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| format!("failed to read backend response: {error}"))?;

    if !status.is_success() {
        let message = extract_backend_error_message(&body);
        if message.is_empty() {
            return Err(format!("{action} request failed with status {status}"));
        }
        return Err(format!(
            "{action} request failed with status {status}: {message}"
        ));
    }

    let backend_response: BackendAuthResponse = serde_json::from_str(&body)
        .map_err(|error| format!("failed to decode backend auth response: {error}"))?;

    Ok(ClientAuthResponse {
        backend_url,
        token: backend_response.token,
        token_type: backend_response.token_type,
        expires_at: backend_response.expires_at,
        user: backend_response.user,
    })
}

pub(crate) async fn fetch_java_application_detail(
    backend_url: &str,
    token: &str,
    token_type: &str,
    application_id: i64,
) -> Result<BackendJavaApplicationDetailResponse, String> {
    let client = build_http_client(crate::LAUNCH_TIMEOUT)?;
    let backend_url = crate::normalize_backend_url(backend_url);
    let endpoint = format!("{backend_url}/api/developer/java-applications/{application_id}");
    let response = client
        .get(&endpoint)
        .header("Authorization", format!("{token_type} {token}"))
        .send()
        .await
        .map_err(|error| {
            format_reqwest_transport_error("failed to fetch application detail", &endpoint, &error)
        })?;

    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| format!("failed to read application detail response: {error}"))?;

    if !status.is_success() {
        let message = extract_backend_error_message(&body);
        if message.is_empty() {
            return Err(format!(
                "application detail request failed with status {status}"
            ));
        }
        return Err(format!(
            "application detail request failed with status {status}: {message}"
        ));
    }

    serde_json::from_str(&body)
        .map_err(|error| format!("failed to decode application detail response: {error}"))
}

pub(crate) async fn post_java_artifact_resolve_request(
    backend_url: &str,
    token: &str,
    token_type: &str,
    artifacts: &[ResolvedArtifactCandidate],
) -> Result<Vec<BackendJavaArtifactResolveResponse>, String> {
    let backend_url = crate::normalize_backend_url(backend_url);
    let endpoint = format!("{backend_url}/api/developer/java-artifacts/resolve");
    let client = build_http_client(Duration::from_secs(30))?;
    let payload = JavaArtifactResolveRequestPayload {
        artifacts: artifacts
            .iter()
            .map(|artifact| JavaArtifactResolveRequestItem {
                file_name: artifact.file_name.clone(),
                sha256: artifact.raw_sha256.clone(),
                size_bytes: artifact.raw_size_bytes,
                artifact_kind: artifact.artifact_kind.request_header_value().to_owned(),
            })
            .collect(),
    };

    let response = client
        .post(&endpoint)
        .header("Authorization", format!("{token_type} {token}"))
        .json(&payload)
        .send()
        .await
        .map_err(|error| {
            format_reqwest_transport_error("failed to resolve artifact hashes", &endpoint, &error)
        })?;

    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| format!("failed to read artifact resolve response: {error}"))?;

    if !status.is_success() {
        let message = extract_backend_error_message(&body);
        if message.is_empty() {
            return Err(format!("artifact resolve failed with status {status}"));
        }
        return Err(format!(
            "artifact resolve failed with status {status}: {message}"
        ));
    }

    serde_json::from_str(&body)
        .map_err(|error| format!("failed to decode artifact resolve response: {error}"))
}

pub(crate) fn extract_backend_error_message(body: &str) -> String {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    serde_json::from_str::<serde_json::Value>(trimmed)
        .ok()
        .and_then(|value| {
            value
                .get("error")
                .and_then(|error| error.get("message"))
                .and_then(|message| message.as_str())
                .map(ToOwned::to_owned)
        })
        .unwrap_or_else(|| trimmed.to_owned())
}

pub(crate) fn format_reqwest_transport_error(
    context: &str,
    endpoint: &str,
    error: &reqwest::Error,
) -> String {
    let mut segments = vec![format!("{context}: {error}")];

    if error.is_connect() {
        segments.push("kind=connect".to_owned());
    }

    if error.is_timeout() {
        segments.push("kind=timeout".to_owned());
    }

    segments.push(format!(
        "url={}",
        error.url().map_or(endpoint, reqwest::Url::as_str)
    ));

    let source_chain = collect_error_chain(error);
    if !source_chain.is_empty() {
        segments.push(format!("source={source_chain}"));
    }

    segments.join(" | ")
}

fn collect_error_chain(error: &dyn StdError) -> String {
    let mut chain = Vec::new();
    let mut source = error.source();

    while let Some(next) = source {
        chain.push(next.to_string());
        source = next.source();
    }

    chain.join(" -> ")
}
