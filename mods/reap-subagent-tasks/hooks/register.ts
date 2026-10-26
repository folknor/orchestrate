import type { Register } from 'claude-code'

// A subagent that hands back its report while a background command it started
// is still running gets woken by that command's exit, possibly long after its
// prompt cache has lapsed, and pays a full-context re-read for nothing. When its
// turn ends after the hand-back with such a command live, send it back once to
// stop its own tasks while the cache is still warm.

// Agents already sent back once this load.
const nudged = new Set<string>()

export const register: Register = on => {
  on('tool.call', { tool: 'Bash' }, async ($, e, next) => {
    const ran = await next(e)
    const agentId = e.agentId
    if (agentId === undefined || ran.deny !== undefined || ran.isError === true) {
      return ran
    }
    const taskId = ran.result.backgroundTaskId
    if (taskId === undefined) return ran

    // Parallel calls in one turn can race; retry on a version miss.
    for (let attempt = 0; attempt < 5; attempt++) {
      const held = await $.state.get({ plugin: 'reap-subagent-tasks', key: 'tasks', id: agentId })
      const written = await $.state.set(
        { plugin: 'reap-subagent-tasks', key: 'tasks', id: agentId },
        [...(held.value ?? []), taskId],
        { ifVersion: held.version },
      )
      if (written.isSet) break
    }
    return ran
  })

  on('classic.SubagentStop', async ($, e, next) => {
    const result = await next(e)
    const started = await $.state.get({ plugin: 'reap-subagent-tasks', key: 'tasks', id: e.agent_id })
    const mine = started.value ?? []
    const live = (e.background_tasks ?? []).filter(task => mine.includes(task.id))
    if (live.length === 0) return result

    // An agent that ends its turn to wait on its own command before reporting
    // is doing the right thing; only a stop after the hand-back is a leak.
    const messages = await $.session.messages({ agentId: e.agent_id })
    if (!Array.isArray(messages)) return result
    const handedBack = messages.some(message =>
      message.toolUses.some(use => use.tool === 'SubagentHandback'),
    )
    if (!handedBack) return result

    const list = live.map(task => `- ${task.id}: ${task.command ?? task.description}`).join('\n')
    // A `block` here is ignored once the agent has handed back, so wake it with
    // a message instead, as SendMessage would. Once per agent: a second stop
    // with tasks still live is logged rather than nudged again.
    if (nudged.has(e.agent_id)) {
      $.ui.log(`${$.plugin.name}: agent ${e.agent_id} stopped with tasks still running:\n${list}`)
      return result
    }
    nudged.add(e.agent_id)
    await $.session.send({
      to: { agentId: e.agent_id },
      text:
        'Your report has been delivered, but background commands you started are still running:\n' +
        `${list}\n` +
        'Stop each one with TaskStop now, then end your turn. Do not send another report.',
    })
    return result
  })
}
