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

    // A subagent's transcript stores no tool results, so the task id cannot be
    // read back from its messages later; the tool-use id can, and places the
    // start. Parallel calls in one turn can race; retry on a version miss.
    for (let attempt = 0; attempt < 5; attempt++) {
      const held = await $.state.get({ plugin: 'reap-subagent-tasks', key: 'started', id: agentId })
      const written = await $.state.set(
        { plugin: 'reap-subagent-tasks', key: 'started', id: agentId },
        [...(held.value ?? []), { task: taskId, toolUse: e.tool_use_id }],
        { ifVersion: held.version },
      )
      if (written.isSet) break
    }
    return ran
  })

  on('classic.SubagentStop', async ($, e, next) => {
    const result = await next(e)
    const key = { plugin: 'reap-subagent-tasks', key: 'started', id: e.agent_id } as const
    const started = await $.state.get(key)
    const liveIds = new Set((e.background_tasks ?? []).map(task => task.id))
    const mine = (started.value ?? []).filter(entry => liveIds.has(entry.task))
    // Forget tasks that have ended; a lost race only delays the pruning.
    if (mine.length !== (started.value ?? []).length) {
      await $.state.set(key, mine, { ifVersion: started.version })
    }
    if (mine.length === 0) return result

    // An agent that ends its turn to wait on its own command before reporting
    // is doing the right thing; only a stop after the hand-back is a leak. A
    // resumed agent carries the hand-back of its earlier run in the same
    // transcript, so the hand-back counts only if it follows the start of every
    // live task: one started after it belongs to the new run.
    const messages = await $.session.messages({ agentId: e.agent_id })
    if (!Array.isArray(messages)) return result
    const handBack = messages.findLastIndex(message =>
      message.toolUses.some(use => use.tool === 'SubagentHandback'),
    )
    if (handBack === -1) return result
    const toolUses = new Set(mine.map(entry => entry.toolUse))
    const lastStart = messages.findLastIndex(message =>
      message.toolUses.some(use => toolUses.has(use.tool_use_id)),
    )
    if (lastStart > handBack) return result

    const live = (e.background_tasks ?? []).filter(task =>
      mine.some(entry => entry.task === task.id),
    )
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
