import type { EngineInterface, Register } from 'claude-code'
import type { BackgroundTask } from '../types'

// An agent waiting on a background command or a background subagent should end
// its turn: the harness wakes it with a notification when the task exits. Some
// agents instead read the task's output file over and over, one turn per read,
// each turn re-sending the whole context and adding a tool call and a
// "Waiting." line to it. Record every background task an agent starts, and
// refuse its reads of that task's output file until the task's completion
// notification is in its transcript, while an orchestration loop has armed
// orchestrator-watch.

const refusal = (task: string) =>
  `Background task ${task} is still running. Do not poll its output. End your turn ` +
  'now; you will be woken by a notification when it exits, and can read the output then.'

async function remember($: EngineInterface, agentId: string | undefined, entry: BackgroundTask) {
  // Parallel calls in one turn can race; retry on a version miss.
  const id = agentId ?? 'main'
  for (let attempt = 0; attempt < 5; attempt++) {
    const held = await $.state.get({ plugin: 'stop-polling', key: 'started', id })
    const written = await $.state.set(
      { plugin: 'stop-polling', key: 'started', id },
      [...(held.value ?? []), entry],
      { ifVersion: held.version },
    )
    if (written.isSet) return
  }
}

// The first task of this agent's whose output file `mentions` names and whose
// completion notification has not reached the agent, if any.
async function livePolled(
  $: EngineInterface,
  agentId: string | undefined,
  mentions: (path: string) => boolean,
): Promise<BackgroundTask | undefined> {
  // Only an orchestration loop waits on its tasks; outside one the user may ask
  // where a running command is stuck, and its output is the only answer. The
  // loop arms orchestrator-watch, and its flag covers the subagents too.
  const armed = await $.state.get({ plugin: 'orchestrator-watch', key: 'armed' })
  if (armed.value !== true) return undefined
  const id = agentId ?? 'main'
  const started = (await $.state.get({ plugin: 'stop-polling', key: 'started', id })).value ?? []
  const polled = started.filter(entry => mentions(entry.path))
  if (polled.length === 0) return undefined
  // The request as the model reads it, not the transcript rows: a notification
  // dequeued into a running turn is a `queued_command` attachment, which the
  // rows leave out but the request carries as a user content block.
  const messages = await $.session.messages(
    agentId === undefined ? { as: 'api' } : { as: 'api', agentId },
  )
  // Unreadable transcript: let the read through rather than strand the agent.
  if (!Array.isArray(messages)) return undefined
  const seen = messages
    .filter(message => message.role === 'user')
    .map(message => JSON.stringify(message.content))
  const notified = (task: string) => seen.some(text => text.includes(`<task-id>${task}</task-id>`))
  return polled.find(entry => !notified(entry.task))
}

export const register: Register = on => {
  on('tool.call', { tool: 'Read' }, async ($, e, next) => {
    const live = await livePolled($, e.agentId, path => path === e.file_path)
    if (live !== undefined) return { deny: refusal(live.task) }
    return next(e)
  })

  on('tool.call', { tool: 'Bash' }, async ($, e, next) => {
    const live = await livePolled($, e.agentId, path => e.command.includes(path))
    if (live !== undefined) return { deny: refusal(live.task) }
    const ran = await next(e)
    if (ran.deny !== undefined || ran.isError === true) return ran
    const { backgroundTaskId, backgroundOutputPath } = ran.result
    if (backgroundTaskId !== undefined && backgroundOutputPath !== undefined) {
      await remember($, e.agentId, { task: backgroundTaskId, path: backgroundOutputPath })
    }
    return ran
  })

  on('tool.call', { tool: 'Agent' }, async ($, e, next) => {
    const ran = await next(e)
    if (ran.deny !== undefined || ran.isError === true) return ran
    const launched = ran.result
    if ('status' in launched && launched.status === 'async_launched') {
      await remember($, e.agentId, { task: launched.agentId, path: launched.outputFile })
    }
    return ran
  })
}
