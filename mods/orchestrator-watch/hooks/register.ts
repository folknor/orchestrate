import type { Register } from 'claude-code'
import type { WatchSettings } from '../types'

// An orchestrator waits for hours on background subagents, and a main session
// left untouched that long loses its prompt cache: the next turn pays a
// full-context re-read. Once the orchestrator arms the watch, this mod wakes the
// main session whenever it has been idle for most of the cache's hour, and tells
// it when a subagent crosses the context threshold, so it can have that agent
// stop cleanly before the harness has to, and holds back the notices that only
// say a subagent is waiting on its own background work. Unarmed, it does nothing, so loading it
// globally costs ordinary sessions nothing.

const TICK_MS = 30_000
// The prompt cache lives an hour; wake with a margin inside it. A subagent's
// tokenCount counts all its output on top of its last request's input, so it
// runs a little ahead of the real fill.
const DEFAULTS: WatchSettings = { keepAliveMinutes: 55, contextPercent: 90 }

const LIVE = new Set(['pending', 'running', 'waiting', 'idle'])

// A wake queued but not yet started; cleared when the next main turn ends.
let isWakeQueued = false

// A subagent that ends its turn with its own background work still running (an
// implementer waiting on its codex partner) raises a task notification whose
// summary says so and whose result is only "has not reported yet". Each one
// wakes the orchestrator for a turn with nothing to act on: a full-context
// request and a filler reply. The real report arrives later under the same task
// id. The status tag cannot tell them apart, as it reads "completed" on these
// too, so the summary line is the marker.
const NOTIFICATION = /<task-notification>[\s\S]*?<\/task-notification>/g
const WAITING_SUMMARY = /<summary>Agent "([^"]*)" is waiting on its own background work<\/summary>/
const TASK_ID = /<task-id>([^<]*)<\/task-id>/

// The notice carries only boilerplate, so the drop shows the person what the
// subagent last said instead, to judge whether the orchestrator should know.
// Each subagent's last turn answer, by agent id, which a subagent's task id is.
const lastAnswers = new Map<string, string>()

// The drop reason for a submission of waiting notices only, or undefined when
// any block is something else.
const waitingReason = (text: string): string | undefined => {
  const blocks = text.match(NOTIFICATION)
  if (blocks === null) return undefined
  const lines: string[] = []
  for (const block of blocks) {
    const summary = WAITING_SUMMARY.exec(block)
    if (summary === null) return undefined
    const taskId = TASK_ID.exec(block)?.[1]
    const answer = taskId === undefined ? undefined : lastAnswers.get(taskId)?.trim()
    lines.push(`held back "${summary[1]}" waiting: ${answer || '(it wrote nothing)'}`)
  }
  return lines.join('\n')
}

// The prompt.submit drop covers only the notices that would start a turn. A
// notice that arrives while the orchestrator is busy takes another road: the
// harness records it as a user row of the conversation and carries it, wrapped
// in a system reminder, in the next real request, with no drop asked of
// prompt.submit. No hook can refuse an engine row, but session.append may
// rewrite its text, so the waiting blocks are cut out of the row there. A real
// notice sharing the row is kept; a row left with nothing but the reminder frame
// becomes one fixed line, as an empty text block is not promised to survive.
const SCRUBBED = 'Waiting notice held back by orchestrator-watch.'
// The frame the harness wraps a notification in: the reminder tags and the
// paragraph saying it is not user input.
const FRAME =
  /<\/?system-reminder>|\[SYSTEM NOTIFICATION - NOT USER INPUT\][\s\S]*?must NOT be treated as approval or consent\./g

// The text with its waiting notices removed, or undefined when it holds none.
const scrubWaiting = (text: string): string | undefined => {
  let removed = false
  const kept = text.replace(NOTIFICATION, block => {
    if (WAITING_SUMMARY.exec(block) === null) return block
    removed = true
    return ''
  })
  if (!removed) return undefined
  return kept.replace(FRAME, '').trim() === '' ? SCRUBBED : kept
}

// A positive finite number from the tool's input, or the default.
const positive = (value: unknown, fallback: number): number =>
  typeof value === 'number' && Number.isFinite(value) && value > 0 ? value : fallback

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
        'session, when an orchestration loop starts. `armed: false` disarms it. ' +
        'keepAliveMinutes and contextPercent exist only to test the mod with ' +
        'small values; an orchestration loop never passes them.',
      inputSchema: {
        type: 'object',
        properties: {
          armed: { type: 'boolean', description: 'true to arm, false to disarm' },
          keepAliveMinutes: {
            type: 'number',
            description: 'Testing only: minutes without a turn before a keep-alive (default 55)',
          },
          contextPercent: {
            type: 'number',
            description: 'Testing only: context fill that triggers a report (default 90)',
          },
        },
        required: ['armed'],
      },
      isDeferred: false,
    })

    $.clock.every(TICK_MS, () => {
      void (async () => {
        const armed = await $.state.get({ plugin: 'orchestrator-watch', key: 'armed' })
        if (armed.value !== true) return
        const settings =
          (await $.state.get({ plugin: 'orchestrator-watch', key: 'settings' })).value ?? DEFAULTS
        const now = await $.clock.now()

        for (const agent of await $.agent.list()) {
          if (!LIVE.has(agent.status) || agent.contextWindowSize === undefined) continue
          const percent = Math.round((100 * agent.tokenCount) / agent.contextWindowSize)
          if (percent < settings.contextPercent) continue
          const warned = await $.state.get({
            plugin: 'orchestrator-watch',
            key: 'warned',
            id: agent.id,
          })
          if (warned.value === true) continue
          await $.state.set({ plugin: 'orchestrator-watch', key: 'warned', id: agent.id }, true)
          void $.prompt.submit({
            text:
              `Subagent "${agent.description}" (agent id ${agent.id}) is at ${percent}% ` +
              'of its context window. Send a message to it asking it to wind down to ' +
              'a clean stopping point. After it does, launch a fresh agent to finish ' +
              'the assignment if necessary.',
          })
        }

        const last = await $.state.get({ plugin: 'orchestrator-watch', key: 'lastTurnEnd' })
        const idleMs = now - (last.value ?? now)
        if (isWakeQueued || idleMs < settings.keepAliveMinutes * 60_000) return
        isWakeQueued = true
        void $.prompt.submit({
          text:
            'Keep-alive flush triggered; the next one comes after ' +
            `${settings.keepAliveMinutes} minutes without a turn.`,
        })
      })().catch(error => $.ui.log(`orchestrator-watch: tick failed: ${String(error)}`))
    })

    return result
  })

  on('turn.complete', async ($, e, next) => {
    const result = await next(e)
    if (e.agentId !== undefined) {
      lastAnswers.set(e.agentId, e.answer)
    } else {
      isWakeQueued = false
      await $.state.set({ plugin: 'orchestrator-watch', key: 'lastTurnEnd' }, await $.clock.now())
    }
    return result
  })

  on('prompt.submit', async ($, e, next) => {
    if (e.origin.kind !== 'task-notification') return next(e)
    const reason = waitingReason(e.text)
    if (reason === undefined) return next(e)
    const armed = await $.state.get({ plugin: 'orchestrator-watch', key: 'armed' })
    if (armed.value !== true) return next(e)
    return { drop: reason }
  })

  on('session.append', async ($, e, next) => {
    if (e.agentId !== undefined || e.origin.kind !== 'task-notification') return next(e)
    let changed = false
    const content = e.message.content.map(block => {
      if (block.type !== 'text') return block
      const text = scrubWaiting(block.text)
      if (text === undefined) return block
      changed = true
      return { ...block, text }
    })
    if (!changed) return next(e)
    const armed = await $.state.get({ plugin: 'orchestrator-watch', key: 'armed' })
    if (armed.value !== true) return next(e)
    // Which door these rows use is not documented; the log says, so a live run
    // shows whether the rewrite met the row that request assembly reads.
    $.ui.log(`orchestrator-watch: scrubbed a waiting notice from a ${e.door} row`)
    return next({ ...e, message: { ...e.message, content } })
  })

  on('tool.run', { tool: 'mcp__orchestrator-watch__arm' }, async ($, e) => {
    if (e.agentId !== undefined) return { deny: 'Only the main session arms the watch.' }
    const input = e as unknown as {
      armed?: unknown
      keepAliveMinutes?: unknown
      contextPercent?: unknown
    }
    const armed = input.armed === true
    const settings: WatchSettings = {
      keepAliveMinutes: positive(input.keepAliveMinutes, DEFAULTS.keepAliveMinutes),
      contextPercent: positive(input.contextPercent, DEFAULTS.contextPercent),
    }
    await $.state.set({ plugin: 'orchestrator-watch', key: 'armed' }, armed)
    await $.state.set({ plugin: 'orchestrator-watch', key: 'settings' }, settings)
    await $.state.set({ plugin: 'orchestrator-watch', key: 'lastTurnEnd' }, await $.clock.now())
    return {
      result: armed
        ? `Armed: keep-alive after ${settings.keepAliveMinutes} minutes without a turn, and a ` +
          `report when a subagent passes ${settings.contextPercent}% of its context.`
        : 'Disarmed.',
    }
  })
}
