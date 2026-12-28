// Settings → Appearance: the switch for the desktop assistant panel.
// macOS only; off by default because it puts an always-on-top window on
// every Space.
import { useState } from 'react'

import { EnvNote } from './quota-section'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Switch } from '@/components/ui/switch'
import {
  type SettingsPatch,
  useAppSettings,
  useUpdateSettings,
} from '@/hooks/use-app-settings'
import { request } from '@/lib/transport'

const modes = [['off', 'Off'], ['keycaps', 'Keycaps'], ['caption', 'Caption'], ['hhkb', 'HHKB']] as const

const appearances = [['system', 'System'], ['light', 'Light'], ['dark', 'Dark']] as const

interface KeyOptionsProps<OptionId extends string> {
  label: string
  options: readonly (readonly [OptionId, string])[]
  value: OptionId
  disabled: boolean
  onChange: (value: OptionId) => void
}

function KeyOptions<OptionId extends string>({ label, options, value, disabled, onChange }: KeyOptionsProps<OptionId>) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-3">
      <span className="text-sm font-[510]">{label}</span>
      <div role="group" aria-label={label} className="flex rounded-lg bg-[var(--bg-deep)] p-0.5">
        {options.map(([id, title]) => (
          <button
            key={id}
            type="button"
            aria-pressed={value === id}
            disabled={disabled}
            className="rounded-md px-3 py-1 text-xs text-[var(--text-secondary)] hover:text-[var(--text-primary)] aria-pressed:bg-[var(--border-standard)] aria-pressed:text-[var(--text-primary)]"
            onClick={() => {
              if (value !== id) {
                onChange(id)
              }
            }}
          >
            {title}
          </button>
        ))}
      </div>
    </div>
  )
}

function isMacOS(): boolean {
  return typeof navigator !== 'undefined' && /Mac/.test(navigator.userAgent)
}

function InputMonitoringHelp() {
  const [status, setStatus] = useState<'failed' | 'idle' | 'opening'>('idle')

  async function openSettings() {
    setStatus('opening')
    try {
      await request('settings.open_input_monitoring', {})
      setStatus('idle')
    } catch {
      setStatus('failed')
    }
  }

  return (
    <div className="mt-2 text-xs">
      <p role="alert">
        {status === 'failed' && 'Couldn’t open System Settings. '}
        Allow OhMyC in System Settings → Privacy &amp; Security → Input Monitoring.
        Reopen OhMyC if prompted, then enable Global again.
      </p>
      <Button
        type="button"
        variant="outline"
        size="sm"
        className="mt-2"
        disabled={status === 'opening'}
        onClick={openSettings}
      >
        Open Input Monitoring
      </Button>
    </div>
  )
}

export function AssistantPanelSwitch() {
  const { data: settings } = useAppSettings()
  const update = useUpdateSettings()
  const setting = settings?.assistantEnabled
  const mode = settings?.assistantKeyDisplay ?? 'off'
  const [saving, setSaving] = useState(false)
  const [error, setError] = useState<'permission' | 'save' | null>(null)
  const globalKeys = settings?.assistantGlobalKeys ?? false

  async function save(assistant: NonNullable<SettingsPatch['assistant']>) {
    setSaving(true)
    setError(null)
    try {
      await update({ assistant })
    } catch (error_) {
      const denied = error_ && typeof error_ === 'object' && 'detail' in error_
        && error_.detail === 'Input Monitoring permission required'
      setError(denied ? 'permission' : 'save')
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
          <KeyOptions
            label="Key display"
            options={modes}
            value={mode}
            disabled={saving}
            onChange={keyDisplay => save({ keyDisplay })}
          />
          <p className="mt-1 text-xs text-[var(--text-tertiary)]">
            {globalKeys ? 'Show keys from all apps below Mini.' : 'Show keys from OhMyC windows below Mini.'} Keystrokes are never saved.
          </p>
          {mode !== 'off' && (
            <>
              <div className="mt-3">
                <KeyOptions
                  label="Input appearance"
                  options={appearances}
                  value={settings?.assistantKeyAppearance ?? 'system'}
                  disabled={saving}
                  onChange={keyAppearance => save({ keyAppearance })}
                />
              </div>
              <div className="mt-3 flex items-center gap-4">
                <div className="flex-1">
                  <div className="text-sm font-[510]">Mouse clicks</div>
                  <p id="mouse-clicks-hint" className="mt-0.5 text-xs text-[var(--text-secondary)]">
                    Highlight left, middle and right clicks in OhMyC. With Global on, include clicks from other apps.
                  </p>
                </div>
                <Switch
                  aria-label="Mouse clicks"
                  aria-describedby="mouse-clicks-hint"
                  checked={settings?.assistantMouseClicks ?? false}
                  disabled={saving}
                  onCheckedChange={mouseClicks => save({ mouseClicks })}
                />
              </div>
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
              {error === 'permission' && !globalKeys && <InputMonitoringHelp />}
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
      {error === 'save' && <p role="alert" className="mt-2 text-xs">Couldn’t save assistant settings. Try again.</p>}
    </div>
  )
}
