# Conectar tu Codex a SIPI Nexus

Usa solo datos inventados. Son menos de 10 minutos.

Quien administra SIPI te entrega por un canal privado: la **IP** de su PC, el archivo **`sipi-ca.crt`** y tu **credencial**. Los comandos son para PowerShell en Windows.

## 1. Comprobar que llegas al PC servidor

Conéctate a la red o VPN de la empresa y ejecuta:

```powershell
Test-NetConnection <IP> -Port 9443
```

`TcpTestSucceeded : True` significa que hay camino. Si es `False`, no sigas: mira la tabla del final.

## 2. Instalar el certificado

Guarda `sipi-ca.crt` en `Descargas` y ejecuta:

```powershell
[Environment]::SetEnvironmentVariable("CODEX_CA_CERTIFICATE", "$HOME\Downloads\sipi-ca.crt", "User")
```

Codex usa ese archivo para confiar en el servidor; no lo muevas ni lo borres. Nunca desactives la verificación del certificado.

## 3. Configurar tu correo y tu credencial

Usa el correo que te indicó quien administra SIPI; si su dominio no está permitido, se rechaza.

```powershell
New-Item -ItemType Directory -Force "$HOME\.nexus" | Out-Null
Set-Content "$HOME\.nexus\user.json" '{"person_email": "<tu correo>"}' -Encoding ascii
[Environment]::SetEnvironmentVariable("NEXUS_TOKEN", "<tu credencial>", "User")
```

## 4. Agregar el MCP

Abre una terminal **nueva** y ejecuta:

```powershell
codex mcp add sipi-nexus --url https://<IP>:9443/mcp --bearer-token-env-var NEXUS_TOKEN
New-Item -ItemType Directory -Force "$HOME\sipi-prueba" | Out-Null
Set-Location "$HOME\sipi-prueba"
Set-Content .nexus.json '{"company_id": "company-a", "client_id": "pilot-client-alfa", "project_id": "pilot-project-alfa", "purpose": "estimate"}' -Encoding ascii
```

## 5. Verificar

En esa carpeta abre `codex` y escribe `/mcp`: debe aparecer `sipi-nexus` con sus herramientas. Luego pídele:

1. «Guarda en Nexus esta nota inventada: *la prueba de mi equipo usa el color verde*.»
2. «Pide a Nexus el contexto de este proyecto.»

Lo esperado es `accepted` y luego `delivered` con el contexto del proyecto Alfa. Si Codex pide permiso para usar una herramienta o leer un archivo, acéptalo.

Si Codex no logra leer los archivos (error de su sandbox en Windows), pégale los datos en el mensaje: «company_id company-a, client_id pilot-client-alfa, project_id pilot-project-alfa, purpose estimate, person_email vanessa@example.test».

## Si falla

| Lo que ves | Causa probable | Qué hacer |
|---|---|---|
| `TcpTestSucceeded : False` | Red o firewall | Pide a quien administra SIPI que ejecute el mismo comando en su PC. Si a él le da `True` y a ti `False`, el bloqueo está en el firewall de su PC o en la red. Si el firewall ya tiene la regla del puerto 9443, es la red o la VPN. |
| Error de certificado | Variable o archivo | Repite el paso 2 y abre una terminal nueva. |
| 401 o `denied` al conectar | Credencial mal copiada o revocada | Pide una nueva a quien administra SIPI. |
| Antes funcionaba y ahora no | El PC servidor cambió de IP o está apagado | Pide la IP actual, ejecuta `codex mcp remove sipi-nexus` y repite el comando `codex mcp add`. El certificado sigue siendo el mismo. |
