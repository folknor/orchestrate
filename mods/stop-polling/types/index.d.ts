// One background task an agent started: the task's id, as its completion
// notification names it, and the path of the file its output goes to.
export type BackgroundTask = { task: string; path: string }

// Background tasks one agent started, in launch order.
export type BackgroundTasks = BackgroundTask[]

declare module 'claude-code' {
  interface PluginState {
    'stop-polling': {
      // Keyed by the agent id, or 'main' for the main session.
      started: StateFamily<BackgroundTasks>
    }
  }
}
