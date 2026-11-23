// The thresholds the watch runs at: the defaults unless the arm call gave
// smaller ones to test with.
export type WatchSettings = { keepAliveMinutes: number; contextPercent: number }

declare module 'claude-code' {
  interface PluginState {
    'orchestrator-watch': {
      // Whether the orchestrator armed the watch in this session.
      armed: boolean
      // The thresholds the arm call set.
      settings: WatchSettings
      // When the main loop last finished a turn, in milliseconds since the epoch.
      lastTurnEnd: number
      // Keyed by subagent id: whether it was already reported over the threshold.
      warned: StateFamily<boolean>
    }
  }
}
