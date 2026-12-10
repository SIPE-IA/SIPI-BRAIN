# Guía de validación

Pendiente de implementación: ningún escenario se ha ejecutado. Usar datos sintéticos.

## Requisitos
Servidor Windows con PostgreSQL 18 y `pgvector` 0.8.7, certificado y nombre DNS interno, y un segundo equipo en la misma red.

## Pruebas automatizadas
```powershell
make check
make test
```

## Escenarios

| # | Acción | Resultado esperado | Cubre |
|---|---|---|---|
| 1 | Ejecutar `deploy/install.ps1` y reiniciar | Servicio disponible en menos de 5 min | SC-001, SC-002 |
| 2 | Entrar desde otro equipo por `https` | Inicio de sesión correcto | US1 |
| 3 | Pedir `/api/nexus-exchange/v1/projections` desde otro equipo | `404` | FR-006 |
| 4 | Fallar la contraseña repetidamente | Bloqueo temporal | FR-004 |
| 5 | Enviar un aporte con RFD válido | Registro «sin revisar» en la empresa correcta | FR-025, FR-027 |
| 6 | Enviar sin RFD, y con un secreto sintético | Nada guardado | SC-008 |
| 7 | 100 ediciones simultáneas desde dos clientes | Ningún aporte perdido; conflictos visibles | SC-004 |
| 8 | Repetir un mismo envío | Un solo registro | FR-015 |
| 9 | Detener Brain, aportar, arrancarlo | Se entrega solo | FR-028 |

Detalles: [contratos](contracts/) y [modelo de datos](data-model.md).
