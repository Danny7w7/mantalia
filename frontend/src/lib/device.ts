/**
 * Con mouse conviene llevar el foco al campo que falta; en celular eso abriría
 * el teclado y taparía un formulario que ya viene lleno.
 */
export const hasMouse = () => window.matchMedia('(hover: hover)').matches
