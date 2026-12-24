// Settings → Appearance: the switch for the desktop assistant panel.
// macOS only; off by default because it puts an always-on-top window on
// every Space.
import { useState } from 'react'

import { EnvNote } from './quota-section'
import { Input } from '@/components/ui/input'
import { Switch } from '@/components/ui/switch'
import {
  type SettingsPatch,
  useAppSettings,
  useUpdateSettings,
} from '@/hooks/use-app-settings'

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
  const [error, setError] = useState('')
  const globalKeys = settings?.assistantGlobalKeys ?? false

  async function save(assistant: NonNullable<SettingsPatch['assistant']>) {
    setSaving(true)
    setError('')
    try {
      await update({ assistant })
    } catch (error_) {
      const denied = error_ && typeof error_ === 'object' && 'detail' in error_
        && error_.detail === 'Input Monitoring permission required'
      setError(denied
        ? 'Allow OhMyC in System Settings → Privacy & Security → Input Monitoring. Reopen OhMyC if prompted, then enable Global again.'
        : 'Couldn’t save assistant settings. Try again.')
    } finally {
      setSaving(false)
    }
  }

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
          disabled={saving || setting.source === 'env'}
          onCheckedChange={enabled => save({ enabled })}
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
                  onClick={() => {
                    if (mode !== keyDisplay) {
                      void save({ keyDisplay })
                    }
                  }}
                >
                  {title}
                </button>
              ))}
            </div>
          </div>
          <p className="mt-1 text-xs text-[var(--text-tertiary)]">
            {globalKeys ? 'Show keys from all apps below Mini.' : 'Show keys from OhMyC windows below Mini.'} Keystrokes are never saved.
          </p>
          {mode !== 'off' && (
            <>
              <div className="mt-3 flex items-center gap-4">
                <div className="flex-1">
                  <div className="text-sm font-[510]">Global</div>
                  <p id="global-keys-hint" className="mt-0.5 text-xs text-[var(--text-secondary)]">
                    Show the current key and shortcuts from other apps using the US layout. Requires Input Monitoring.
                    Anyone watching your screen can see keys unless macOS Secure Input is active.
                  </p>
                </div>
                <Switch
                  aria-label="Global key display"
                  aria-describedby="global-keys-hint"
                  checked={globalKeys}
                  disabled={saving}
                  onCheckedChange={enabled => save({ globalKeys: enabled })}
                />
              </div>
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
            </>
          )}
        </div>
      )}
      {error && <p role="alert" className="mt-2 text-xs">{error}</p>}
    </div>
  )
}
