//! Correo saliente. Sin SMTP configurado, los correos se escriben en el log.
//!
//! `SMTP_URL` admite `smtps://usuario:clave@servidor[:puerto]`, siempre cifrado: TLS
//! directo en el puerto 465 y STARTTLS en los demás (587 si no se indica). Con
//! `smtp://` va sin cifrar y solo sirve para un relé local como Mailpit o Postfix.

use lettre::message::header::ContentType;
use lettre::message::Mailbox;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

#[derive(Clone)]
pub struct Mailer {
    transport: Option<AsyncSmtpTransport<Tokio1Executor>>,
    from: Mailbox,
}

/// `SMTP_URL` por partes.
struct Server<'a> {
    host: &'a str,
    port: u16,
    credentials: Option<(&'a str, &'a str)>,
    tls: bool,
}

fn parse_url(url: &str) -> anyhow::Result<Server<'_>> {
    let (rest, tls) = match (url.strip_prefix("smtps://"), url.strip_prefix("smtp://")) {
        (Some(rest), _) => (rest, true),
        (_, Some(rest)) => (rest, false),
        _ => anyhow::bail!("SMTP_URL debe empezar por smtps:// o smtp://"),
    };
    let rest = rest.trim_end_matches('/');
    let (credentials, host_port) = match rest.rsplit_once('@') {
        Some((c, h)) => (Some(c.split_once(':').unwrap_or((c, ""))), h),
        None => (None, rest),
    };
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>()?),
        None => (host_port, if tls { 587 } else { 25 }),
    };
    Ok(Server { host, port, credentials, tls })
}

fn transport_from_url(url: &str) -> anyhow::Result<AsyncSmtpTransport<Tokio1Executor>> {
    let server = parse_url(url)?;
    let builder = match (server.tls, server.port) {
        (true, 465) => AsyncSmtpTransport::<Tokio1Executor>::relay(server.host)?,
        (true, _) => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(server.host)?,
        (false, _) => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(server.host),
    };
    let mut builder = builder.port(server.port);
    if let Some((user, pass)) = server.credentials {
        builder = builder.credentials(Credentials::new(user.to_string(), pass.to_string()));
    }
    Ok(builder.build())
}

impl Mailer {
    pub fn new(smtp_url: Option<&str>, from: &str) -> anyhow::Result<Self> {
        let transport = match smtp_url {
            Some(url) => Some(transport_from_url(url)?),
            None => None,
        };
        Ok(Self { transport, from: from.parse()? })
    }

    /// Si hay con qué enviar. Sin SMTP, `send` solo escribe en el log.
    pub fn configured(&self) -> bool {
        self.transport.is_some()
    }

    /// Envía un correo de texto y dice si salió. El contenido solo va al log cuando
    /// no hay SMTP (desarrollo): puede traer enlaces de acceso.
    pub async fn send(&self, to: &str, subject: &str, body: &str) -> bool {
        let Some(transport) = &self.transport else {
            tracing::info!(%to, %subject, "correo (sin SMTP configurado):\n{body}");
            return true;
        };
        let to_box: Mailbox = match to.parse() {
            Ok(m) => m,
            Err(e) => {
                tracing::warn!(%to, error = %e, "dirección de correo inválida");
                return false;
            }
        };
        let message = match Message::builder().from(self.from.clone()).to(to_box).subject(subject).header(ContentType::TEXT_PLAIN).body(body.to_string()) {
            Ok(m) => m,
            Err(e) => {
                tracing::warn!(error = %e, "no se pudo armar el correo");
                return false;
            }
        };
        match transport.send(message).await {
            Ok(_) => true,
            Err(e) => {
                tracing::warn!(%to, %subject, error = %e, "no se pudo enviar el correo");
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypted_url_with_an_email_as_user() {
        let s = parse_url("smtps://ana@gmail.com:abcdefgh@smtp.gmail.com").unwrap();
        assert_eq!((s.host, s.port, s.tls), ("smtp.gmail.com", 587, true));
        assert_eq!(s.credentials, Some(("ana@gmail.com", "abcdefgh")));
        assert!(transport_from_url("smtps://ana@gmail.com:abcdefgh@smtp.gmail.com:465").is_ok());
        assert!(transport_from_url("smtps://ana@gmail.com:abcdefgh@smtp.gmail.com:587").is_ok());
    }

    #[test]
    fn local_relay_stays_unencrypted() {
        let s = parse_url("smtp://localhost:1025").unwrap();
        assert_eq!((s.host, s.port, s.tls, s.credentials), ("localhost", 1025, false, None));
        assert_eq!(parse_url("smtp://localhost").unwrap().port, 25);
        assert!(parse_url("gmail.com").is_err());
    }

    /// Conexión real y cifrada, sin iniciar sesión ni enviar nada.
    #[tokio::test]
    #[ignore = "necesita internet"]
    async fn gmail_accepts_the_encrypted_connection() {
        for port in [465, 587] {
            let t = transport_from_url(&format!("smtps://smtp.gmail.com:{port}")).unwrap();
            assert!(t.test_connection().await.unwrap());
        }
    }
}
