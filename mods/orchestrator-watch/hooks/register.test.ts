import type { On } from 'claude-code'
import { expect, mock, test } from 'claude-code/testing'

const TOOL = 'mcp__orchestrator-watch__arm'
const MINUTE = 60_000

type FakeAgent = {
  id: string
  description: string
  status: string
  tokenCount: number
  contextWindowSize?: number
}

// The engine beneath the mod: a clock the test moves, the agent list it sets,
// and every prompt the mod submits, recorded.
const world = (on: On) => {
  const clock = mock.clock(on, { now: 1_000_000 })
  const submitted: string[] = []
  let agents: FakeAgent[] = []
  on('session.start', (_, e) => ({ cwd: e.cwd }))
  on('tool.register', () => ({ value: { tool: TOOL } }))
  on('agent.list', () => ({ value: agents as never }))
  on('prompt.submit', (_, e) => {
    submitted.push(e.text)
    return { text: e.text }
  })
  on('turn.complete', (_, e) => ({ text: e.answer }))
  return {
    clock,
    submitted,
    setAgents: (next: FakeAgent[]) => {
      agents = next
    },
  }
}

const start = ($: any) =>
  $.session.start({ cwd: '/', surface: 'terminal', isInteractive: true } as never)

const arm = ($: any, input: Record<string, unknown>, agentId?: string) =>
  $.tool.run({ tool: TOOL, tool_use_id: `t-${Math.random()}`, agentId, ...input })

const mainTurnEnds = ($: any) =>
  $.turn.complete({
    answer: '',
    durationMs: 1,
    isAborted: false,
    turnId: `turn-${Math.random()}`,
    reason: 'answer',
  })

test('unarmed, it never submits anything', async ($, on) => {
  const w = world(on)
  await start($)
  w.setAgents([
    {
      id: 'a1',
      description: 'Implement 1',
      status: 'running',
      tokenCount: 99,
      contextWindowSize: 100,
    },
  ])
  await w.clock.advance(3 * 60 * MINUTE)
  expect(w.submitted).toEqual([])
})

test('a subagent cannot arm it', async ($, on) => {
  world(on)
  await start($)
  const result = await arm($, { armed: true }, 'sub-1')
  expect(result.deny).toBe('Only the main session arms the watch.')
})

test('one keep-alive after 55 idle minutes, and the next only after a turn', async ($, on) => {
  const w = world(on)
  await start($)
  await arm($, { armed: true })

  await w.clock.advance(54 * MINUTE)
  expect(w.submitted).toEqual([])

  await w.clock.advance(2 * MINUTE)
  expect(w.submitted).toEqual([
    'Keep-alive flush triggered; the next one comes after 55 minutes without a turn.',
  ])

  // No turn has ended, so nothing more is queued however long it waits.
  await w.clock.advance(60 * MINUTE)
  expect(w.submitted.length).toBe(1)

  await mainTurnEnds($)
  await w.clock.advance(56 * MINUTE)
  expect(w.submitted.length).toBe(2)
})

test('smaller test values take effect', async ($, on) => {
  const w = world(on)
  await start($)
  const result = await arm($, { armed: true, keepAliveMinutes: 2, contextPercent: 5 })
  expect(result.result).toBe(
    'Armed: keep-alive after 2 minutes without a turn, and a report when a subagent passes 5% of its context.',
  )
  w.setAgents([
    { id: 'a1', description: 'Scout 7', status: 'running', tokenCount: 6, contextWindowSize: 100 },
  ])
  await w.clock.advance(MINUTE)
  expect(w.submitted.length).toBe(1)
  expect(w.submitted[0]).toContain('Subagent "Scout 7" (agent id a1) is at 6%')
  await w.clock.advance(2 * MINUTE)
  expect(w.submitted[1]).toBe(
    'Keep-alive flush triggered; the next one comes after 2 minutes without a turn.',
  )
})

test('each live agent over the threshold is reported once', async ($, on) => {
  const w = world(on)
  await start($)
  await arm($, { armed: true })
  w.setAgents([
    {
      id: 'hot',
      description: 'Implement 42',
      status: 'running',
      tokenCount: 91,
      contextWindowSize: 100,
    },
    {
      id: 'cool',
      description: 'Implement 43',
      status: 'running',
      tokenCount: 50,
      contextWindowSize: 100,
    },
    {
      id: 'done',
      description: 'Implement 41',
      status: 'completed',
      tokenCount: 99,
      contextWindowSize: 100,
    },
    { id: 'blind', description: 'Teammate', status: 'running', tokenCount: 99 },
  ])

  await w.clock.advance(MINUTE)
  expect(w.submitted).toEqual([
    'Subagent "Implement 42" (agent id hot) is at 91% of its context window. Send a message to ' +
      'it asking it to wind down to a clean stopping point. After it does, launch a fresh agent ' +
      'to finish the assignment if necessary.',
  ])

  await w.clock.advance(5 * MINUTE)
  expect(w.submitted.length).toBe(1)
})

// A task notification as the harness writes it; the status tag reads
// "completed" on an interim wait too.
const notification = (summary: string) =>
  '<task-notification>\n<task-id>a1</task-id>\n<status>completed</status>\n' +
  `<summary>${summary}</summary>\n<result>...</result>\n</task-notification>`
const WAITING = notification('Agent "Implement 7" is waiting on its own background work')
const DONE = notification('Agent "Implement 8" completed')

const deliver = ($: any, text: string, kind = 'task-notification') =>
  $.prompt.submit({ text, wait: false, origin: { kind } })

test('armed, a notice that only says a subagent is waiting is dropped', async ($, on) => {
  const w = world(on)
  await start($)
  await arm($, { armed: true })
  const result = await deliver($, WAITING)
  expect(result.drop).toBe('held back "Implement 7" waiting: (it wrote nothing)')
  expect(w.submitted).toEqual([])
})

test('the drop shows what the subagent last said', async ($, on) => {
  world(on)
  await start($)
  await arm($, { armed: true })
  await $.turn.complete({
    answer: '  Asked codex whether the retry belongs in the client.\n',
    durationMs: 1,
    isAborted: false,
    turnId: 'sub-turn',
    reason: 'answer',
    agentId: 'a1',
  })
  const result = await deliver($, WAITING)
  expect(result.drop).toBe(
    'held back "Implement 7" waiting: Asked codex whether the retry belongs in the client.',
  )
})

test('a waiting notice batched with a real report still enters', async ($, on) => {
  const w = world(on)
  await start($)
  await arm($, { armed: true })
  await deliver($, `${WAITING}\n${DONE}`)
  await deliver($, DONE)
  expect(w.submitted.length).toBe(2)
})

test('unarmed, or typed by the user, a waiting notice enters', async ($, on) => {
  const w = world(on)
  await start($)
  await deliver($, WAITING)
  await arm($, { armed: true })
  await deliver($, WAITING, 'composer')
  expect(w.submitted.length).toBe(2)
})

test('disarming stops both', async ($, on) => {
  const w = world(on)
  await start($)
  await arm($, { armed: true })
  await arm($, { armed: false })
  w.setAgents([
    {
      id: 'a1',
      description: 'Implement 1',
      status: 'running',
      tokenCount: 99,
      contextWindowSize: 100,
    },
  ])
  await w.clock.advance(2 * 60 * MINUTE)
  expect(w.submitted).toEqual([])
})
