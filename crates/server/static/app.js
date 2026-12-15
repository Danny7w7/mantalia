// Mantalia: mejoras de interfaz. Sin dependencias; las páginas funcionan con HTML normal.
(() => {
  "use strict";

  const $ = (sel, root = document) => root.querySelector(sel);
  const $$ = (sel, root = document) => Array.from(root.querySelectorAll(sel));

  // ---------- Formato de números de la cuenta ----------
  const FMT = (() => {
    const base = { thousands: ".", decimal: ",", prefix: "", suffix: "", moneyDecimals: 2 };
    try {
      return Object.assign(base, JSON.parse(document.body.dataset.fmt || "{}"));
    } catch {
      return base;
    }
  })();

  function number(value, decimals) {
    const fixed = Math.abs(value).toFixed(decimals);
    const [int, dec] = fixed.split(".");
    const grouped = int.replace(/\B(?=(\d{3})+(?!\d))/g, FMT.thousands);
    return (value < 0 ? "-" : "") + grouped + (dec ? FMT.decimal + dec : "");
  }
  function money(value) {
    return FMT.prefix + number(value, FMT.moneyDecimals) + FMT.suffix;
  }
  window.mantalia = { fmt: FMT, number, money };

  // Valor de un input numérico o null si está vacío.
  const val = (el) => {
    if (!el || el.value.trim() === "") return null;
    const n = Number(el.value);
    return Number.isFinite(n) ? n : null;
  };
  // Escribe un número en un input numérico, sin ceros de relleno.
  const put = (el, n, decimals) => {
    el.value = String(Number(n.toFixed(decimals)));
  };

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

  // ---------- Mostrar u ocultar según otro campo ----------
  // data-show-when="casilla" o data-show-when="campo=valor"
  function fieldMatches(form, rule) {
    const [name, expected] = rule.split("=");
    const els = $$(`[name="${CSS.escape(name)}"]`, form);
    if (expected === undefined) return els.some((x) => x.checked);
    return els.some((x) => (x.type === "radio" || x.type === "checkbox" ? x.checked && x.value === expected : x.value === expected));
  }
  function refreshVisibility(form) {
    $$("[data-show-when]", form).forEach((box) => {
      box.hidden = !fieldMatches(form, box.dataset.showWhen);
    });
  }
  $$("form").forEach((form) => {
    if (!$("[data-show-when]", form)) return;
    refreshVisibility(form);
    form.addEventListener("change", () => refreshVisibility(form));
  });

  // ---------- Filas que se agregan y quitan ----------
  function sumRows(box) {
    const out = $(`[data-sum-out="${box.id}"]`);
    if (!out) return;
    const values = $$("[data-sum]", box).map(val).filter((n) => n !== null);
    out.textContent = values.length ? money(values.reduce((a, b) => a + b, 0)) : "—";
  }
  document.addEventListener("click", (e) => {
    const add = e.target.closest("[data-add-row]");
    if (add) {
      const box = document.getElementById(add.dataset.addRow);
      const tpl = document.getElementById(add.dataset.template);
      box.append(tpl.content.cloneNode(true));
      $("select, input", box.lastElementChild)?.focus();
      return;
    }
    const del = e.target.closest("[data-remove-row]");
    if (del) {
      const row = del.closest(".row-line");
      const box = row.parentElement;
      row.remove();
      sumRows(box);
      return;
    }
    const fill = e.target.closest("[data-fill]");
    if (fill) {
      const input = $(`[name="${CSS.escape(fill.dataset.fill)}"]`, fill.closest("form"));
      input.value = fill.dataset.value;
      input.dispatchEvent(new Event("input", { bubbles: true }));
      input.focus();
    }
  });
  document.addEventListener("input", (e) => {
    const group = e.target.closest("[data-sum-group]");
    if (group && e.target.matches("[data-sum]")) sumRows(group);
  });
  $$("[data-sum-group]").forEach(sumRows);

  // ---------- Agregar a un catálogo sin salir del formulario ----------
  let dialog;
  function askName(title) {
    if (!dialog) {
      dialog = document.createElement("dialog");
      dialog.className = "quick-dialog";
      dialog.innerHTML =
        '<form method="dialog"><h2></h2><label class="field">Nombre<input maxlength="120" autocomplete="off"></label>' +
        '<p class="field-error" role="alert"></p><div class="form-actions"><button type="button" class="btn ghost" data-cancel>Cancelar</button>' +
        '<button type="submit" class="btn primary">Agregar</button></div></form>';
      document.body.append(dialog);
    }
    $("h2", dialog).textContent = title;
    const input = $("input", dialog);
    const error = $(".field-error", dialog);
    const form = $("form", dialog);
    input.value = "";
    error.textContent = "";
    return {
      error: (msg) => (error.textContent = msg),
      close: () => dialog.close(),
      run: (save) =>
        new Promise((resolve) => {
          let result = null;
          form.onsubmit = async (e) => {
            e.preventDefault();
            e.stopPropagation();
            const name = input.value.trim();
            if (!name) return;
            result = await save(name);
            if (result) dialog.close();
          };
          $("[data-cancel]", dialog).onclick = () => dialog.close();
          dialog.onclose = () => resolve(result);
          dialog.showModal();
          input.focus();
        }),
    };
  }

  document.addEventListener("focusin", (e) => {
    const sel = e.target.closest("select[data-quick-add]");
    if (sel && sel.value !== "__new__") sel.dataset.prev = sel.value;
  });
  document.addEventListener("change", async (e) => {
    const sel = e.target.closest("select[data-quick-add]");
    if (!sel) return;
    if (sel.value !== "__new__") {
      sel.dataset.prev = sel.value;
      return;
    }
    const previous = sel.dataset.prev ?? "";
    sel.value = previous;
    const kind = sel.dataset.quickAdd;
    const box = askName("Agregar nuevo");
    const item = await box.run(async (name) => {
      try {
        const res = await fetch("/catalog-quick-add", {
          method: "POST",
          headers: { "Content-Type": "application/x-www-form-urlencoded" },
          body: new URLSearchParams({ kind, name }),
        });
        const data = await res.json();
        if (!res.ok) {
          box.error(data.error || "No se pudo agregar.");
          return null;
        }
        return data;
      } catch {
        box.error("No hay conexión. Intenta de nuevo.");
        return null;
      }
    });
    if (!item) return;
    const targets = $$(`select[data-quick-add="${CSS.escape(kind)}"]`);
    $$("template").forEach((t) => targets.push(...$$(`select[data-quick-add="${CSS.escape(kind)}"]`, t.content)));
    targets.forEach((s) => {
      if ($$("option", s).some((o) => o.value === item.id)) return;
      const opt = new Option(item.name, item.id);
      const like = $('option[data-kind="liquid"]', s);
      if (like) Object.assign(opt.dataset, like.dataset);
      const last = $('option[value="__new__"]', s);
      s.insertBefore(opt, last);
    });
    sel.value = item.id;
    sel.dataset.prev = item.id;
    sel.dispatchEvent(new Event("change", { bubbles: true }));
  });

  // ---------- Formulario de registro ----------
  $$("[data-entry-form]").forEach((form) => {
    const vehicle = $("[data-vehicle-select]", form);
    if (form.hasAttribute("data-reload-on-vehicle") && vehicle) {
      vehicle.addEventListener("change", () => {
        location.href = `/entries/new/${form.dataset.kind}?vehicle=${encodeURIComponent(vehicle.value)}`;
      });
    }
    const checklist = $("[data-reload-param]", form);
    if (checklist) {
      checklist.addEventListener("change", () => {
        const p = new URLSearchParams({ vehicle: vehicle.value, [checklist.dataset.reloadParam]: checklist.value });
        location.href = `/entries/new/${form.dataset.kind}?${p}`;
      });
    }

    // Precio, total y cantidad: se calcula el valor editado hace más tiempo.
    $$("[data-fuel-line]", form).forEach((line) => {
      const field = (n) => $(`[data-calc="${n}"]`, line);
      const decimals = { price: 4, total: 2, qty: 3 };
      const filled = ["total", "qty"].every((n) => val(field(n)) !== null);
      let order = filled ? ["qty", "price", "total"] : ["price", "total", "qty"];
      line.addEventListener("input", (e) => {
        const name = e.target.dataset?.calc;
        if (!name) return;
        order = [name, ...order.filter((n) => n !== name)];
        const target = order[2];
        const p = val(field("price"));
        const t = val(field("total"));
        const q = val(field("qty"));
        let result = null;
        if (target === "price" && t !== null && q) result = t / q;
        if (target === "total" && p !== null && q !== null) result = p * q;
        if (target === "qty" && t !== null && p) result = t / p;
        if (result !== null && Number.isFinite(result)) put(field(target), result, decimals[target]);
      });

      const fuel = $("[data-fuel-select]", line);
      const refreshFuel = () => {
        const opt = fuel.selectedOptions[0];
        if (!opt || !opt.dataset.unit) return;
        $$("[data-unit-label]", line).forEach((s) => (s.textContent = opt.dataset.unit));
        const ev = $("[data-ev]", line);
        if (ev) ev.hidden = opt.dataset.kind !== "electric";
      };
      if (fuel) {
        fuel.addEventListener("change", refreshFuel);
        refreshFuel();
      }
    });

    // Ruta: distancia y valor calculado con la tarifa.
    const end = $("[data-end-odometer]", form);
    if (end) {
      const start = $("[data-odometer]", form);
      const rate = $("[data-rate]", form);
      const amount = $("[data-route-amount]", form);
      const out = $("[data-route-distance]", form);
      const refresh = () => {
        const a = val(start);
        const b = val(end);
        const dist = a !== null && b !== null && b > a ? b - a : null;
        out.textContent = dist === null ? "" : `Distancia: ${number(dist, dist % 1 ? 1 : 0)}.`;
        const r = val(rate);
        amount.placeholder = dist !== null && r !== null ? String(Number((dist * r).toFixed(2))) : "";
      };
      [start, end, rate].forEach((x) => x.addEventListener("input", refresh));
      refresh();
    }
  });

  // Tamaño de los archivos antes de subirlos.
  document.addEventListener("change", (e) => {
    if (!e.target.matches('input[type="file"]')) return;
    const big = Array.from(e.target.files).filter((f) => f.size > 10 * 1024 * 1024);
    e.target.setCustomValidity(big.length ? `Pasa de 10 MB: ${big.map((f) => f.name).join(", ")}` : "");
    if (big.length) e.target.reportValidity();
  });

  // ---------- País: sugiere moneda y zona horaria ----------
  const country = $("[data-country-select]");
  if (country) {
    country.addEventListener("change", () => {
      const o = country.selectedOptions[0];
      const currency = $("[data-currency-input]");
      const tz = $("[data-timezone-select]");
      if (currency && o.dataset.currency) currency.value = o.dataset.currency;
      if (tz && o.dataset.timezone) tz.value = o.dataset.timezone;
    });
  }

  // ---------- Filtros de informes ----------
  const filters = $("[data-report-filters]");
  if (filters) {
    filters.addEventListener("change", (e) => {
      if (e.target.matches("[data-pick]") && e.target.checked) {
        $$("[data-scope]", filters).forEach((r) => (r.checked = false));
      } else if (e.target.matches("[data-pick]")) {
        if (!$$("[data-pick]", filters).some((c) => c.checked)) $('[data-scope][value=""]', filters).checked = true;
      } else if (e.target.matches("[data-scope]")) {
        $$("[data-pick]", filters).forEach((c) => (c.checked = false));
      }
    });
  }

  // ---------- Constructor de formularios de checklist ----------
  $$("[data-form-builder]").forEach((form) => {
    const list = $("[data-builder-list]", form);
    const hidden = $("[data-questions-json]", form);
    const kinds = $("[data-kind-options]", form);
    const withOptions = ["radio", "checkbox", "select"];
    let questions = [];
    try {
      questions = JSON.parse(hidden.value || "[]");
    } catch {
      questions = [];
    }
    const save = () => (hidden.value = JSON.stringify(questions));

    const iconButton = (text, label, onClick) => {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "icon-button";
      b.textContent = text;
      b.setAttribute("aria-label", label);
      b.title = label;
      b.addEventListener("click", onClick);
      return b;
    };
    const move = (i, d) => {
      const j = i + d;
      if (j < 0 || j >= questions.length) return;
      [questions[i], questions[j]] = [questions[j], questions[i]];
      draw();
    };

    function draw() {
      list.replaceChildren(
        ...questions.map((q, i) => {
          const li = document.createElement("li");
          li.className = "builder-item";
          const num = document.createElement("span");
          num.className = "num";
          num.textContent = i + 1;

          const label = document.createElement("input");
          label.value = q.label;
          label.placeholder = "Pregunta";
          label.setAttribute("aria-label", `Pregunta ${i + 1}`);
          label.addEventListener("input", () => {
            q.label = label.value;
            save();
          });

          const kind = document.createElement("select");
          kind.append(kinds.content.cloneNode(true));
          kind.value = q.kind;
          kind.setAttribute("aria-label", "Tipo de respuesta");
          kind.addEventListener("change", () => {
            q.kind = kind.value;
            if (withOptions.includes(q.kind) && !q.options.length) q.options = ["Sí", "No"];
            draw();
          });

          const tools = document.createElement("span");
          tools.className = "tools";
          const req = document.createElement("label");
          req.className = "check";
          const box = document.createElement("input");
          box.type = "checkbox";
          box.checked = q.required;
          box.addEventListener("change", () => {
            q.required = box.checked;
            save();
          });
          req.append(box, " Obligatoria");
          tools.append(
            req,
            iconButton("↑", "Subir", () => move(i, -1)),
            iconButton("↓", "Bajar", () => move(i, 1)),
            iconButton("×", "Quitar pregunta", () => {
              questions.splice(i, 1);
              draw();
            }),
          );
          li.append(num, label, kind, tools);

          if (withOptions.includes(q.kind)) {
            const wrap = document.createElement("label");
            wrap.className = "field opts";
            wrap.append("Opciones (una por línea)");
            const area = document.createElement("textarea");
            area.rows = Math.max(2, q.options.length);
            area.value = q.options.join("\n");
            area.addEventListener("input", () => {
              q.options = area.value.split("\n").map((s) => s.trim()).filter(Boolean);
              save();
            });
            wrap.append(area);
            li.append(wrap);
          }
          return li;
        }),
      );
      save();
    }

    $("[data-builder-add]", form).addEventListener("click", () => {
      questions.push({ id: "", label: "", kind: "radio", required: false, options: ["Sí", "No"] });
      draw();
      $("input", list.lastElementChild).focus();
    });
    draw();
  });
})();
