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

# Opcional: si no tienes SMTP, déjalo vacío y los correos salen en los logs.
SMTP_URL=
MAIL_FROM=Mantalia <no-reply@tudominio.com>
RUST_LOG=mantalia=info,tower_http=info
```

> **Nota sobre `BASE_URL`:**
> - Cuando empieza por `https://`, Mantalia activa cookies `Secure`.
> - El middleware CSRF (`same_origin`) valida que el origen coincida con `Host` o `BASE_URL`.

---

## 4. Construir y levantar

```bash
docker compose up -d --build
```

Verifica el estado y los logs:

```bash
docker compose ps
docker compose logs -f mantalia
```

Cuando veas `Mantalia escuchando en http://0.0.0.0:3000`, la app y el panel (`/panel/`) ya están listos y con las migraciones aplicadas.

---

## 5. Proxy inverso (Nginx o Caddy)

Si usas **Nginx** delante del contenedor:

```nginx
server {
    listen 443 ssl http2;
    server_name mantalia.tudominio.com;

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

Si usas **Caddy**:

```caddyfile
mantalia.tudominio.com {
    reverse_proxy 127.0.0.1:3000
}
```

---

## 6. Actualizar a una nueva versión

```bash
git pull
docker compose up -d --build
```

Los archivos adjuntos viven en el volumen persistente `mantalia_uploads` (`/app/uploads`) y no se pierden al reconstruir el contenedor.
