import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { ApiError, loadAccount } from '@/data/api'
import '@/index.css'

const root = document.getElementById('root')
if (!root) throw new Error('Falta el elemento #root en index.html')

async function start(container: HTMLElement) {
  try {
    await loadAccount()
  } catch (error) {
    if (error instanceof ApiError && error.goto) {
      window.location.replace(error.goto)
      return
    }
    // Sin conexión, la app muestra el error y el botón para reintentar.
  }
  // Después de la cuenta: los formatos toman de ahí la moneda y la zona horaria.
  const { App } = await import('@/App')
  createRoot(container).render(
    <StrictMode>
      <App />
    </StrictMode>,
  )
}

void start(root)
