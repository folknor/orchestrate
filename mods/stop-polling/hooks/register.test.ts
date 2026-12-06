import type { On } from 'claude-code'
import { expect, test } from 'claude-code/testing'

const OUT = '/work/tasks/b1.output'

// The engine beneath the mod: a Bash that backgrounds any command ending in
// '&', a Read that always succeeds, and a transcript the test fills.
const world = (on: On) => {
  const transcript: { role: 'user' | 'assistant'; text: string; toolUses: [] }[] = []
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
  on('session.messages', () => ({ value: transcript as never }))
  return {
    notify: () =>
      transcript.push({
        role: 'user',
        text: '<task-notification><task-id>b1</task-id><status>completed</status></task-notification>',
        toolUses: [],
      }),
  }
}

const bash = ($: any, command: string, agentId?: string) =>
  $.tool.call({ tool: 'Bash', tool_use_id: `t-${Math.random()}`, agentId, command })

const read = ($: any, file_path: string, agentId?: string) =>
  $.tool.call({ tool: 'Read', tool_use_id: `t-${Math.random()}`, agentId, file_path })

test('a read of a running task output is refused until its notification', async ($, on) => {
  const w = world(on)
  await bash($, 'brokkr check &')

  expect((await read($, OUT)).deny).toContain('Background task b1 is still running')
  expect((await bash($, `tail ${OUT}`)).deny).toContain('End your turn')

  w.notify()
  expect((await read($, OUT)).deny).toBeUndefined()
  expect((await bash($, `tail ${OUT}`)).deny).toBeUndefined()
})

test('other files and other agents are untouched', async ($, on) => {
  world(on)
  await bash($, 'brokkr check &', 'sub-1')
  expect((await read($, '/work/src/main.rs', 'sub-1')).deny).toBeUndefined()
  expect((await read($, OUT)).deny).toBeUndefined()
  expect((await read($, OUT, 'sub-1')).deny).toBeDefined()
})
