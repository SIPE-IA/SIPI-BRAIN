# Research

## R1. Cómo publicar la consola

- **Decisión**: contenedor `console` con `network_mode: service:proxy`; Caddy sirve `https://localhost:8444` hacia `127.0.0.1:8200`; el puerto se publica solo en `127.0.0.1`.
- **Motivo**: la consola ya escucha solo en loopback y rechaza otros nombres de host; así no hay que cambiarlo.
- **Descartado**: escuchar en `0.0.0.0` dentro del contenedor (relaja una protección).

## R2. Inicio de sesión

- **Decisión**: `POST /api/login` con correo y contraseña. La contraseña se fija por terminal con
  `docker compose exec console python -m monolith.infrastructure.password` y se guarda como hash scrypt con sal
  en el volumen de datos. La sesión reutiliza el emisor en memoria que ya existe (8 horas). Cinco fallos
  seguidos bloquean el acceso un minuto.
- **Motivo**: sin dependencias nuevas; el resto de la consola ya valida esos tokens y exige que el correo tenga el rol «agente».
- **Descartado**: contraseña en una variable de entorno (queda legible); cuenta corporativa (fuera de alcance).

## R3. Configuración sin personas escritas

- **Decisión**: `setup.ps1 -AdminEmail` genera `config/authority.json` desde una plantilla versionada (todos los roles con ese correo, empresa
  y proyectos de ejemplo) y `config/whitelist.json` con la lista vacía. La carpeta no se versiona y no se sobrescribe.
- **Motivo**: hoy esos datos están en archivos versionados de `test-data/`.

## R4. Permisos en los dos lados

- **Hallazgo**: para que un agente lea, Nexus exige una entrada en la lista blanca **y** SIPI Brain exige filas en
  `company_permissions`. Brain no ofrece pantalla ni comando para crearlas; hoy las carga `seed.sql`.
- **Decisión**: la persona edita un solo archivo y ejecuta `apply-permissions.ps1`, que sincroniza Brain a partir de él. Una entrada quitada se marca como revocada en Brain (no se borra: se conserva el historial), y el vencimiento de cada fila sale de la entrada.
- **Límite**: solo puede conceder sobre empresas y proyectos que ya existen en Brain; hoy solo los crea `examples.sql`. Crear empresas reales queda para otra spec.
- **Descartado**: pedir que edite el archivo y escriba SQL a mano; construir la pantalla (fuera de alcance).

## R5. Contenido para probar

- **Decisión**: `examples.sql`, opcional, crea una empresa y proyectos inventados con algunos registros; no crea
  usuarios ni agentes.
- **Motivo**: sin contenido no se puede comprobar que un permiso funciona (FR-011).

## R6. Instalación existente

- **Decisión**: los volúmenes se conservan (usuarios, agentes y contenido). El archivo de permisos nuevo arranca
  vacío, así que la guía indica volver a añadir las entradas.
