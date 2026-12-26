# Mantalia — Diseño general

> v0.2 · 2026-12-15
> Decisiones de producto y arquitectura tal como están construidas. El detalle
> de cada función está en [funcionalidades.md](funcionalidades.md).

## 1. Qué es

Mantalia es un servicio web para llevar el control de vehículos y flotas:
repostajes, gastos, servicios, ingresos, rutas, checklists, conductores y
recordatorios. La puede usar cualquiera: una persona con su carro, una empresa
de alquiler, una transportadora o cualquier otro tipo de flota, en cualquier
país.

## 2. Decisiones de producto

| Tema | Decisión |
|---|---|
| Tipo de flota | Cualquiera. Las listas (combustibles, tipos de gasto, de servicio, de ingreso, lugares…) las edita cada cuenta. |
| Cantidad de vehículos | Sin límite. |
| Ingresos | Un registro genérico de *ingreso* con un tipo configurable. Las rutas con flete también suman como ingreso. |
| País | Se elige al crear la cuenta. Define moneda, zona horaria y unidades, todo editable. |
| Propiedad del vehículo | Propio, de un socio, de un tercero, alquilado, en leasing o financiado. |
| Plataforma | Solo web por ahora. La app de celular viene después. |
| Conexión | Necesita internet. |
| Cómo se ofrece | Un solo servicio en internet donde todos se registran. |
| Idioma | Español. Los textos están en el código; traducirlos es un trabajo aparte. |

## 3. Arquitectura

```
Navegador ── panel (React) y páginas HTML ──► mantalia-server (Axum + Askama)
                                                │         │
                                    mantalia-core        SQLx
                                (reglas y cálculos)        │
                                                     PostgreSQL 16
```

| Parte | Tecnología |
|---|---|
| Servidor web | Axum + Tokio |
| Panel de operación | React + TypeScript en `frontend/`; el servidor lo publica en `/panel/` y le responde en `/api/` |
| Páginas sin sesión | Plantillas Askama (se compilan con Rust) |
| Base de datos | PostgreSQL 16 + SQLx. Las migraciones van dentro del binario y se aplican al arrancar |
| Sesiones | Cookie; en la base solo se guarda el hash |
| Contraseñas | Argon2 |
| Correos | SMTP con `lettre`. En desarrollo, Mailpit (viene con Laragon) |
| Tareas programadas | En el mismo programa, cada hora: avisos de recordatorios y limpieza de sesiones |
| Adjuntos | Carpeta local (`UPLOAD_DIR`) |

```
crates/core/        reglas y cálculos; no conoce la web ni la base de datos
crates/server/src/
  handlers/         una ruta, una función: lee el formulario, valida y responde
  models/           consultas SQL
  forms.rs          lectura y validación de formularios, con los topes de cada campo
  stats.rs          distancias y consumos a partir de los registros
  jobs.rs           tareas programadas
  limits.rs         tope de intentos
crates/server/templates/   HTML
crates/server/static/      estilos, letra e icono de esas páginas
migrations/
```

### Panel de operación

Es la entrada principal: ahí se llega al iniciar sesión, registrarse, crear una cuenta o
cambiar de cuenta. Es una app de React que habla con el servidor por `/api/…`.

El servidor solo dibuja las páginas sin sesión (inicio, entrar, registro, contraseña e
invitación), la de crear la primera cuenta y la de error. Usan los colores y la letra del
panel. Las direcciones de las páginas que había antes llevan a lo mismo en el panel
(`handlers/moved.rs`).

| En el panel | En la base |
|---|---|
| Pago | Registro de ingreso (`entries`), con su contrato si lo tiene |
| Visita de mantenimiento | Registro de servicio, con un `entry_items` por servicio |
| Recordatorio | Recordatorio pendiente de servicio o de gasto, que se repite o de una sola vez |
| Conductor | Miembro de la cuenta; es el mismo de *Usuarios*. Sin acceso hasta invitarlo |
| Documento | `vehicle_documents`; lo que costó es un registro de gasto |
| Contrato y tarifas | `contracts` |
| Gasto | Registro de gasto, con un `entry_items` por concepto |
| Repostaje | Registro de repostaje, con un `refuel_lines` por tanque; el consumo lo calcula el servidor |
| Lectura de odómetro | Registro de lectura |
| Checklist | Registro de checklist, con sus respuestas y las preguntas que tenía el formulario |
| Fotos y archivos | `attachments` del registro |

Al corregir el pago de un contrato no cambian ni el contrato ni el
conductor. Una visita importada puede reunir varios registros de servicio: al corregirla,
cada uno conserva su descuento, sus cuotas y su método de pago.
Una dirección abre un formulario con `?new=…` o `?edit=…`, y el detalle de un registro con
`?open=…`. Para corregir uno de un vehículo inactivo hay que activarlo.

Los formularios de los checklists van por `/api/checklist-forms` y cada checklist se pide
a `/api/checklists/{id}`. Cualquiera con permiso para crear checklists los llena, aunque no
pueda ver los formularios en *Configuración*. Al guardar, el formulario espera la respuesta
del servidor en vez de usar la cola: sin señal, las respuestas siguen en la pantalla para
reintentar. Una respuesta mala solo queda registrada, sin alertas.

El histórico y los informes los calcula el servidor (`GET /api/history` y
`GET /api/reports/{informe}`, que con `format=csv` se bajan como archivo) y el panel los
dibuja. Incluyen a los vehículos inactivos. Sus filtros van en la dirección con los mismos
nombres de antes, así que los enlaces viejos a `/history` y `/reports` siguen sirviendo.
Lo que no viene con la flota, como los registros de vehículos inactivos y las rutas viejas,
se pide a `GET /api/entries/{id}`: se ve con sus archivos y se puede borrar.

Una ruta es solo lo que recorrió el vehículo: el servidor la suma a lo que marcaba ese día
y comprueba que no pase de la lectura siguiente. Las que se registraron antes con trayecto,
carga o valor siguen en el histórico y los informes, pero ya no se corrigen. Un flete nuevo
se registra como otro ingreso.

Cada persona tiene una sola ficha, que se abre desde *Conductores* (la operación) o desde
*Usuarios* (quién entra y qué puede hacer). Va por `/api/members` y los perfiles por
`/api/profiles`: se guardan al momento y no pasan por la cola de cambios del panel. Nadie
da más permisos de los que tiene ni cambia a quien puede más que él. La invitación vence
en 7 días; sin `SMTP_URL` no llega, y el panel lo avisa.

La configuración también se guarda al momento, por `/api/me` (mi usuario), `/api/settings`
(la cuenta), `/api/lists/{lista}`, `/api/files` y `/api/changes`. El panel escribe el dinero,
los números y las fechas como diga la cuenta, y avisa de los vencimientos con su
anticipación en días y en distancia, la misma de los correos. Esos formatos se crean al
cargar la app: guardar la cuenta la recarga.

Los contratos siguen el permiso de *Ingresos* y los documentos, el de *Gastos*. Solo
salen los vehículos activos. Los inactivos están en *Vehículos → Inactivos*: ahí se
editan, se vuelven a activar o se borran. Cada distancia se muestra en la unidad de su vehículo (km, mi u horas), que no
se puede cambiar cuando ya tiene registros.

## 4. Seguridad de los datos

- **Cada cuenta ve solo lo suyo.** Toda consulta corre en una transacción con
  la cuenta activa (`db::scoped`) y PostgreSQL rechaza las filas de otras
  cuentas (*Row Level Security* forzado), aunque el código tenga un error.
- **Permisos por perfil:** ver, crear, editar y borrar por módulo, más dos
  alcances (todos los vehículos o solo los asignados; todos los registros o
  solo los propios). Nadie puede dar más permisos de los que tiene.
- **Historial de cambios:** un *trigger* guarda quién creó, cambió o borró cada
  dato, con los valores anteriores. El borrado es real; la copia queda ahí.
- Los formularios solo se aceptan desde el mismo sitio y las páginas llevan una
  política de contenido (CSP) que bloquea scripts ajenos o en línea.
- Restablecer la contraseña cierra todas las sesiones e invalida los demás
  enlaces. Los enlaces sirven una sola vez.
- **Invitaciones:** a la cuenta de otra persona solo se entra tras abrir un enlace que
  llegó al correo invitado (`members.accepted`). Registrarse con ese correo no basta, porque
  el registro no comprueba de quién es. Quien ya lo comprobó (`users.email_verified_at`)
  entra de una vez. Al cambiar de correo se sueltan las invitaciones pendientes.
- **Tope de intentos** (`limits.rs`, en memoria): 8 contraseñas por correo y dirección IP y
  30 por dirección cada 15 minutos, y 100 por correo cada hora. También hay tope al
  registrarse, al recuperar la contraseña y al pedir la actual. La dirección la dice el
  proxy en `X-Forwarded-For`.

## 5. Reglas de cálculo

- **Dinero:** `NUMERIC(18,4)` y `rust_decimal`; se muestra con los decimales de
  la moneda.
- **Consumo:** entre dos repostajes con tanque lleno: distancia recorrida contra
  todo lo repostado en el tramo, parciales incluidos. Si falta un repostaje
  ("olvidé registrar el anterior"), el tramo no se calcula. Cada combustible o
  tanque se mide por separado.
- **Odómetro:** debe quedar entre la lectura anterior y la siguiente. Un salto
  exagerado pide confirmación. Las máquinas pueden usar horómetro.
- **Cuotas:** cada cuota cuenta en los informes en la fecha en que vence.
- **Compra de vehículos:** el gasto de tipo «Compra del vehículo» no cuenta como costo
  en el informe general, porque el vehículo sigue siendo de la cuenta; una casilla lo
  suma. Si su último contrato es de liberación cuenta siempre: ese vehículo se entrega.
  Las cuotas de «Financiación» son un gasto como los demás.
- **Recordatorios:** por distancia, por fecha o lo que pase primero. Al
  registrar el servicio o gasto, el recordatorio se cumple o se reprograma solo.
- **Meses y días** se cortan en la zona horaria de la cuenta.

## 6. Por decidir

- Dónde se publica, planes y cobros, app de celular e importación de datos.
