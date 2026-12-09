//! Cliente HTTP de la API de Bitbucket Cloud.
//!
//! - Autenticación Bearer con el token del usuario (cabecera marcada como sensible).
//! - Base URL fija (`https://api.bitbucket.org/2.0/`) y solo HTTPS.
//! - Sin redirecciones, con timeouts y un tope de tamaño de respuesta.
//! - Paginación segura: `next` se sigue solo si apunta a la misma API.
//! - Caché ETag por URL (`If-None-Match` → `304`).
//! - Sin reintentos: el backoff lo decide el poller.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::{self, HeaderMap, HeaderValue};
use secrecy::zeroize::Zeroizing;
use secrecy::{ExposeSecret, SecretString};
use serde::de::DeserializeOwned;
use url::Url;

use super::models::{ApiErrorBody, Page};
use crate::error::{AppError, AppResult};

/// Base de la API. Es la única a la que se envía el token.
pub const API_BASE: &str = "https://api.bitbucket.org/2.0/";
/// Máximo de páginas que se siguen en un listado.
pub const MAX_PAGES: usize = 50;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// Tope del cuerpo de una respuesta.
const MAX_BODY_BYTES: usize = 5 * 1024 * 1024;
/// Las respuestas más grandes que esto no se guardan en el caché ETag.
const MAX_CACHED_BODY_BYTES: usize = 1024 * 1024;
/// Entradas del caché ETag; al llenarse se vacía.
const MAX_CACHE_ENTRIES: usize = 256;
/// Bytes totales del caché ETag; al superarse se vacía.
const MAX_CACHE_TOTAL_BYTES: usize = 16 * 1024 * 1024;
/// Largo máximo de un mensaje de error de la API que se muestra al usuario.
const MAX_API_MESSAGE_CHARS: usize = 300;

/// Respuesta exitosa: cuerpo y cabeceras.
pub(crate) struct Fetched {
    pub body: Arc<[u8]>,
    pub headers: HeaderMap,
}

#[derive(Clone)]
struct CachedResponse {
    etag: HeaderValue,
    body: Arc<[u8]>,
}

/// Cliente de la API. Se crea uno por token: al cambiar el token se crea otro y el
/// caché se descarta junto con el anterior.
pub struct BitbucketClient {
    http: reqwest::Client,
    base: Url,
    cache: Mutex<HashMap<String, CachedResponse>>,
}

impl fmt::Debug for BitbucketClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BitbucketClient")
            .field("base", &self.base.as_str())
            .finish_non_exhaustive()
    }
}

impl BitbucketClient {
    /// Cliente contra la API real de Bitbucket Cloud.
    pub fn new(token: &SecretString) -> AppResult<Self> {
        let base = Url::parse(API_BASE).expect("API_BASE es una URL válida");
        Self::build(token, base, true, REQUEST_TIMEOUT)
    }

    /// Cliente contra un servidor de pruebas (HTTP en localhost).
    #[cfg(test)]
    pub(crate) fn for_tests(token: &SecretString, base: &str, timeout: Duration) -> Self {
        let base = Url::parse(base).expect("URL base de test válida");
        Self::build(token, base, false, timeout).expect("cliente de test")
    }

    fn build(
        token: &SecretString,
        base: Url,
        https_only: bool,
        timeout: Duration,
    ) -> AppResult<Self> {
        let bearer = Zeroizing::new(format!("Bearer {}", token.expose_secret()));
        let mut authorization = HeaderValue::from_str(&bearer)
            .map_err(|_| AppError::InvalidToken("tiene caracteres no permitidos"))?;
        authorization.set_sensitive(true);

        let mut headers = HeaderMap::new();
        headers.insert(header::AUTHORIZATION, authorization);
        headers.insert(header::ACCEPT, HeaderValue::from_static("application/json"));

        let http = reqwest::Client::builder()
            .default_headers(headers)
            .user_agent(concat!("pr-widget/", env!("CARGO_PKG_VERSION")))
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(timeout)
            .https_only(https_only)
            .build()
            .map_err(|err| AppError::Network(describe(&err)))?;

        Ok(Self {
            http,
            base,
            cache: Mutex::new(HashMap::new()),
        })
    }

    /// URL de un endpoint: la base más `segments`, codificados uno por uno (un `/`
    /// dentro de un segmento queda como `%2F`).
    pub(crate) fn url(&self, segments: &[&str]) -> Url {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .expect("la base es una URL http(s)")
            .pop_if_empty()
            .extend(segments);
        url
    }

    /// GET que deserializa el JSON de la respuesta, usando el caché ETag.
    pub(crate) async fn get_json<T: DeserializeOwned>(&self, url: &Url) -> AppResult<T> {
        let fetched = self.fetch(url, true).await?;
        parse_json(&fetched.body)
    }

    /// GET de un listado completo, siguiendo `next` de forma segura.
    pub(crate) async fn get_all_pages<T: DeserializeOwned>(&self, first: Url) -> AppResult<Vec<T>> {
        let mut items = Vec::new();
        let mut seen = HashSet::new();
        let mut next = Some(first);
        let mut pages = 0;

        while let Some(url) = next.take() {
            pages += 1;
            if pages > MAX_PAGES {
                return Err(AppError::InvalidResponse(format!(
                    "el listado tiene más de {MAX_PAGES} páginas"
                )));
            }
            if !seen.insert(url.as_str().to_owned()) {
                return Err(AppError::InvalidResponse(
                    "la paginación repite una página".to_owned(),
                ));
            }
            let page: Page<T> = self.get_json(&url).await?;
            items.extend(page.values);
            next = page.next.map(|raw| self.validate_next(&raw)).transpose()?;
        }
        Ok(items)
    }

    /// Valida la URL `next` de una página: mismo esquema, host y puerto que la base, path
    /// dentro de la base y sin credenciales. Así el token nunca sale hacia otro host.
    pub(crate) fn validate_next(&self, raw: &str) -> AppResult<Url> {
        let outside = || {
            AppError::InvalidResponse(
                "la paginación apunta fuera de la API de Bitbucket".to_owned(),
            )
        };
        let url = Url::parse(raw).map_err(|_| outside())?;
        let same_origin = url.scheme() == self.base.scheme()
            && url.host_str() == self.base.host_str()
            && url.port_or_known_default() == self.base.port_or_known_default();
        let inside_base = url.path().starts_with(self.base.path());
        let without_credentials = url.username().is_empty() && url.password().is_none();
        if same_origin && inside_base && without_credentials {
            Ok(url)
        } else {
            Err(outside())
        }
    }

    /// GET con el mapeo de errores. Con `use_cache`, reenvía el ETag guardado y ante un
    /// `304` devuelve el cuerpo en caché.
    pub(crate) async fn fetch(&self, url: &Url, use_cache: bool) -> AppResult<Fetched> {
        let key = url.as_str().to_owned();
        let cached = if use_cache {
            self.lock_cache().get(&key).cloned()
        } else {
            None
        };

        let mut request = self.http.get(url.clone());
        if let Some(cached) = &cached {
            request = request.header(header::IF_NONE_MATCH, cached.etag.clone());
        }
        let mut response = request.send().await.map_err(map_reqwest_error)?;
        let status = response.status();
        let headers = response.headers().clone();

        if status == StatusCode::NOT_MODIFIED
            && let Some(cached) = cached
        {
            return Ok(Fetched {
                body: cached.body,
                headers,
            });
        }

        let body = read_body(&mut response).await?;
        if !status.is_success() {
            return Err(error_for_status(status, &headers, &body));
        }

        let body: Arc<[u8]> = Arc::from(body);
        if use_cache {
            self.store_in_cache(key, headers.get(header::ETAG), &body);
        }
        Ok(Fetched { body, headers })
    }

    fn store_in_cache(&self, key: String, etag: Option<&HeaderValue>, body: &Arc<[u8]>) {
        let mut cache = self.lock_cache();
        match etag {
            Some(etag) if body.len() <= MAX_CACHED_BODY_BYTES => {
                cache.remove(&key);
                let cached_bytes: usize = cache.values().map(|cached| cached.body.len()).sum();
                if cache.len() >= MAX_CACHE_ENTRIES
                    || cached_bytes + body.len() > MAX_CACHE_TOTAL_BYTES
                {
                    cache.clear();
                }
                cache.insert(
                    key,
                    CachedResponse {
                        etag: etag.clone(),
                        body: Arc::clone(body),
                    },
                );
            }
            _ => {
                cache.remove(&key);
            }
        }
    }

    fn lock_cache(&self) -> MutexGuard<'_, HashMap<String, CachedResponse>> {
        self.cache.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(test)]
    pub(crate) fn cache_len(&self) -> usize {
        self.lock_cache().len()
    }

    #[cfg(test)]
    fn cache_bytes(&self) -> usize {
        self.lock_cache()
            .values()
            .map(|cached| cached.body.len())
            .sum()
    }
}

/// Deserializa un cuerpo JSON de la API.
pub(crate) fn parse_json<T: DeserializeOwned>(body: &[u8]) -> AppResult<T> {
    serde_json::from_slice(body)
        .map_err(|err| AppError::InvalidResponse(format!("JSON inesperado ({err})")))
}

/// Lee el cuerpo cortando en [`MAX_BODY_BYTES`].
async fn read_body(response: &mut reqwest::Response) -> AppResult<Vec<u8>> {
    let too_large = || AppError::InvalidResponse("la respuesta es demasiado grande".to_owned());
    if response
        .content_length()
        .is_some_and(|length| length > MAX_BODY_BYTES as u64)
    {
        return Err(too_large());
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(map_reqwest_error)? {
        if body.len() + chunk.len() > MAX_BODY_BYTES {
            return Err(too_large());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// Convierte un status no exitoso en el error correspondiente.
pub(crate) fn error_for_status(status: StatusCode, headers: &HeaderMap, body: &[u8]) -> AppError {
    let message = |default: &str| api_error_message(body).unwrap_or_else(|| default.to_owned());
    match status.as_u16() {
        400 => AppError::BadRequest(message("consulta inválida")),
        401 => AppError::Unauthorized(message("faltan credenciales válidas")),
        403 => AppError::Forbidden(message("acceso denegado")),
        404 => AppError::NotFound(message("recurso inexistente")),
        429 => AppError::RateLimited {
            retry_after_secs: retry_after_secs(headers),
        },
        code @ 500..=599 => AppError::Server(code),
        code => AppError::UnexpectedStatus(code),
    }
}

/// `error.message` del cuerpo de error de la API, recortado.
fn api_error_message(body: &[u8]) -> Option<String> {
    let parsed: ApiErrorBody = serde_json::from_slice(body).ok()?;
    let message = parsed.error.message.trim();
    if message.is_empty() {
        return None;
    }
    Some(message.chars().take(MAX_API_MESSAGE_CHARS).collect())
}

/// `Retry-After` en segundos. La forma de fecha HTTP no se interpreta.
fn retry_after_secs(headers: &HeaderMap) -> Option<u64> {
    headers
        .get(header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()
}

fn map_reqwest_error(err: reqwest::Error) -> AppError {
    if err.is_timeout() {
        AppError::Timeout
    } else {
        AppError::Network(describe(&err.without_url()))
    }
}

/// El error y sus causas en una línea (`a: b: c`).
fn describe(err: &dyn std::error::Error) -> String {
    let mut text = err.to_string();
    let mut source = err.source();
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

    const TOKEN: &str = "token-de-prueba-123";

    fn token() -> SecretString {
        SecretString::from(TOKEN)
    }

    fn client(server: &MockServer) -> BitbucketClient {
        BitbucketClient::for_tests(
            &token(),
            &format!("{}/2.0/", server.uri()),
            Duration::from_secs(5),
        )
    }

    #[derive(Debug, serde::Deserialize, PartialEq)]
    struct Item {
        n: u32,
    }

    #[test]
    fn el_cliente_real_apunta_a_la_api_de_bitbucket() {
        let client = BitbucketClient::new(&token()).unwrap();

        assert_eq!(
            client.url(&["user"]).as_str(),
            "https://api.bitbucket.org/2.0/user"
        );
    }

    #[test]
    fn el_debug_del_cliente_no_muestra_el_token() {
        let client = BitbucketClient::new(&token()).unwrap();

        assert!(!format!("{client:?}").contains(TOKEN));
    }

    #[test]
    fn url_codifica_cada_segmento() {
        let client = BitbucketClient::new(&token()).unwrap();

        let url = client.url(&["repositories", "a/b", "{0000}", "x y"]);

        assert_eq!(
            url.as_str(),
            "https://api.bitbucket.org/2.0/repositories/a%2Fb/%7B0000%7D/x%20y"
        );
    }

    #[test]
    fn validate_next_solo_acepta_la_misma_api() {
        let client = BitbucketClient::new(&token()).unwrap();
        let ok = "https://api.bitbucket.org/2.0/repositories/acme?page=2";
        assert!(client.validate_next(ok).is_ok());

        for raw in [
            "https://evil.example/2.0/repositories/acme?page=2",
            "http://api.bitbucket.org/2.0/repositories/acme?page=2",
            "https://api.bitbucket.org:8443/2.0/repositories/acme",
            "https://api.bitbucket.org/1.0/repositories/acme",
            "https://api.bitbucket.org/2.0/../internal",
            "https://api.bitbucket.org/2.0/%2e%2e/internal",
            "https://user:pass@api.bitbucket.org/2.0/repositories/acme",
            "https://api.bitbucket.org.evil.example/2.0/x",
            "/2.0/repositories/acme?page=2",
            "no es una url",
        ] {
            let err = client.validate_next(raw).unwrap_err();
            assert_eq!(err.code(), "invalid_response", "{raw}");
        }
    }

    #[tokio::test]
    async fn envia_bearer_accept_y_user_agent() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/2.0/user"))
            .and(header("authorization", "Bearer token-de-prueba-123"))
            .and(header("accept", "application/json"))
            .and(header(
                "user-agent",
                concat!("pr-widget/", env!("CARGO_PKG_VERSION")),
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"n": 1})))
            .expect(1)
            .mount(&server)
            .await;
        let client = client(&server);

        let item: Item = client.get_json(&client.url(&["user"])).await.unwrap();

        assert_eq!(item, Item { n: 1 });
    }

    #[tokio::test]
    async fn sigue_next_hasta_la_ultima_pagina() {
        let server = MockServer::start().await;
        let next = format!("{}/2.0/items?page=2", server.uri());
        Mock::given(path("/2.0/items"))
            .and(wiremock::matchers::query_param("page", "2"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"values": [{"n": 3}]})),
            )
            .mount(&server)
            .await;
        Mock::given(path("/2.0/items"))
            .and(wiremock::matchers::query_param_is_missing("page"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(
                    serde_json::json!({"values": [{"n": 1}, {"n": 2}], "next": next}),
                ),
            )
            .mount(&server)
            .await;
        let client = client(&server);

        let items: Vec<Item> = client.get_all_pages(client.url(&["items"])).await.unwrap();

        assert_eq!(items, vec![Item { n: 1 }, Item { n: 2 }, Item { n: 3 }]);
    }

    #[tokio::test]
    async fn no_sigue_next_hacia_otro_host() {
        let server = MockServer::start().await;
        Mock::given(path("/2.0/items"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "values": [{"n": 1}],
                "next": "https://evil.example/2.0/items?page=2"
            })))
            .expect(1)
            .mount(&server)
            .await;
        let client = client(&server);

        let err = client
            .get_all_pages::<Item>(client.url(&["items"]))
            .await
            .unwrap_err();

        assert_eq!(err.code(), "invalid_response");
    }

    #[tokio::test]
    async fn corta_la_paginacion_circular() {
        let server = MockServer::start().await;
        let same = format!("{}/2.0/items", server.uri());
        Mock::given(path("/2.0/items"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"values": [], "next": same})),
            )
            .expect(1)
            .mount(&server)
            .await;
        let client = client(&server);

        let err = client
            .get_all_pages::<Item>(client.url(&["items"]))
            .await
            .unwrap_err();

        assert_eq!(err.code(), "invalid_response");
    }

    /// Responde siempre con un `next` a la página siguiente (listado infinito).
    struct EndlessPages(String);

    impl Respond for EndlessPages {
        fn respond(&self, request: &Request) -> ResponseTemplate {
            let page: u32 = request
                .url
                .query_pairs()
                .find(|(key, _)| key == "page")
                .and_then(|(_, value)| value.parse().ok())
                .unwrap_or(1);
            ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "values": [{"n": page}],
                "next": format!("{}/2.0/items?page={}", self.0, page + 1)
            }))
        }
    }

    #[tokio::test]
    async fn corta_en_el_maximo_de_paginas() {
        let server = MockServer::start().await;
        Mock::given(path("/2.0/items"))
            .respond_with(EndlessPages(server.uri()))
            .expect(MAX_PAGES as u64)
            .mount(&server)
            .await;
        let client = client(&server);

        let err = client
            .get_all_pages::<Item>(client.url(&["items"]))
            .await
            .unwrap_err();

        assert_eq!(err.code(), "invalid_response");
    }

    async fn error_for(template: ResponseTemplate) -> AppError {
        let server = MockServer::start().await;
        Mock::given(path("/2.0/x"))
            .respond_with(template)
            .mount(&server)
            .await;
        let client = client(&server);
        client
            .get_json::<Item>(&client.url(&["x"]))
            .await
            .unwrap_err()
    }

    fn api_error(message: &str) -> serde_json::Value {
        serde_json::json!({"type": "error", "error": {"message": message}})
    }

    #[tokio::test]
    async fn mapea_401_con_y_sin_mensaje() {
        let err = error_for(
            ResponseTemplate::new(401)
                .set_body_json(api_error("Token is invalid, expired, or not supported")),
        )
        .await;
        assert_eq!(err.code(), "unauthorized");
        assert!(err.to_string().contains("Token is invalid"));

        let err = error_for(ResponseTemplate::new(401)).await;
        assert_eq!(err.code(), "unauthorized");
        assert!(err.to_string().contains("faltan credenciales válidas"));
    }

    #[tokio::test]
    async fn mapea_los_demas_status() {
        let cases = [
            (
                ResponseTemplate::new(400).set_body_json(api_error("Invalid pagelen")),
                "bad_request",
            ),
            (ResponseTemplate::new(403), "forbidden"),
            (
                ResponseTemplate::new(404).set_body_json(api_error("no existe")),
                "not_found",
            ),
            (ResponseTemplate::new(500), "server_error"),
            (ResponseTemplate::new(503), "server_error"),
            (ResponseTemplate::new(418), "unexpected_status"),
        ];
        for (template, code) in cases {
            assert_eq!(error_for(template).await.code(), code);
        }
    }

    #[tokio::test]
    async fn mapea_429_con_retry_after() {
        let err = error_for(ResponseTemplate::new(429).insert_header("retry-after", "120")).await;
        assert!(matches!(
            err,
            AppError::RateLimited {
                retry_after_secs: Some(120)
            }
        ));

        let err = error_for(
            ResponseTemplate::new(429)
                .insert_header("retry-after", "Wed, 09 Dec 2026 10:00:00 GMT"),
        )
        .await;
        assert!(matches!(
            err,
            AppError::RateLimited {
                retry_after_secs: None
            }
        ));
    }

    #[tokio::test]
    async fn no_sigue_redirecciones() {
        let server = MockServer::start().await;
        Mock::given(path("/2.0/x"))
            .respond_with(
                ResponseTemplate::new(302).insert_header("location", "https://evil.example/"),
            )
            .expect(1)
            .mount(&server)
            .await;
        let client = client(&server);

        let err = client
            .get_json::<Item>(&client.url(&["x"]))
            .await
            .unwrap_err();

        assert!(matches!(err, AppError::UnexpectedStatus(302)));
    }

    #[tokio::test]
    async fn reenvia_el_etag_y_usa_el_cache_con_304() {
        let server = MockServer::start().await;
        Mock::given(path("/2.0/x"))
            .and(header("if-none-match", "\"v1\""))
            .respond_with(ResponseTemplate::new(304))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(path("/2.0/x"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("etag", "\"v1\"")
                    .set_body_json(serde_json::json!({"n": 5})),
            )
            .expect(1)
            .mount(&server)
            .await;
        let client = client(&server);
        let url = client.url(&["x"]);

        let first: Item = client.get_json(&url).await.unwrap();
        let second: Item = client.get_json(&url).await.unwrap();

        assert_eq!(first, Item { n: 5 });
        assert_eq!(second, Item { n: 5 });
        assert_eq!(client.cache_len(), 1);
    }

    #[tokio::test]
    async fn un_304_sin_cache_es_un_status_inesperado() {
        let err = error_for(ResponseTemplate::new(304)).await;

        assert!(matches!(err, AppError::UnexpectedStatus(304)));
    }

    #[test]
    fn el_cache_respeta_el_tope_de_bytes() {
        let client = BitbucketClient::new(&token()).unwrap();
        let etag = HeaderValue::from_static("\"v1\"");
        let body: Arc<[u8]> = Arc::from(vec![0_u8; MAX_CACHED_BODY_BYTES]);
        let entries = MAX_CACHE_TOTAL_BYTES / MAX_CACHED_BODY_BYTES + 5;

        for i in 0..entries {
            client.store_in_cache(format!("https://x/{i}"), Some(&etag), &body);
            assert!(client.cache_bytes() <= MAX_CACHE_TOTAL_BYTES);
        }
        // Reemplazar una entrada existente no duplica sus bytes.
        client.store_in_cache(format!("https://x/{}", entries - 1), Some(&etag), &body);

        assert!(client.cache_bytes() <= MAX_CACHE_TOTAL_BYTES);
        assert!(client.cache_len() >= 1);
    }

    #[tokio::test]
    async fn sin_etag_no_guarda_en_cache() {
        let server = MockServer::start().await;
        Mock::given(path("/2.0/x"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"n": 1})))
            .mount(&server)
            .await;
        let client = client(&server);

        let _: Item = client.get_json(&client.url(&["x"])).await.unwrap();

        assert_eq!(client.cache_len(), 0);
    }

    #[tokio::test]
    async fn rechaza_respuestas_demasiado_grandes() {
        let err =
            error_for(ResponseTemplate::new(200).set_body_bytes(vec![b' '; MAX_BODY_BYTES + 1]))
                .await;

        assert_eq!(err.code(), "invalid_response");
    }

    #[tokio::test]
    async fn json_inesperado_es_invalid_response() {
        let err = error_for(ResponseTemplate::new(200).set_body_string("<html>")).await;

        assert_eq!(err.code(), "invalid_response");
    }

    #[tokio::test]
    async fn timeout_y_falta_de_conexion() {
        let server = MockServer::start().await;
        Mock::given(path("/2.0/x"))
            .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(3)))
            .mount(&server)
            .await;
        let slow = BitbucketClient::for_tests(
            &token(),
            &format!("{}/2.0/", server.uri()),
            Duration::from_millis(300),
        );
        let err = slow.get_json::<Item>(&slow.url(&["x"])).await.unwrap_err();
        assert!(matches!(err, AppError::Timeout));

        // Puerto libre en el que nadie escucha.
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let offline = BitbucketClient::for_tests(
            &token(),
            &format!("http://127.0.0.1:{port}/2.0/"),
            Duration::from_secs(5),
        );
        let err = offline
            .get_json::<Item>(&offline.url(&["x"]))
            .await
            .unwrap_err();
        assert_eq!(err.code(), "network");
        assert!(!err.to_string().contains(TOKEN));
    }
}
