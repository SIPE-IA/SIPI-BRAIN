# Quickstart: validar la feature

Requisitos: Docker Desktop (con inicio automático), los dos repositorios y la IP del PC. Comandos en PowerShell desde la raíz de Brain; los archivos de `deploy/docker/` se crean al implementar.

## Arranque

```powershell
./deploy/docker/setup.ps1 -LanIp 10.1.10.123
docker compose -f deploy/docker/compose.yaml up -d --build
New-NetFirewallRule -DisplayName "SIPI Nexus" -Direction Inbound -LocalPort 9443 -Protocol TCP -Action Allow   # como administrador
```

Después: crear administrador y usuarios, cargar datos de prueba y registrar los dos agentes, según `deploy/docker/README.md`.

## Escenarios

| # | Prueba | Esperado |
|---|---|---|
| 1 | Desde el equipo de Vanessa: `Test-NetConnection <IP> -Port 9443` | `True` |
| 2 | Cada persona sigue [guia-vanessa.md](./guia-vanessa.md) | `/mcp` muestra `sipi-nexus` en los dos |
| 3 | Cada una guarda una nota inventada en Alfa | en https://localhost:8443 cada nota está en el bloque de su autor |
| 4 | Cada una pide contexto de Alfa | los mismos fragmentos, salidos de Brain |
| 4b | Vanessa guarda una nota nueva y Kevin pide contexto de Alfa (y al revés) | la nota llega en menos de 1 minuto, sin aprobar nada |
| 5 | Vanessa pide contexto de Beta | `denied`, sin contenido |
| 6 | Sin credencial, con una errónea y por `http://` | rechazado |
| 7 | Desde el equipo de Vanessa: puertos 8443, 8080, 5432, 41242 | todos cerrados |
| 8 | `docker compose -f deploy/docker/compose.yaml restart` y reiniciar el PC | datos intactos; los dos Codex funcionan sin reconfigurar |
| 9 | Revisar la configuración | sin variables `SIPIBRAIN_*_MODEL` |
