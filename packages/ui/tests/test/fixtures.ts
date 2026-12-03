import type {
  Agent,
  Command,
  InstalledPlugin,
  Skill,
} from '@ohmyc/shared'

export function agentFixture(overrides: Partial<Agent> = {}): Agent {
  return {
    id: 'x',
    frontmatter: { name: 'x', description: 'd' },
    content: '',
    raw: '',
    filename: 'x.md',
    source: 'local',
    scope: 'global',
    origins: ['claude'],
    badges: [],
    locatorId: 'agent-locator',
    sourceProvider: 'claude',
    sourceKind: 'global',
    ...overrides,
  }
}

export function commandFixture(overrides: Partial<Command> = {}): Command {
  return {
    id: 'x',
    frontmatter: { name: 'x', description: 'd' },
    content: '',
    raw: '',
    filename: 'x.md',
    source: 'local',
    scope: 'global',
    origins: ['claude'],
    badges: [],
    locatorId: 'command-locator',
    sourceProvider: 'claude',
    sourceKind: 'global',
    ...overrides,
  }
}

export function skillFixture(overrides: Partial<Skill> = {}): Skill {
  return {
    id: 'x',
    frontmatter: { name: 'x', description: 'd' },
    content: '',
    raw: '',
    dirName: 'x',
    source: 'local',
    scope: 'global',
    origins: ['claude'],
    badges: [],
    locatorId: 'skill-locator',
    sourceProvider: 'claude',
    sourceKind: 'global',
    ...overrides,
  }
}

export function pluginFixture(overrides: Partial<InstalledPlugin> = {}): InstalledPlugin {
  return {
    id: 'plugin@m',
    name: 'plugin',
    marketplace: 'm',
    enabled: true,
    installs: [],
    manifest: null,
    components: {
      agents: [],
      skills: [],
      commands: [],
      hooks: null,
      mcpServers: null,
      lspServers: null,
    },
    locatorId: 'plugin-locator',
    sourceProvider: 'claude',
    sourceKind: 'global',
    origins: ['claude'],
    ...overrides,
  }
}
