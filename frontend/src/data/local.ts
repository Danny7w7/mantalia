import { attachContracts, type ContractSheet } from '@/lib/attach-contracts'
import { parseDrivvo } from '@/lib/drivvo'
import type { FleetData } from '@/types/fleet'

/**
 * Solo con `npm run dev:local`: si existe `local/drivvo.csv`, reemplaza los datos de prueba,
 * y `local/contratos.json` le agrega conductores y tarifas. La carpeta `local/`
 * está fuera de Git porque trae datos reales.
 */
export async function loadLocalFleet(): Promise<FleetData | null> {
  const file = await fetchLocal('drivvo.csv')
  if (!file) return null
  // Drivvo exporta en Windows-1252, no en UTF-8.
  const data = parseDrivvo(new TextDecoder('windows-1252').decode(await file.arrayBuffer()))
  const contracts = await fetchLocal('contratos.json')
  return contracts ? attachContracts(data, (await contracts.json()) as ContractSheet[]) : data
}

async function fetchLocal(name: string): Promise<Response | null> {
  const response = await fetch(`${import.meta.env.BASE_URL}local/${name}`)
  // Si el archivo no existe, Vite responde con la página principal.
  const missing = !response.ok || response.headers.get('content-type')?.includes('text/html')
  return missing ? null : response
}
