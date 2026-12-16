// Evita enviar dos veces el mismo formulario.
document.addEventListener("submit", (e) => {
  const form = e.target;
  if (form.dataset.sending) e.preventDefault();
  form.dataset.sending = "1";
});
// Al volver atrás, el navegador puede mostrar la página como quedó.
window.addEventListener("pageshow", (e) => {
  if (e.persisted) document.querySelectorAll("form").forEach((f) => delete f.dataset.sending);
});
