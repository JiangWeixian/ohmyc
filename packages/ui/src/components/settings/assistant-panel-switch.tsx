// Settings → Appearance: the switch for the desktop assistant panel.
// macOS only; off by default because it puts an always-on-top window on
// every Space.
import { useState } from 'react'

import { EnvNote } from './quota-section'
import { Input } from '@/components/ui/input'
import { Switch } from '@/components/ui/switch'
import { useAppSettings, useUpdateSettings } from '@/hooks/use-app-settings'

const modes = [['off', 'Off'], ['keycaps', 'Keycaps'], ['caption', 'Caption'], ['hhkb', 'HHKB']] as const

function isMacOS(): boolean {
  return typeof navigator !== 'undefined' && /Mac/.test(navigator.userAgent)
}

export function AssistantPanelSwitch() {
  const { data: settings } = useAppSettings()
  const update = useUpdateSettings()
  const setting = settings?.assistantEnabled
  const mode = settings?.assistantKeyDisplay ?? 'off'
  const [saving, setSaving] = useState(false)
  const [failed, setFailed] = useState(false)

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
      {setting.value && (
        <div className="mt-4 border-t border-[var(--border-subtle)] pt-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <span className="text-sm font-[510]">Key display</span>
            <div role="group" aria-label="Key display" className="flex rounded-lg bg-[var(--bg-deep)] p-0.5">
              {modes.map(([keyDisplay, title]) => (
                <button
                  key={keyDisplay}
                  type="button"
                  aria-pressed={mode === keyDisplay}
                  disabled={saving}
                  className="rounded-md px-3 py-1 text-xs text-[var(--text-secondary)] hover:text-[var(--text-primary)] aria-pressed:bg-[var(--border-standard)] aria-pressed:text-[var(--text-primary)]"
                  onClick={async () => {
                    if (mode === keyDisplay) {
                      return
                    }
                    setSaving(true)
                    setFailed(false)
                    try {
                      await update({ assistant: { keyDisplay } })
                    } catch {
                      setFailed(true)
                    } finally {
                      setSaving(false)
                    }
                  }}
                >
                  {title}
                </button>
              ))}
            </div>
          </div>
          <p className="mt-1 text-xs text-[var(--text-tertiary)]">
            Show what you type in OhMyC windows below Mini. Keystrokes are never saved.
          </p>
          {failed && <p role="alert" className="mt-2 text-xs">Couldn’t save key display. Try again.</p>}
          {mode !== 'off' && (
            <Input
              className="mt-3"
              autoComplete="off"
              spellCheck={false}
              aria-label="Try key display"
              placeholder="Type here to try it"
              onBlur={(event) => {
                event.currentTarget.value = ''
              }}
            />
          )}
        </div>
      )}
    </div>
  )
}
