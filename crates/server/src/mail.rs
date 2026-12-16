//! Correo saliente. Sin SMTP configurado, los correos se escriben en el log.
//!
//! `SMTP_URL` admite `smtp://[usuario:clave@]servidor[:puerto]`. Por ahora la
//! conexión es sin cifrar (sirve para un relé local como Mailpit o Postfix).

use lettre::message::header::ContentType;
use lettre::message::Mailbox;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

#[derive(Clone)]
pub struct Mailer {
    transport: Option<AsyncSmtpTransport<Tokio1Executor>>,
    from: Mailbox,
}

fn transport_from_url(url: &str) -> anyhow::Result<AsyncSmtpTransport<Tokio1Executor>> {
    let rest = url
        .strip_prefix("smtp://")
        .ok_or_else(|| anyhow::anyhow!("SMTP_URL debe empezar por smtp://"))?;
    let rest = rest.trim_end_matches('/');
    let (creds, host_port) = match rest.rsplit_once('@') {
        Some((c, h)) => (Some(c), h),
        None => (None, rest),
    };
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>()?),
        None => (host_port, 25),
    };
    let mut builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host).port(port);
    if let Some(c) = creds {
        let (user, pass) = c.split_once(':').unwrap_or((c, ""));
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
