// Background task ids one subagent started, in launch order.
export type TaskIds = string[]

declare module 'claude-code' {
  interface PluginState {
    'reap-subagent-tasks': {
      // Keyed by the subagent's agent id.
      tasks: StateFamily<TaskIds>
    }
  }
}
