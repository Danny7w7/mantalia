# Despliegue en VPS con Docker

Mantalia corre en un solo contenedor (binario Rust + estáticos + panel React compilado en `/panel/`) y se conecta al contenedor de **PostgreSQL que ya tienes arriba** (por ejemplo, el de SoplaX), sin levantar otra imagen de base de datos.

Las migraciones SQL están embebidas en el binario y se aplican automáticamente al iniciar el contenedor.

---

## 1. Identificar el contenedor y la red de PostgreSQL (SoplaX)

En el VPS, revisa cómo se llama el contenedor de Postgres y a qué red Docker pertenece:

```bash
docker ps --format "table {{.Names}}\t{{.Image}}\t{{.Status}}"
docker inspect <nombre-contenedor-postgres> --format '{{range $k, $v := .NetworkSettings.Networks}}{{$k}} {{end}}'
```

Anota:
- **Nombre de la red** (ej. `soplax_default`).
- **Nombre del servicio o contenedor** en esa red (ej. `postgres` o `soplax-postgres`).

---

## 2. Crear la base de datos y el usuario de Mantalia

Mantalia usa **Row Level Security (`FORCE ROW LEVEL SECURITY`)** para aislar cada cuenta. Es importante crear un rol **sin superusuario ni `BYPASSRLS`** (si usas `postgres`, se saltaría las políticas RLS):

```bash
docker exec -it <nombre-contenedor-postgres> psql -U postgres -c "CREATE ROLE mantalia LOGIN PASSWORD 'CAMBIA_ESTA_CLAVE' NOSUPERUSER NOCREATEDB NOCREATEROLE NOBYPASSRLS;"
docker exec -it <nombre-contenedor-postgres> psql -U postgres -c "CREATE DATABASE mantalia OWNER mantalia;"
```

---

## 3. Configurar `.env` en el VPS

Copia `.env.example` a `.env` y ajusta las variables para producción:

```env
DATABASE_URL=postgres://mantalia:CAMBIA_ESTA_CLAVE@<host-postgres>:5432/mantalia
BASE_URL=https://mantalia.tudominio.com
POSTGRES_NETWORK=<red-de-soplax>
MANTALIA_BIND=127.0.0.1
MANTALIA_PORT=3000

# Sin SMTP no llegan las invitaciones, los avisos ni la recuperación de contraseña:
# quedan solo en los logs.
# Gratis con Gmail: crea una contraseña de aplicación (https://myaccount.google.com/apppasswords)
# y escríbela sin espacios. MAIL_FROM debe llevar ese mismo correo.
SMTP_URL=smtps://TU_CORREO@gmail.com:CLAVE_DE_APLICACION@smtp.gmail.com:587
MAIL_FROM=Mantalia <TU_CORREO@gmail.com>
RUST_LOG=mantalia=info,tower_http=info
```

> **Nota sobre `BASE_URL`:**
> - Cuando empieza por `https://`, Mantalia activa cookies `Secure`.
> - El middleware CSRF (`same_origin`) valida que el origen coincida con `Host` o `BASE_URL`.

---

## 4. Descargar la imagen y levantar

La imagen la construye GitHub Actions y se publica en `ghcr.io/danny7w7/mantalia`. El VPS no compila nada. Tras la primera publicación, pon el paquete en público: **GitHub → tu perfil → Packages → mantalia → Package settings → Change visibility → Public**.

```bash
docker compose pull
docker compose up -d
```

Verifica el estado y los logs:

```bash
docker compose ps
docker compose logs -f mantalia
```

Cuando veas `Mantalia escuchando en http://0.0.0.0:3000`, la app y el panel (`/panel/`) ya están listos y con las migraciones aplicadas.

---

## 5. Dominio HTTPS gratis (sin comprar dominio ni usar la IP)

Tienes dos opciones gratuitas para tener una URL limpia con HTTPS en tu VPS:

1. **Subdominio de un dominio que ya tengas** (por ejemplo, si SoplaX ya tiene dominio): crea un registro DNS tipo `A` como `mantalia.tudominio.com` apuntando a la IP del VPS. Costo: $0.
2. **DuckDNS (100% gratis, sin tarjeta y sin mostrar la IP):**
   - Entra a [duckdns.org](https://www.duckdns.org) e inicia sesión con GitHub.
   - Crea un subdominio (ej. `mantalia-flota` → `mantalia-flota.duckdns.org`) y pon la IP de tu VPS.
   - Usa `BASE_URL=https://mantalia-flota.duckdns.org` en `.env` y el mismo nombre en Nginx o Caddy (Let's Encrypt emite el certificado SSL gratis automáticamente).

---

## 6. Proxy inverso (Nginx o Caddy)

Si usas **Nginx** delante del contenedor (puedes sacar el SSL gratis con `certbot --nginx -d mantalia-flota.duckdns.org`):

```nginx
server {
    listen 443 ssl http2;
    server_name mantalia-flota.duckdns.org;

    client_max_body_size 30M;

    location / {
        proxy_pass http://127.0.0.1:3000;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }
}
```

`X-Forwarded-For` es obligatorio: con él la app frena a quien prueba muchas contraseñas. Si falta, solo queda el tope por correo.

Si usas **Caddy** (saca y renueva el certificado HTTPS solo):

```caddyfile
mantalia-flota.duckdns.org {
    reverse_proxy 127.0.0.1:3000
}
```

---

## 7. Despliegue automático (CI/CD con GitHub Actions)

El flujo `.github/workflows/deploy.yml` corre en cada `push` a `main`:
1. Ejecuta todas las pruebas de Rust (`cargo test --locked`) y del frontend (`tsc`, `vitest`, `vite build`).
2. Si todo pasa, construye la imagen Docker y la publica en GitHub Container Registry.
3. Entra por SSH al VPS, hace `git pull --ff-only origin main`, descarga la imagen con `docker compose pull` y actualiza el contenedor con `docker compose up -d --wait --remove-orphans`.

Para activarlo, crea estos secrets en **GitHub → Settings → Secrets and variables → Actions**:

| Secret | Obligatorio | Ejemplo |
|---|---|---|
| `VPS_HOST` | Sí | `mantalia-flota.duckdns.org` o IP del VPS |
| `VPS_USER` | Sí | `ubuntu` o `root` |
| `VPS_SSH_KEY` | Sí | Contenido de la llave privada SSH (ed25519) |
| `VPS_PORT` | No | `22` (por defecto) |
| `VPS_APP_DIR` | No | `~/mantalia` (ruta donde clonaste el repo en el VPS) |

Para generar una llave SSH dedicada desde el VPS:

```bash
ssh-keygen -t ed25519 -C "github-actions-mantalia" -f ~/.ssh/mantalia_deploy -N ""
cat ~/.ssh/mantalia_deploy.pub >> ~/.ssh/authorized_keys
cat ~/.ssh/mantalia_deploy   # copia esta llave privada en el secret VPS_SSH_KEY
```

Mientras no configures esos secrets, el workflow igual corre las pruebas, publica la imagen y omite el paso de despliegue con un aviso.

---

## 8. Actualizar manualmente (si alguna vez lo necesitas)

```bash
git pull
docker compose pull
docker compose up -d
```

Los archivos adjuntos viven en el volumen persistente `mantalia_uploads` (`/app/uploads`) y no se pierden al actualizar el contenedor.

---

## 9. Sincronización automática de odómetros (GPSEC)

Si tus vehículos usan la plataforma GPSEC, puedes activar la actualización diaria automática de odómetros por cron o con el perfil Docker `gpsec` siguiendo [docs/gpsec.md](gpsec.md).
