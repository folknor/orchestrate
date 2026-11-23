import type { Register } from 'claude-code'

// An orchestrator waits for hours on background subagents, and a main session
// left untouched that long loses its prompt cache: the next turn pays a
// full-context re-read. Once the orchestrator arms the watch, this mod wakes the
// main session whenever it has been idle for most of the cache's hour, and tells
// it when a subagent crosses the context threshold, so it can have that agent
// stop cleanly before the harness has to. Unarmed, it does nothing, so loading it
// globally costs ordinary sessions nothing.

const TICK_MS = 30_000
// The prompt cache lives an hour; wake with a margin inside it.
const KEEP_ALIVE_MS = 55 * 60_000
// A subagent's tokenCount counts all its output on top of its last request's
// input, so it runs a little ahead of the real fill.
const CONTEXT_THRESHOLD = 0.9

const LIVE = new Set(['pending', 'running', 'waiting', 'idle'])

// A wake queued but not yet started; cleared when the next main turn ends.
let isWakeQueued = false

export const register: Register = on => {
  on('session.start', async ($, e, next) => {
    const result = await next(e)
    await $.tool.register({
      name: 'arm',
      description:
        'Arm the orchestrator watch for this session. Once armed, the session is ' +
        'woken with a keep-alive prompt after 55 minutes without a turn, which ' +
        'keeps the prompt cache warm and asks nothing, and is told when any ' +
        'subagent passes 90% of its context window. Call it once, from the main ' +
        'session, when an orchestration loop starts. `armed: false` disarms it.',
      inputSchema: {
        type: 'object',
        properties: { armed: { type: 'boolean', description: 'true to arm, false to disarm' } },
        required: ['armed'],
      },
      isDeferred: false,
    })

    $.clock.every(TICK_MS, () => {
      void (async () => {
        const armed = await $.state.get({ plugin: 'orchestrator-watch', key: 'armed' })
        if (armed.value !== true) return
        const now = await $.clock.now()

        for (const agent of await $.agent.list()) {
          if (!LIVE.has(agent.status) || agent.contextWindowSize === undefined) continue
          if (agent.tokenCount < CONTEXT_THRESHOLD * agent.contextWindowSize) continue
          const warned = await $.state.get({
            plugin: 'orchestrator-watch',
            key: 'warned',
            id: agent.id,
          })
          if (warned.value === true) continue
          await $.state.set({ plugin: 'orchestrator-watch', key: 'warned', id: agent.id }, true)
          const percent = Math.round((100 * agent.tokenCount) / agent.contextWindowSize)
          void $.prompt.submit({
            text:
              `Subagent "${agent.description}" (agent id ${agent.id}) is at ${percent}% ` +
              'of its context window. Send a message to it asking it to wind down to ' +
              'a clean stopping point. After it does, launch a fresh agent to finish ' +
              'the assignment if necessary.',
          })
        }

        const last = await $.state.get({ plugin: 'orchestrator-watch', key: 'lastTurnEnd' })
        if (isWakeQueued || now - (last.value ?? now) < KEEP_ALIVE_MS) return
        isWakeQueued = true
        void $.prompt.submit({
          text: 'Keep-alive flush triggered; the next one comes after 55 minutes without a turn.',
        })
      })().catch(error => $.ui.log(`orchestrator-watch: tick failed: ${String(error)}`))
    })

    return result
  })

  on('turn.complete', async ($, e, next) => {
    const result = await next(e)
    if (e.agentId === undefined) {
      isWakeQueued = false
      await $.state.set({ plugin: 'orchestrator-watch', key: 'lastTurnEnd' }, await $.clock.now())
    }
    return result
  })

  on('tool.run', { tool: 'mcp__orchestrator-watch__arm' }, async ($, e) => {
    if (e.agentId !== undefined) return { deny: 'Only the main session arms the watch.' }
    const armed = (e as unknown as { armed?: unknown }).armed === true
    await $.state.set({ plugin: 'orchestrator-watch', key: 'armed' }, armed)
    await $.state.set({ plugin: 'orchestrator-watch', key: 'lastTurnEnd' }, await $.clock.now())
    return {
      result: armed
        ? 'Armed: keep-alive after 55 minutes without a turn, and a report when a subagent passes 90% of its context.'
        : 'Disarmed.',
    }
  })
}
