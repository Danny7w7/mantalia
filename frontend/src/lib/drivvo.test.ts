import { describe, expect, it } from 'vitest'
import { parseDrivvo } from '@/lib/drivvo'
import { buildUnits } from '@/lib/fleet'

const NAME = 'ABC12D Moto de prueba'
const FILE = `
#Vehículo

"Nombre del vehículo","Activo","Tipo de vehículo","Marca","Modelo","Matrícula","Año","Notas",
"${NAME}","Sí","Motocicleta","Marca","Modelo 125","ABC12D","2021","",

#Gasto

"Nombre del vehículo","Odómetro (km)","Fecha","Costo total","Tipo de gasto","Conductor","Motivo","Notas"
"${NAME}","900","08/10/2026 09:40","343000","Soat","Ana Ruiz","",""
"${NAME}","0","04/08/2026 10:51","90000","GPS","","","Con ""chip"", instalado"

#Servicio

"Nombre del vehículo","Odómetro (km)","Fecha","Costo total","Tipo de servicio","Local del servicio","Conductor","Notas"
"${NAME}","1000","01/12/2026 10:36","42000","Cambio de Aceite","Taller","Ana Ruiz",""
"${NAME}","1000","01/12/2026 10:36","3000","Tensar Cadena","Taller","Ana Ruiz",""

#Ingreso

"Nombre del vehículo","Odómetro (km)","Fecha","Valor","Tipo de ingreso","Conductor","Notas"
"${NAME}","2000","11/12/2026 22:43","50000","Carga","Ana Ruiz","Debe 2k"

#Recordatorio

"Nombre del vehículo","Tipo","Fecha","Odómetro (km)"
"${NAME}","Tensar Cadena","15/12/2026","1500"
"${NAME}","Nunca hecho","15/12/2026","1500"
`

describe('exportación de Drivvo', () => {
  const data = parseDrivvo(FILE)
  const [unit] = buildUnits(data, '2026-12-15')

  it('arma el vehículo con su última lectura y su recorrido diario', () => {
    expect(unit?.vehicle).toMatchObject({
      plate: 'ABC-12D',
      type: 'motorcycle',
      year: 2021,
      status: 'active',
      odometer: 2000,
      averageDailyKm: 100,
    })
    expect(unit?.driver?.name).toBe('Ana Ruiz')
  })

  it('trae todos los servicios, también los que solo tienen recordatorio', () => {
    expect(data.services.map((s) => s.name)).toEqual([
      'Cambio de Aceite',
      'Tensar Cadena',
      'Nunca hecho',
    ])
  })

  it('conserva la nota de cada pago y no inventa el medio ni la mora', () => {
    expect(unit?.payments[0]).toMatchObject({
      paidOn: '2026-12-11',
      amount: 50_000,
      method: null,
      note: 'Debe 2k',
    })
    expect(unit?.contract).toBeNull()
    expect(unit?.finance).toBeNull()
  })

  it('separa los documentos, con vencimiento estimado, de los demás gastos', () => {
    expect(data.documents).toHaveLength(1)
    expect(data.documents[0]).toMatchObject({ expiresOn: '2027-10-08', estimated: true })
    expect(data.expenses).toMatchObject([
      { items: [{ name: 'GPS' }], note: 'Con "chip", instalado' },
    ])
  })

  it('deduce el intervalo del recordatorio desde el último servicio igual', () => {
    expect(data.maintenancePlans).toHaveLength(1)
    expect(data.maintenancePlans[0]).toMatchObject({
      everyKm: 500,
      every: { count: 14, unit: 'day' },
    })
    expect(unit?.plans[0]).toMatchObject({ kmLeft: -500, tone: 'danger' })
  })

  it('rechaza un archivo que no es de Drivvo', () => {
    expect(() => parseDrivvo('placa,valor\nABC123,1000')).toThrow('no es una exportación')
  })
})
