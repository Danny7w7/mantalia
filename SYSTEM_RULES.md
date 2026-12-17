# UI/UX & Architecture System Rules — Fleet Operations Platform

Este documento define las reglas estrictas de diseño, arquitectura frontend y estándares de interfaz para la aplicación de gestión de flotas (enfocada en recaudo financiero, mantenimiento preventivo y control documental, **sin funcionalidades de GPS o mapas**). Todo el código generado debe adherirse fielmente a estas especificaciones.

## 1. Stack Tecnológico Oficial
* **Framework:** React 18+ con TypeScript (Strict Mode).
* **Estilos:** Tailwind CSS v3.4+ usando variables CSS semánticas.
* **Componentes Base:** `shadcn/ui` (Radix UI primitives) estilizados bajo la identidad *Telemetry Slate*.
* **Iconografía:** `lucide-react` (trazo estándar de `1.75px`, tamaños `16px` en tablas/botones y `20px` en navegación/KPIs).
* **Gráficas (Finanzas/Mantenimiento):** `Recharts` (minimalista, sin rejillas pesadas, usando los colores de la paleta).
* **Formateo de Datos:** Tipografía tabular (`tabular-nums`) obligatoria para cualquier cifra monetaria, placa, porcentaje, fecha o kilometraje.

## 2. Sistema de Diseño & Tokens (Telemetry Slate & Electric Lime)

### 2.1 Paleta de Colores (Dark Mode por defecto)
Configurar en `index.css` y mapear en `tailwind.config.ts`:

:root {
  /* Superficies y Fondos */
  --bg-canvas: #0B0F14;          /* Fondo principal de la app */
  --bg-surface: #131922;         /* Tarjetas (KPIs), tablas, sidebar, drawers */
  --bg-elevated: #1A222E;        /* Hover en filas de tabla, dropdowns, inputs activos */
  --border-subtle: #232D3B;      /* Bordes de 1px de tarjetas, divisores e inputs */
  --border-focus: #384659;       /* Bordes en hover o focus */

  /* Marca y Acentos */
  --brand-primary: #C6F432;      /* Volt Lime: Acción principal (CTA) y elemento activo */
  --brand-primary-hover: #B4E31E;
  --brand-on-primary: #0B0F14;   /* Texto oscuro obligatorio sobre botones Volt Lime */
  --brand-secondary: #22D3EE;    /* Electric Cyan: Filtros activos, links y métricas técnicas */

  /* Tipografía */
  --text-primary: #F1F5F9;       /* Ice White: Títulos, placas, montos, nombres */
  --text-secondary: #8A99AD;     /* Muted Fog: Etiquetas, subtítulos, metadatos */
  --text-muted: #5C6B7F;         /* Placeholders, texto deshabilitado */

  /* Semánticos de Operación */
  --status-active: #10B981;      /* Signal Emerald: Al día, pagado, documento vigente */
  --status-warning: #F59E0B;     /* Amber Alert: Próximo vencimiento, mantenimiento cercano */
  --status-danger: #F43F5E;      /* Crimson Pulse: Mora, multa, documento vencido */
  --status-idle: #64748B;        /* Neutral Zinc: Vehículo disponible/parqueado */
}

### 2.2 Reglas de Uso del Color
1. **Regla del 5% para Volt Lime (`#C6F432`):** Solo se usa en el botón de acción principal de la vista (ej. `+ Registrar Pago`, `+ Nuevo Vehículo`), el indicador activo del menú lateral y el botón de guardar en formularios. **Nunca** usar como fondo de tarjetas grandes ni como texto sobre fondo claro.
2. **Badges Semánticos:** Nunca usar colores sólidos brillantes como fondo de etiquetas. Usar siempre fondo al `12%` de opacidad con borde al `25%` y texto al `100%`:
   * *Al Día:* `bg-[#10B981]/12 text-[#10B981] border border-[#10B981]/25`
   * *Alerta:* `bg-[#F59E0B]/12 text-[#F59E0B] border border-[#F59E0B]/25`
   * *Crítico:* `bg-[#F43F5E]/12 text-[#F43F5E] border border-[#F43F5E]/25`
3. **Elevación por Borde, no por Sombra:** En modo oscuro las sombras (`box-shadow`) apenas se ven. Separar las superficies usando `1px solid var(--border-subtle)`.

### 2.3 Tipografía y Jerarquía
* **Fuente Principal (UI):** `Inter` o `Plus Jakarta Sans`.
* **Fuente Monoespaciada (Placas, IDs, Montos críticos):** `JetBrains Mono`.
* **Clase obligatoria en números:** Agregar `tabular-nums` a todos los precios, saldos, fechas y contadores.

## 3. Arquitectura de Layout (Operations Grid)

### 3.1 Estructura Macro (Desktop)
* **Sidebar Izquierdo (Fijo, ancho `240px`, colapsable a `68px`):**
  * Fondo `#131922`, borde derecho `1px solid #232D3B`.
  * Ítems de navegación: `Resumen`, `Vehículos`, `Recaudo y Pagos`, `Mantenimiento`, `Documentos`, `Conductores`, `Histórico`, `Informes`, `Usuarios`, `Configuración`.
  * **Restricción:** Prohibido incluir mapas, rutas o rastreo GPS.
* **Topbar (Fijo, alto `64px`):**
  * Izquierda: Título de la vista actual + contador rápido de flota.
  * Derecha: Buscador global rápido (filtrar por placa o conductor) + Botón primario en `#C6F432` (`+ Acción Rápida`).
* **Canvas Principal (Scrollable, fondo `#0B0F14`, padding `24px`):**
  * Ancho máximo contenedor: `1440px` centrado. Gap estándar entre bloques: `20px` (`gap-5`).

### 3.2 Distribución del Dashboard Principal (`Resumen`)
1. **Fila 1 — Strip de KPIs (`grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-4`):**
   * *KPI 1:* **Recaudo del Día / Mes** (Monto + porcentaje de cumplimiento).
   * *KPI 2:* **Saldo Pendiente / Mora** (Monto en `#F43F5E` si es `> 0` + cantidad de conductores en mora).
   * *KPI 3:* **Estado de Flota** (Ej. `Operativas` / `Taller` / `Disponibles`).
   * *KPI 4:* **Alertas Próximas** (en los días de anticipación de la cuenta, 15 al crearla; suma de documentos y mantenimientos por vencer).
2. **Fila 2 — Área Operativa Asimétrica (`grid-cols-1 lg:grid-cols-12 gap-5`):**
   * **Columna Izquierda (`lg:col-span-8`) — Tabla Principal de Unidades:**
     * Filtros rápidos encima: `[Todos]`, `[Al día]`, `[En mora]`, `[Mantenimiento]`, `[Docs por vencer]`.
     * Columnas estrictas: `Vehículo` (Placa estilo matrícula con franja izquierda del color del vehículo + modelo/modalidad), `Conductor`, `Estado Financiero`, `Mantenimiento / Docs`, `Acciones` (botón rápido contextual).
   * **Columna Derecha (`lg:col-span-4`) — Radar Operativo (Timeline):**
     * Bloques cronológicos ordenados por urgencia: `🔴 Crítico / Vencido`, `🟡 Próximos N días` (los de la cuenta) (SOAT, Tecnomecánica, cambio de aceite) y `🟢 Cobros de Hoy`.

## 4. Patrones de Interacción y Componentes
* **Slide-over Drawer (Ficha de Vehículo):** Hacer clic en una fila abre un panel lateral derecho de `540px` con 3 pestañas: `Finanzas`, `Mantenimiento` y `Documentos`.
* **Modales de Registro Rápido:** Autocompletar tarifas estándar para registrar pagos o gastos en menos de 15 segundos.
* **Componentes Reutilizables en `src/components/fleet/`:** `<PlateBadge/>`, `<StatusPill/>`, `<KpiCard/>`, `<CurrencyText/>`.

## 5. Reglas de Código y Calidad UX
* **Responsive Real (`< 768px`):** Sidebar colapsado en menú hamburguesa y tabla transformada en tarjetas compactas móviles manteniendo visible placa, estado de pago y botón de cobro rápido.
* **Estados Vacíos y Carga:** Usar `Skeleton` (`#1A222E`) en carga y estados vacíos positivos en `#10B981` cuando no haya moras ni vencimientos.
* **Feedback Inmediato:** Todo registro dispara un `Toast` y actualiza KPIs al instante.
* **Tipado Estricto:** Interfaces en `src/types/fleet.ts` (`Vehicle`, `PaymentRecord`, `MaintenanceLog`, `VehicleDocument`).
