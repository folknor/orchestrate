declare module 'claude-code' {
  interface PluginState {
    'orchestrator-watch': {
      // Whether the orchestrator armed the watch in this session.
      armed: boolean
      // When the main loop last finished a turn, in milliseconds since the epoch.
      lastTurnEnd: number
      // Keyed by subagent id: whether it was already reported over the threshold.
      warned: StateFamily<boolean>
    }
  }
}
