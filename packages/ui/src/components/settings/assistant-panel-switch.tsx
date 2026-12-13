// Settings → Appearance: the switch for the desktop assistant panel.
// macOS only; off by default because it puts an always-on-top window on
// every Space.
import { EnvNote } from './quota-section'
import { Switch } from '@/components/ui/switch'
import { useAppSettings, useUpdateSettings } from '@/hooks/use-app-settings'

function isMacOS(): boolean {
  return typeof navigator !== 'undefined' && /Mac/.test(navigator.userAgent)
}

export function AssistantPanelSwitch() {
  const { data: settings } = useAppSettings()
  const update = useUpdateSettings()
  const setting = settings?.assistantEnabled

  if (!setting || !isMacOS()) {
    return null
  }

  return (
    <div className="mt-4 rounded-[10px] border border-[var(--border-subtle)] bg-[rgba(255,255,255,0.02)] p-4">
      <div className="flex items-center gap-4">
        <div className="flex-1">
          <div className="text-sm font-[510]">Show the assistant panel</div>
          <div className="mt-0.5 text-xs text-[var(--text-tertiary)]">
            A small floating rail that shows which agent sessions need you and jumps back to them. It stays above other windows on every Space. Off stops it completely.
          </div>
        </div>
        <Switch
          checked={setting.value}
          disabled={setting.source === 'env'}
          onCheckedChange={(next) => {
            update({ assistant: { enabled: next } }).catch(() => {})
          }}
          aria-label="Show the assistant panel"
        />
      </div>
      <EnvNote setting={setting} />
    </div>
  )
}
