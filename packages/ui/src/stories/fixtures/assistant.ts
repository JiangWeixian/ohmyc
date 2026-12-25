// Mock assistant snapshot for storybook + vitest: two live agents with every
// status, plus a quota-only agent.

import type { AssistantSession, AssistantSnapshot } from '@/hooks/use-assistant'

const MIN = 60_000

function session(partial: Partial<AssistantSession> & Pick<AssistantSession, 'sessionId' | 'status' | 'title'>): AssistantSession {
  return {
    agent: 'opencode',
    project: 'ohmyc',
    lastActivityAtMs: Date.now() - 2 * MIN,
    unreadTurnId: null,
    pendingApprovals: 0,
    canJump: true,
    ...partial,
  }
}

export function assistantSnapshot(): AssistantSnapshot {
  return {
    revision: 1,
    agents: [
      {
        agent: 'codex',
        displayName: 'Codex',
        quotaProvider: 'codex',
        live: true,
        pendingSessions: 0,
        sessions: [
          session({ agent: 'codex', sessionId: 'cx-1', title: 'Tighten the quota poller backoff', status: 'replied', unreadTurnId: 'turn-9' }),
          session({ agent: 'codex', sessionId: 'cx-2', title: 'Explain the release workflow', status: 'recent', lastActivityAtMs: Date.now() - 3 * 60 * MIN }),
        ],
      },
      {
        agent: 'opencode',
        displayName: 'OpenCode',
        quotaProvider: 'opencodeGo',
        live: true,
        pendingSessions: 1,
        sessions: [
          session({ sessionId: 'ses_1', title: 'Migrate timeline ingest to events', status: 'needsApproval', pendingApprovals: 1, lastActivityAtMs: Date.now() - MIN }),
          session({ sessionId: 'ses_2', title: 'Fix the heatmap corner marks', status: 'replied', unreadTurnId: 'turn-2' }),
          session({ sessionId: 'ses_3', title: 'Bump tauri and rerun the tray test', status: 'failed', unreadTurnId: 'turn-5', project: 'ohmyc-plugins' }),
          session({ sessionId: 'ses_4', title: 'Draft the settings copy', status: 'interrupted', unreadTurnId: 'turn-1' }),
          session({ sessionId: 'ses_5', title: 'Refactor provider glyph imports', status: 'working' }),
          session({ sessionId: 'ses_6', title: 'Old exploration of skill tiers', status: 'recent', canJump: false, lastActivityAtMs: Date.now() - 26 * 60 * MIN }),
        ],
      },
      {
        agent: 'cursor',
        displayName: 'Cursor',
        quotaProvider: 'cursor',
        live: false,
        pendingSessions: 0,
        sessions: [],
      },
    ],
  }
}
