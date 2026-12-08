<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { ApiClient, errorMessage } from '../api'
import type {
  AgentConnectionType,
  NexusAgentStatus,
  NexusDetectionState,
  User,
} from '../types'

const props = defineProps<{
  api: ApiClient
  user: User
}>()

const emit = defineEmits<{
  detected: [state: NexusDetectionState]
}>()

const state = ref<NexusDetectionState | null>(null)
const nexusRootPath = ref('')
const nexusDataDir = ref('')
const loading = ref(true)
const busy = ref(false)
const error = ref('')
const notice = ref('')

const isAdmin = computed(() => props.user.role === 'admin')

function connectionLabel(type: AgentConnectionType): string {
  switch (type) {
    case 'a2a':
      return 'Agente local (a2a)'
    case 'cli':
      return 'CLI de usuario (cli)'
    case 'foundry':
      return 'Foundry (foundry)'
  }
}

function statusLabel(status: NexusAgentStatus): string {
  switch (status) {
    case 'active':
      return 'Activo'
    case 'unavailable':
      return 'Conexión no disponible'
    case 'revoked':
      return 'Revocado — solo lectura'
    case 'absent':
      return 'Ausente — solo lectura'
  }
}

function applyState(next: NexusDetectionState) {
  state.value = next
  if (isAdmin.value) {
    if (next.nexus_root_path !== null) nexusRootPath.value = next.nexus_root_path
    nexusDataDir.value = next.nexus_data_dir ?? ''
  }
}

async function loadState() {
  loading.value = true
  error.value = ''
  try {
    applyState(await props.api.nexusDetection())
  } catch (cause) {
    error.value = errorMessage(cause)
  } finally {
    loading.value = false
  }
}

async function saveAndDetect() {
  if (!isAdmin.value || busy.value) return
  busy.value = true
  error.value = ''
  notice.value = ''
  try {
    const next = await props.api.configureNexusDetection({
      nexus_root_path: nexusRootPath.value.trim(),
      nexus_data_dir: nexusDataDir.value.trim() ? nexusDataDir.value.trim() : null,
    })
    applyState(next)
    notice.value =
      next.agents.length === 0
        ? 'Instalación de SIPI Nexus validada. No hay agentes registrados en este momento.'
        : `Detección completada: ${next.summary.total} agente(s) sincronizado(s) (${next.summary.added} nuevo(s), ${next.summary.updated} actualizado(s), ${next.summary.revoked_or_absent} revocado(s) o ausente(s)).`
    emit('detected', next)
  } catch (cause) {
    error.value = errorMessage(cause)
  } finally {
    busy.value = false
  }
}

async function detectNow() {
  if (!isAdmin.value || busy.value || !state.value?.configured) return
  busy.value = true
  error.value = ''
  notice.value = ''
  try {
    const next = await props.api.detectNexusAgents()
    applyState(next)
    notice.value =
      next.agents.length === 0
        ? 'Detección completada. No hay agentes registrados en SIPI Nexus en este momento.'
        : `Detección actualizada: ${next.summary.total} agente(s) en seguimiento (${next.summary.added} nuevo(s), ${next.summary.updated} actualizado(s), ${next.summary.revoked_or_absent} revocado(s) o ausente(s)).`
    emit('detected', next)
  } catch (cause) {
    error.value = errorMessage(cause)
    try {
      applyState(await props.api.nexusDetection())
    } catch {
      // Keep the primary detection error visible.
    }
  } finally {
    busy.value = false
  }
}

onMounted(loadState)
</script>

<template>
  <section class="nexus-detection" aria-labelledby="nexus-detection-heading" :aria-busy="busy || loading">
    <div class="nexus-header">
      <div>
        <h2 id="nexus-detection-heading">Detectar en SIPI Nexus</h2>
        <p class="nexus-lead">
          Sincroniza los agentes locales de SIPI-brain leyendo en modo solo lectura el registro local de SIPI Nexus,
          sin leer archivos de entorno ni credenciales.
        </p>
      </div>
      <button type="button" :disabled="loading || busy" @click="loadState">
        Actualizar estado
      </button>
    </div>

    <p v-if="error" role="alert" class="error">{{ error }}</p>
    <p v-if="notice" role="status" class="notice">{{ notice }}</p>
    <p v-if="state?.last_status === 'error' && state.last_error_message" role="alert" class="warning">
      Último diagnóstico de sincronización: {{ state.last_error_message }}
    </p>
    <p v-if="loading && !state" role="status">Cargando estado de detección de SIPI Nexus…</p>

    <template v-if="state">
      <div class="summary-grid" aria-label="Resumen de detección de SIPI Nexus">
        <div class="summary-card">
          <small>Estado de origen</small>
          <strong>{{ state.configured ? 'Configurado' : 'Sin configurar' }}</strong>
        </div>
        <div class="summary-card">
          <small>Total detectados</small>
          <strong>{{ state.summary.total }}</strong>
        </div>
        <div class="summary-card">
          <small>Nuevos / Actualizados</small>
          <strong>{{ state.summary.added }} / {{ state.summary.updated }}</strong>
        </div>
        <div class="summary-card">
          <small>Revocados o ausentes</small>
          <strong>{{ state.summary.revoked_or_absent }}</strong>
        </div>
      </div>

      <p v-if="state.last_detected_at" class="last-sync">
        Última detección registrada: {{ state.last_detected_at }}
      </p>

      <form v-if="isAdmin" name="nexus-detection-config" class="config-form" @submit.prevent="saveAndDetect">
        <h3>Configuración local de SIPI Nexus</h3>
        <label>
          Ruta local de SIPI Nexus
          <input
            v-model="nexusRootPath"
            name="nexus-root-path"
            required
            :disabled="busy"
            placeholder="C:\Users\equipo\projects\sipe-sipi-nexus"
          />
        </label>
        <label>
          Directorio de datos de SIPI Nexus (opcional)
          <input
            v-model="nexusDataDir"
            name="nexus-data-dir"
            :disabled="busy"
            placeholder="Opcional: carpeta donde reside registry.db"
          />
        </label>
        <div class="actions">
          <button type="submit" :disabled="busy || !nexusRootPath.trim()">
            {{ busy ? 'Detectando…' : 'Guardar y detectar en SIPI Nexus' }}
          </button>
          <button
            type="button"
            :disabled="busy || !state.configured"
            @click="detectNow"
          >
            Detectar ahora
          </button>
        </div>
      </form>

      <p v-else role="status" class="readonly-banner">
        Vista de solo lectura. Solo el administrador puede configurar la ruta local de SIPI Nexus o ejecutar
        detecciones manuales.
      </p>

      <div class="agents-section">
        <h3>Agentes detectados desde SIPI Nexus</h3>
        <p v-if="!state.configured" role="status" class="empty-box">
          SIPI Nexus aún no está configurado en esta instancia de SIPI-brain.
        </p>
        <p v-else-if="state.agents.length === 0" role="status" class="empty-box">
          No hay agentes registrados en SIPI Nexus en este momento.
        </p>
        <table v-else aria-label="Listado de agentes detectados en SIPI Nexus">
          <thead>
            <tr>
              <th>Identidad</th>
              <th>Nombre</th>
              <th>Tipo de conexión</th>
              <th>Puerto</th>
              <th>Estado</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="agent in state.agents" :key="agent.agent_id">
              <td>{{ agent.agent_id }}</td>
              <td>{{ agent.name }}</td>
              <td>{{ connectionLabel(agent.connection_type) }}</td>
              <td>{{ agent.port !== null ? `Puerto ${agent.port}` : 'Sin puerto configurado' }}</td>
              <td>
                <span class="status-pill" :class="`status-${agent.nexus_status}`">
                  {{ statusLabel(agent.nexus_status) }}
                </span>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </template>
  </section>
</template>

<style scoped>
.nexus-detection {
  display: flex;
  flex-direction: column;
  gap: 1rem;
}
.nexus-header {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  gap: 1rem;
  flex-wrap: wrap;
}
.nexus-header h2 {
  margin: 0 0 0.25rem;
}
.nexus-lead {
  margin: 0;
  color: #425a6c;
  font-size: 0.92rem;
}
.notice {
  background: #eaf6ee;
  border-left: 4px solid #2b7a4b;
  color: #1c5332;
  padding: 0.7rem 0.9rem;
  margin: 0;
}
.readonly-banner {
  background: #f2f5f7;
  border-left: 4px solid #536975;
  color: #2f4350;
  padding: 0.7rem 0.9rem;
  margin: 0;
}
.summary-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(170px, 1fr));
  gap: 0.75rem;
}
.summary-card {
  border: 1px solid #d2dde4;
  border-radius: 8px;
  background: #f9fbfc;
  padding: 0.75rem 0.9rem;
  display: flex;
  flex-direction: column;
  gap: 0.2rem;
}
.summary-card strong {
  font-size: 1.05rem;
  color: #172b37;
}
.last-sync {
  margin: 0;
  font-size: 0.85rem;
  color: #536975;
}
.config-form {
  border: 1px solid #d2dde4;
  border-radius: 8px;
  padding: 1rem;
  background: #fafcfd;
}
.config-form h3,
.agents-section h3 {
  margin: 0 0 0.5rem;
}
.empty-box {
  border: 1px dashed #9cb0bc;
  border-radius: 8px;
  padding: 0.9rem;
  background: #f8fafb;
  color: #425a6c;
}
.status-pill {
  display: inline-block;
  border-radius: 999px;
  padding: 0.15rem 0.6rem;
  font-size: 0.82rem;
  font-weight: 600;
}
.status-active {
  background: #e5f5ec;
  color: #195e36;
}
.status-unavailable {
  background: #fff3d6;
  color: #7c5407;
}
.status-revoked,
.status-absent {
  background: #eef1f4;
  color: #4a5a66;
}
</style>
