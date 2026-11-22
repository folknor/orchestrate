// One background task a subagent started: the task's id and the id of the
// tool use that started it, which places the start in the agent's transcript.
export type StartedTask = { task: string; toolUse: string }

// Background tasks one subagent started, in launch order.
export type StartedTasks = StartedTask[]

declare module 'claude-code' {
  interface PluginState {
    'reap-subagent-tasks': {
      // Keyed by the subagent's agent id.
      started: StateFamily<StartedTasks>
    }
  }
}
