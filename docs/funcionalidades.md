# Funcionalidades

Estado al 2026-12-16, comparado con la web de Drivvo.

## Hecho

| Módulo | Qué incluye |
|---|---|
| Acceso | Registro, inicio de sesión, recuperar contraseña, invitaciones por correo, varias cuentas por usuario |
| Vehículos | Cualquier tipo, uno o dos combustibles, eléctricos, horómetro, propiedad, campos personalizados, activar y desactivar |
| Repostajes | Precio, total o cantidad (se calcula el que falte), dos tanques, descuento, tanque lleno, carga eléctrica con batería y duración |
| Gastos y servicios | Varios tipos por registro, cuotas |
| Ingresos | Tipo, cuotas |
| Rutas | Lo que recorrió el vehículo, que se suma a su odómetro. Las viejas con paradas o flete se ven, pero no se corrigen |
| Checklists | Formularios propios con preguntas de varios tipos; marca lo que cambió desde el anterior |
| Lecturas | Odómetro u horómetro suelto |
| Adjuntos | Fotos y PDF en cada registro, espacio usado por cuenta |
| Histórico | Por mes, con totales, búsqueda, filtros y CSV |
| Recordatorios | Una vez o repetidos, aviso por correo a quien corresponda |
| Informes | General, repostajes, gastos, servicios, ingresos, rutas, lecturas, checklists y recordatorios; gráficas, tablas, filtros y CSV |
| Usuarios | Perfiles de permisos editables, vehículos asignados, datos de la licencia |
| Configuración | País, moneda, zona horaria, unidades y formatos, listas editables, historial de cambios, borrar la cuenta |

## Fuera de esta etapa

App de celular y sus funciones (GPS, cámara, uso sin conexión), planes y cobros,
inicio de sesión con Google o Apple, importar de Drivvo o Excel, otros idiomas.

## Antes de publicarla en internet

- Límite de intentos en el inicio de sesión y en la recuperación de contraseña.
- Verificar el correo al registrarse.
- SMTP con TLS: hoy el envío va sin cifrar y solo sirve para desarrollo.
- HTTPS. Con `BASE_URL=https://…` las cookies ya salen como seguras.
- `STATIC_DIR` y `UPLOAD_DIR` en el servidor.
- Copias de seguridad de la base de datos y de los adjuntos.

## Para cambiar el diseño

- **Panel:** los colores son variables de `frontend/src/index.css`. Las gráficas usan de
  `--chart-1` a `--chart-4`: repostajes, gastos, servicios e ingresos. Al cambiarlas,
  comprobar que se distingan entre sí con daltonismo.
- **Páginas sin sesión:** `templates/` y `static/public.css`, con los mismos colores del
  panel. Conservar el `name`, `method` y `action` de los formularios y
  `{{ errors.html("campo")|safe }}` debajo de cada campo. Se compilan con Rust.
- **Sin scripts en línea ni recursos de otros dominios:** la CSP de `main.rs` los bloquea.
