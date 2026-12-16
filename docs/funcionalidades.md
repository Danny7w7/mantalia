# Funcionalidades

Estado al 2026-12-15, comparado con la web de Drivvo.

## Hecho

| Módulo | Qué incluye |
|---|---|
| Acceso | Registro, inicio de sesión, recuperar contraseña, invitaciones por correo, varias cuentas por usuario |
| Vehículos | Cualquier tipo, uno o dos combustibles, eléctricos, horómetro, propiedad, campos personalizados, activar y desactivar |
| Repostajes | Precio, total o cantidad (se calcula el que falte), dos tanques, descuento, tanque lleno, carga eléctrica con batería y duración |
| Gastos y servicios | Varios tipos por registro, cuotas |
| Ingresos | Tipo, cuotas |
| Rutas | Paradas, ruta en curso, valor por distancia, flete con datos de la carga |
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

## Para rediseñar la web sin romper el back

Se puede cambiar todo el HTML y el CSS. Lo que el back espera:

- **Formularios:** conservar `name`, `method`, `action` y el
  `enctype="multipart/form-data"` de los registros y adjuntos. El back lee por
  `name`; los campos repetidos (`item_type`, `item_amount`, `stop_place`…)
  forman filas.
- **Errores:** `{{ errors.html("campo")|safe }}` debajo de cada campo. Sale como
  `<p class="field-error">`.
- **Atributos `data-*`:** `app.js` se engancha a ellos, no a las
  clases (excepto `.app` y `.sidebar` para el menú en celular y `.row-line` en
  las filas que se agregan). Si se quita uno,
  se pierde esa función: sumar filas, calcular el repostaje, mostrar campos,
  crear elementos al vuelo.
- **Clases que vienen de Rust:** `pos`, `neg`, `neutral`, `muted`, `good`, `bad`,
  `overdue`, `soon`, `ok`, `done`.
- **Colores de las gráficas:** salen de `--chart-1` a `--chart-4` en
  `frontend/src/index.css`. El 1 es repostajes, 2 gastos, 3 servicios, 4 ingresos.
  Al cambiarlos, comprobar que se distingan entre sí con daltonismo.
- **Sin scripts en línea ni recursos de otros dominios:** la CSP los bloquea.
  Fuentes, íconos y librerías van en `static/`. La política está en `main.rs`.
- Las plantillas se compilan: tras cambiar un `.html` hay que volver a compilar.
  Los archivos de `static/` solo necesitan recargar la página.
