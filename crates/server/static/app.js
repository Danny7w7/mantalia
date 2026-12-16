// Mantalia: mejoras de interfaz. Sin dependencias; las páginas funcionan con HTML normal.
(() => {
  "use strict";

  const $ = (sel, root = document) => root.querySelector(sel);
  const $$ = (sel, root = document) => Array.from(root.querySelectorAll(sel));

  // ---------- Generales ----------
  document.addEventListener("change", (e) => {
    const el = e.target.closest("[data-autosubmit]");
    if (el && el.form) el.form.requestSubmit();
  });

  document.addEventListener("click", (e) => {
    const dismiss = e.target.closest("[data-dismiss]");
    if (dismiss) dismiss.parentElement.remove();

    const app = $(".app");
    if (e.target.closest("[data-toggle-sidebar]")) {
      app.classList.toggle("nav-open");
    } else if (app && app.classList.contains("nav-open") && !e.target.closest(".sidebar")) {
      app.classList.remove("nav-open");
    }

    // Cierra los menús abiertos al hacer clic afuera.
    $$("details.menu[open]").forEach((d) => {
      if (!d.contains(e.target)) d.open = false;
    });
  });

  document.addEventListener("keydown", (e) => {
    if (e.key !== "Escape") return;
    $$("details.menu[open]").forEach((d) => {
      d.open = false;
      $("summary", d)?.focus();
    });
    $(".app")?.classList.remove("nav-open");
  });

  document.addEventListener("submit", (e) => {
    const form = e.target;
    if (form.dataset.confirm && !window.confirm(form.dataset.confirm)) {
      e.preventDefault();
      return;
    }
    if (form.method !== "post" || e.defaultPrevented) return;
    // Evita el doble envío. Se espera un instante para no perder el botón pulsado.
    if (form.dataset.sending) {
      e.preventDefault();
      return;
    }
    form.dataset.sending = "1";
    setTimeout(() => $$('button[type="submit"], button:not([type])', form).forEach((b) => (b.disabled = true)), 0);
  });
  window.addEventListener("pageshow", (e) => {
    if (!e.persisted) return;
    $$("form[data-sending]").forEach((f) => {
      delete f.dataset.sending;
      $$("button", f).forEach((b) => (b.disabled = false));
    });
  });

  // Tamaño de los archivos antes de subirlos.
  document.addEventListener("change", (e) => {
    if (!e.target.matches('input[type="file"]')) return;
    const big = Array.from(e.target.files).filter((f) => f.size > 10 * 1024 * 1024);
    e.target.setCustomValidity(big.length ? `Pasa de 10 MB: ${big.map((f) => f.name).join(", ")}` : "");
    if (big.length) e.target.reportValidity();
  });
})();
