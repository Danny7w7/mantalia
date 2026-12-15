// Gráficas de informes. Cada <canvas data-chart> trae sus datos en JSON.
(() => {
  "use strict";
  if (typeof Chart === "undefined") return;

  const { number, money } = window.mantalia;
  const css = getComputedStyle(document.documentElement);
  const token = (name) => css.getPropertyValue(name).trim();
  const slot = (n) => token(`--slot-${n}`);
  const SURFACE = token("--surface");
  const INK = token("--text");
  const INK_2 = token("--muted");
  const GRID = "#e7e7e7";
  const AXIS = "#c2c2c2";

  Chart.defaults.font.family = getComputedStyle(document.body).fontFamily;
  Chart.defaults.font.size = 12;
  Chart.defaults.color = INK_2;
  Chart.defaults.animation = matchMedia("(prefers-reduced-motion: reduce)").matches ? false : { duration: 250 };

  // Línea vertical que sigue el puntero en las gráficas de línea.
  const crosshair = {
    id: "crosshair",
    afterDatasetsDraw(chart) {
      if (chart.config.type !== "line") return;
      const active = chart.tooltip?.getActiveElements?.() ?? [];
      if (!active.length) return;
      const { ctx, chartArea } = chart;
      const x = active[0].element.x;
      ctx.save();
      ctx.beginPath();
      ctx.moveTo(x, chartArea.top);
      ctx.lineTo(x, chartArea.bottom);
      ctx.lineWidth = 1;
      ctx.strokeStyle = AXIS;
      ctx.stroke();
      ctx.restore();
    },
  };

  const trim = (v, d) => Number(v.toFixed(d)).toString().split(".")[1]?.length ?? 0;

  // Ejes: números cortos para que no ocupen espacio.
  function short(v) {
    const a = Math.abs(v);
    if (a >= 1e6) return `${number(v / 1e6, trim(v / 1e6, 1))} M`;
    if (a >= 1e4) return `${number(v / 1e3, trim(v / 1e3, 1))} mil`;
    return number(v, trim(v, 2));
  }

  document.querySelectorAll("canvas[data-chart]").forEach((canvas) => {
    const d = JSON.parse(canvas.dataset.chart);
    const horizontal = d.kind === "hbar";
    const isLine = d.kind === "line";
    const full = (v) => (d.money ? (d.decimals ? window.mantalia.fmt.prefix + number(v, d.decimals) + window.mantalia.fmt.suffix : money(v)) : number(v, d.decimals) + (d.unit ? ` ${d.unit}` : ""));

    const bars = d.series.filter((s) => !s.line);
    const isDataEnd = (c) => {
      if (!d.stacked) return true;
      const i = c.dataIndex;
      const later = bars.slice(bars.findIndex((s) => s.name === c.dataset.label) + 1);
      return later.every((s) => !s.data[i]);
    };

    // En las líneas, el eje horizontal respeta la separación real entre fechas.
    const DAY = 864e5;
    const times = isLine && d.dates.length === d.labels.length ? d.dates.map((x) => Date.parse(x) / DAY) : null;

    const datasets = d.series.map((s) => {
      const color = slot(s.slot);
      if (s.line || isLine) {
        const many = d.labels.length > 40;
        return {
          type: "line",
          label: s.name,
          data: times ? s.data.map((y, i) => ({ x: times[i], y })) : s.data,
          borderColor: color,
          backgroundColor: color,
          borderWidth: 2,
          borderJoinStyle: "round",
          borderCapStyle: "round",
          pointRadius: many ? 0 : 4,
          pointHoverRadius: 6,
          pointBorderColor: SURFACE,
          pointBorderWidth: 2,
          pointHoverBorderColor: SURFACE,
          pointHoverBorderWidth: 2,
          pointHitRadius: 14,
          spanGaps: true,
          clip: 10, // los puntos del borde no se cortan
          tension: 0,
          order: 0,
        };
      }
      return {
        type: "bar",
        label: s.name,
        data: s.data,
        backgroundColor: color,
        hoverBackgroundColor: color,
        maxBarThickness: 24,
        categoryPercentage: 0.7,
        barPercentage: 0.9,
        borderColor: SURFACE,
        borderSkipped: false,
        // 2 px de separación entre segmentos apilados.
        borderWidth: (c) => (d.stacked && !isDataEnd(c) ? { top: 2, bottom: 0, left: 0, right: 0 } : 0),
        borderRadius: (c) => {
          if (!isDataEnd(c)) return 0;
          return horizontal
            ? { topLeft: 0, bottomLeft: 0, topRight: 4, bottomRight: 4 }
            : { topLeft: 4, topRight: 4, bottomLeft: 0, bottomRight: 0 };
        },
        order: 1,
      };
    });

    if (horizontal) canvas.parentElement.style.height = `${Math.max(120, d.labels.length * 34 + 48)}px`;

    // Leyenda en HTML cuando hay dos o más series.
    if (d.series.length > 1) {
      const ul = document.createElement("ul");
      ul.className = "chart-legend";
      d.series.forEach((s) => {
        const li = document.createElement("li");
        const key = document.createElement("span");
        key.className = `swatch slot-${s.slot}${s.line ? " line" : ""}`;
        key.setAttribute("aria-hidden", "true");
        li.append(key, s.name);
        ul.append(li);
      });
      canvas.parentElement.before(ul);
    }

    const valueAxis = {
      stacked: d.stacked,
      beginAtZero: !isLine,
      border: { display: false },
      grid: { color: GRID, lineWidth: 1, drawTicks: false },
      ticks: { padding: 8, maxTicksLimit: 6, callback: (v) => short(v) },
    };
    const categoryAxis = {
      stacked: d.stacked,
      border: { color: AXIS },
      grid: { display: false },
      ticks: { color: horizontal ? INK : INK_2, maxRotation: 0, autoSkip: !horizontal, autoSkipPadding: 14 },
    };

    // Marcas en el primer día de cada mes (o días sueltos si el rango es corto).
    const dayLabel = (v) => {
      const t = new Date(v * DAY);
      const mm = String(t.getUTCMonth() + 1).padStart(2, "0");
      return t.getUTCDate() === 1 ? `${mm}/${t.getUTCFullYear()}` : `${String(t.getUTCDate()).padStart(2, "0")}/${mm}`;
    };
    const timeAxis = times && {
      type: "linear",
      border: { color: AXIS },
      grid: { display: false },
      min: Math.min(...times),
      max: Math.max(...times) + (Math.min(...times) === Math.max(...times) ? 1 : 0),
      afterBuildTicks: (axis) => {
        const first = new Date(axis.min * DAY);
        const months = [];
        for (let m = 1; ; m++) {
          const v = Date.UTC(first.getUTCFullYear(), first.getUTCMonth() + m, 1) / DAY;
          if (v > axis.max) break;
          months.push({ value: v });
        }
        if (months.length >= 2) {
          const step = Math.ceil(months.length / 8);
          axis.ticks = months.filter((_, i) => i % step === 0);
        } else {
          const step = Math.max(1, Math.ceil((axis.max - axis.min) / 6));
          axis.ticks = [];
          for (let v = axis.min; v <= axis.max; v += step) axis.ticks.push({ value: v });
        }
      },
      ticks: { color: INK_2, maxRotation: 0, autoSkip: false, callback: dayLabel },
    };

    new Chart(canvas, {
      type: isLine ? "line" : "bar",
      data: { labels: d.labels, datasets },
      plugins: [crosshair],
      options: {
        responsive: true,
        maintainAspectRatio: false,
        indexAxis: horizontal ? "y" : "x",
        interaction: { mode: "index", axis: horizontal ? "y" : "x", intersect: false },
        layout: { padding: { top: 6, right: 8 } },
        scales: horizontal ? { x: valueAxis, y: categoryAxis } : { x: timeAxis || categoryAxis, y: valueAxis },
        plugins: {
          legend: { display: false },
          tooltip: {
            backgroundColor: SURFACE,
            titleColor: INK_2,
            titleFont: { weight: 500 },
            bodyColor: INK,
            bodyFont: { weight: 600, size: 13 },
            footerColor: INK,
            borderColor: GRID,
            borderWidth: 1,
            padding: 10,
            cornerRadius: 8,
            usePointStyle: true,
            boxWidth: 14,
            boxPadding: 4,
            callbacks: {
              title: (items) => (items.length ? d.labels[items[0].dataIndex] : ""),
              label: (c) => {
                const v = horizontal ? c.parsed.x : c.parsed.y;
                if (v === null || Number.isNaN(v)) return null;
                return d.series.length > 1 ? `${full(v)}  ${c.dataset.label}` : full(v);
              },
              labelPointStyle: () => ({ pointStyle: "line", rotation: 0 }),
              labelColor: (c) => {
                const color = slot(d.series[c.datasetIndex].slot);
                return { borderColor: color, backgroundColor: color, borderWidth: 3 };
              },
              footer: (items) => {
                if (!d.stacked) return "";
                const total = items.filter((i) => i.dataset.type === "bar").reduce((a, i) => a + (horizontal ? i.parsed.x : i.parsed.y || 0), 0);
                return `${full(total)}  Total de costos`;
              },
            },
          },
        },
      },
    });
  });
})();
