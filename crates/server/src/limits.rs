//! Tope de intentos, para que nadie pruebe contraseñas sin freno. Se lleva en memoria:
//! hay un solo servidor, y al reiniciarlo se empieza de cero.

use std::collections::HashMap;
use std::convert::Infallible;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::request::Parts;
use axum::http::HeaderMap;

use crate::error::{AppError, AppResult};

const MINUTE: Duration = Duration::from_secs(60);
const QUARTER: Duration = Duration::from_secs(15 * 60);
const HOUR: Duration = Duration::from_secs(60 * 60);
/// A partir de aquí se sacan los que ya vencieron.
const CROWDED: usize = 10_000;

struct Window {
    ends: Instant,
    count: u32,
}

#[derive(Clone, Default)]
pub struct Limits(Arc<Mutex<HashMap<String, Window>>>);

impl Limits {
    fn windows(&self) -> MutexGuard<'_, HashMap<String, Window>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Cuenta un intento y dice si todavía cabe.
    fn hit(&self, key: String, max: u32, length: Duration, now: Instant) -> bool {
        let mut windows = self.windows();
        if windows.len() >= CROWDED {
            windows.retain(|_, w| w.ends > now);
        }
        let w = windows.entry(key).or_insert(Window { ends: now + length, count: 0 });
        if w.ends <= now {
            *w = Window { ends: now + length, count: 0 };
        }
        w.count = w.count.saturating_add(1);
        w.count <= max
    }

    fn check(&self, key: String, max: u32, length: Duration) -> AppResult<()> {
        if self.hit(key, max, length, Instant::now()) {
            Ok(())
        } else {
            Err(AppError::TooMany)
        }
    }

    fn give_back(&self, key: &str) {
        if let Some(w) = self.windows().get_mut(key) {
            w.count = w.count.saturating_sub(1);
        }
    }

    /// Se cuenta antes de mirar la contraseña: así no sirve mandar muchas a la vez.
    /// El tope por correo es alto, para que otra persona no pueda dejar a alguien por fuera.
    pub fn login(&self, client: &Client, email: &str) -> AppResult<()> {
        let email = normal(email);
        if let Some(ip) = &client.0 {
            self.check(format!("login ip {ip}"), 30, QUARTER)?;
            self.check(format!("login {ip} {email}"), 8, QUARTER)?;
        }
        self.check(format!("login {email}"), 100, HOUR)
    }

    /// Los que entran bien no gastan intentos.
    pub fn login_ok(&self, client: &Client, email: &str) {
        let email = normal(email);
        if let Some(ip) = &client.0 {
            self.give_back(&format!("login ip {ip}"));
            self.windows().remove(&format!("login {ip} {email}"));
        }
        self.give_back(&format!("login {email}"));
    }

    pub fn register(&self, client: &Client) -> AppResult<()> {
        match &client.0 {
            Some(ip) => self.check(format!("register {ip}"), 20, HOUR),
            None => Ok(()),
        }
    }

    pub fn forgot(&self, client: &Client, email: &str) -> AppResult<()> {
        if let Some(ip) = &client.0 {
            self.check(format!("forgot ip {ip}"), 20, HOUR)?;
        }
        self.check(format!("forgot {}", normal(email)), 5, HOUR)
    }

    /// La contraseña actual, que se pide con la sesión abierta.
    pub fn password(&self, user: uuid::Uuid) -> AppResult<()> {
        self.check(format!("password {user}"), 10, QUARTER)
    }

    pub fn password_ok(&self, user: uuid::Uuid) {
        self.give_back(&format!("password {user}"));
    }

    /// Tope por minuto para una clave API: 120 lecturas o 60 escrituras.
    pub fn api(&self, key_id: uuid::Uuid, write: bool) -> AppResult<()> {
        if write {
            self.check(format!("api write {key_id}"), 60, MINUTE)
        } else {
            self.check(format!("api read {key_id}"), 120, MINUTE)
        }
    }
}

fn normal(email: &str) -> String {
    email.trim().to_lowercase().chars().take(200).collect()
}

/// De dónde viene la petición. Vacío si el proxy no lo dice: todos los visitantes
/// parecerían el mismo, y unos bloquearían a los otros.
pub struct Client(Option<String>);

impl<S: Send + Sync> FromRequestParts<S> for Client {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Infallible> {
        let peer = parts.extensions.get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip());
        Ok(Self(peer.and_then(|peer| address(peer, &parts.headers)).map(group)))
    }
}

/// Solo se le cree la cabecera a un proxy de la red propia, y solo lo último, que es lo
/// que él agrega: lo anterior lo escribe quien hace la petición.
fn address(peer: IpAddr, headers: &HeaderMap) -> Option<IpAddr> {
    let peer = peer.to_canonical();
    let near = match peer {
        IpAddr::V4(ip) => ip.is_loopback() || ip.is_private(),
        IpAddr::V6(ip) => ip.is_loopback() || ip.is_unique_local(),
    };
    if !near {
        return Some(peer);
    }
    let last = headers.get_all("x-forwarded-for").iter().next_back()?;
    let ip: IpAddr = last.to_str().ok()?.rsplit(',').next()?.trim().parse().ok()?;
    Some(ip.to_canonical())
}

/// En IPv6 cada conexión recibe una red /64 entera: cuenta como una sola.
fn group(ip: IpAddr) -> String {
    match ip {
        IpAddr::V4(ip) => ip.to_string(),
        IpAddr::V6(ip) => Ipv6Addr::from(u128::from(ip) >> 64 << 64).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client(ip: &str) -> Client {
        Client(Some(ip.into()))
    }

    fn forwarded(values: &[&str]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for v in values {
            headers.append("x-forwarded-for", v.parse().unwrap());
        }
        headers
    }

    #[test]
    fn blocks_after_eight_wrong_passwords() {
        let limits = Limits::default();
        let here = client("203.0.113.1");
        for _ in 0..8 {
            assert!(limits.login(&here, "ana@example.com").is_ok());
        }
        assert!(limits.login(&here, " ANA@example.com").is_err());
        // Desde otro lado sí puede entrar.
        assert!(limits.login(&client("203.0.113.2"), "ana@example.com").is_ok());
    }

    #[test]
    fn right_passwords_do_not_count() {
        let limits = Limits::default();
        let here = client("203.0.113.1");
        for _ in 0..200 {
            assert!(limits.login(&here, "ana@example.com").is_ok());
            limits.login_ok(&here, "ana@example.com");
        }
    }

    #[test]
    fn many_emails_from_one_place_and_one_email_from_many() {
        let limits = Limits::default();
        let here = client("203.0.113.1");
        let blocked = (0..31).filter(|i| limits.login(&here, &format!("{i}@example.com")).is_err()).count();
        assert_eq!(blocked, 1);
        let blocked = (0..101).filter(|i| limits.login(&client(&format!("ip{i}")), "x@example.com").is_err()).count();
        assert_eq!(blocked, 1);
    }

    #[test]
    fn opens_again_when_the_window_ends() {
        let limits = Limits::default();
        let now = Instant::now();
        assert!(limits.hit("a".into(), 1, HOUR, now));
        assert!(!limits.hit("a".into(), 1, HOUR, now));
        assert!(limits.hit("a".into(), 1, HOUR, now + HOUR));
    }

    #[test]
    fn trusts_only_what_the_proxy_adds() {
        let proxy: IpAddr = "172.18.0.1".parse().unwrap();
        let visitor: IpAddr = "203.0.113.9".parse().unwrap();
        assert_eq!(address(proxy, &forwarded(&["1.1.1.1, 203.0.113.9"])), Some(visitor));
        assert_eq!(address(proxy, &forwarded(&["1.1.1.1", "203.0.113.9"])), Some(visitor));
        assert_eq!(address(proxy, &HeaderMap::new()), None);
        assert_eq!(address(visitor, &forwarded(&["1.1.1.1"])), Some(visitor));
        assert_eq!(group("2001:db8:1:2:3:4:5:6".parse().unwrap()), "2001:db8:1:2::");
    }

    #[test]
    fn api_key_limits_reads_and_writes_separately() {
        let limits = Limits::default();
        let key = uuid::Uuid::now_v7();
        for _ in 0..60 {
            assert!(limits.api(key, true).is_ok());
        }
        assert!(limits.api(key, true).is_err());
        // Las lecturas llevan su propio cupo.
        for _ in 0..120 {
            assert!(limits.api(key, false).is_ok());
        }
        assert!(limits.api(key, false).is_err());
    }
}
