import type { On } from 'claude-code'
import { expect, test } from 'claude-code/testing'

const OUT = '/work/tasks/b1.output'

// The engine beneath the mod: a Bash that backgrounds any command ending in
// '&', a Read that always succeeds, and a request the test fills. The plain
// transcript rows never carry the notification: the harness delivers one that
// lands mid-turn as a `queued_command` attachment, which only the API form of
// the conversation shows, as a text block beside the turn's tool results.
const world = (on: On) => {
  const request: { role: 'user' | 'assistant'; content: unknown[] }[] = []
  on('tool.call', { tool: 'Bash' }, (_, e) =>
    e.command.endsWith('&')
      ? {
          result: {
            stdout: '',
            stderr: '',
            interrupted: false,
            backgroundTaskId: 'b1',
            backgroundOutputPath: OUT,
          },
        }
      : { result: { stdout: 'ran', stderr: '', interrupted: false } },
  )
  on('tool.call', { tool: 'Read' }, () => ({ result: { type: 'text' } as never }))
  // orchestrator-watch's flag, which the orchestration loop sets by arming it.
  let armed = false
  on('state.get', ($, e: any, next: any) =>
    e.plugin === 'orchestrator-watch' && e.key === 'armed'
      ? { value: { value: armed as never, version: 1 } }
      : next(e),
  )
  on('session.messages', (_, e) => ({
    value: ('as' in e && e.as === 'api' ? request : []) as never,
  }))
  return {
    arm: () => {
      armed = true
    },
    notify: () =>
      request.push({
        role: 'user',
        content: [
          { type: 'tool_result', tool_use_id: 'earlier', content: 'ran' },
          {
            type: 'text',
            text: '<task-notification>\n<task-id>b1</task-id>\n<status>completed</status>\n</task-notification>',
          },
        ],
      }),
  }
}

const bash = ($: any, command: string, agentId?: string) =>
  $.tool.call({ tool: 'Bash', tool_use_id: `t-${Math.random()}`, agentId, command })

const read = ($: any, file_path: string, agentId?: string) =>
  $.tool.call({ tool: 'Read', tool_use_id: `t-${Math.random()}`, agentId, file_path })

test('a read of a running task output is refused until its notification', async ($, on) => {
  const w = world(on)
  w.arm()
  await bash($, 'brokkr check &')

  expect((await read($, OUT)).deny).toContain('Background task b1 is still running')
  expect((await bash($, `tail ${OUT}`)).deny).toContain('End your turn')

  w.notify()
  expect((await read($, OUT)).deny).toBeUndefined()
  expect((await bash($, `tail ${OUT}`)).deny).toBeUndefined()
})

test('other files and other agents are untouched', async ($, on) => {
  world(on).arm()
  await bash($, 'brokkr check &', 'sub-1')
  expect((await read($, '/work/src/main.rs', 'sub-1')).deny).toBeUndefined()
  expect((await read($, OUT)).deny).toBeUndefined()
  expect((await read($, OUT, 'sub-1')).deny).toBeDefined()
})

test('nothing is refused while orchestrator-watch is unarmed', async ($, on) => {
  const w = world(on)
  await bash($, 'brokkr check &')
  await bash($, 'brokkr check &', 'sub-1')
  expect((await read($, OUT)).deny).toBeUndefined()
  expect((await read($, OUT, 'sub-1')).deny).toBeUndefined()
  expect((await bash($, `tail ${OUT}`)).deny).toBeUndefined()

  w.arm()
  expect((await read($, OUT)).deny).toBeDefined()
})
